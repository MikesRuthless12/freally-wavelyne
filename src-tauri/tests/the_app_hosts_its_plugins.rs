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

// ⛔ `production_half` and `body` live in `common` — one implementation, two
// gates. ⚠ The copies that were here cut at the first `#[cfg(test)]` *anywhere*
// (so a prose mention of the attribute ended the slice 12 lines early) and found
// the first `fn NAME(` anywhere (so an indented method was a free function). See
// that module's header.
use common::{body, production_half};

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
    // ⚠ **EVERY door takes it — not "there is one door".** This counted the
    // forms and demanded exactly one. ST1 then added `to_graph_carrying`, the
    // form the live seam uses to carry running devices across a rebuild, and
    // it REQUIRES the supplier too. ⛔ What must never exist again is a form
    // that does not, so that is what is checked, form by form.
    let forms: Vec<&str> = mixer.split("pub fn to_graph").skip(1).collect();
    assert!(
        !forms.is_empty(),
        "no `to_graph` form found, so this checks nothing"
    );
    for form in &forms {
        let signature = &form[..form.find('{').unwrap_or(form.len())];
        let name: String = signature
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        assert!(
            signature.contains("voices: &mut dyn Voices"),
            "`to_graph{name}` builds a render plan without being told whose plugins — the form \
             that rendered every hosted plugin as a placeholder in every bounce is back"
        );
    }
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
///
/// ⚠ **The pipe is closed by `hosting::retire` now**, on a thread of its own
/// (CRT1: `device_remove` runs on the main thread and a shutdown waits on a
/// plugin). So the ordering is checked against the call that hands the sandbox
/// to it — and `retire` itself is checked to really shut it down, or moving the
/// call would have been a way to stop closing pipes at all.
#[test]
fn releasing_a_plugin_removes_its_voice_before_it_closes_the_pipe() {
    let main = source("main.rs");
    let release = body(&main, "release_sandbox");

    let removes = release
        .find("voices.remove(")
        .unwrap_or_else(|| panic!("`release_sandbox` never removes the voice:\n{release}"));
    let shuts = release.find("hosting::retire(").unwrap_or_else(|| {
        panic!("`release_sandbox` no longer shuts anything down, so this checks nothing")
    });
    assert!(
        removes < shuts,
        "the voice is removed after the pipe is closed — between the two, a plan built by any \
         other thread would put a dead plugin in the graph, where it renders silence for ever \
         and reports no fault"
    );
    let hosting = production_half(&source("hosting.rs")).to_owned();
    let retire = hosting
        .find("pub fn retire(")
        .map(|at| &hosting[at..])
        .and_then(|rest| rest.find("\n}\n").map(|end| &rest[..end]))
        .unwrap_or_else(|| panic!("`hosting::retire` is not where it was"));
    assert!(
        retire.contains(".shutdown()"),
        "`hosting::retire` does not shut the sandbox down — a removed plugin's process lives on"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔⛔ The review's host findings — CRT1, CRT2, IT3, CRT4, CRT6, P5, IT6
// ─────────────────────────────────────────────────────────────────────────────

/// Every column-0 function in `main.rs`'s production half, by name.
fn functions(main: &str) -> Vec<String> {
    production_half(main)
        .lines()
        .filter_map(|line| {
            let rest = line
                .strip_prefix("async fn ")
                .or_else(|| line.strip_prefix("fn "))
                .or_else(|| line.strip_prefix("pub fn "))?;
            let name: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            // ⚠ **A generic function is skipped**, because `body` finds a
            // declaration by `fn NAME(` and would panic on `fn NAME<T>(`. The
            // three there are — `commit_planned`, `with_signals`,
            // `with_session` — are the seam's own plumbing and talk to no
            // plugin; `with_session`'s callers are what these gates read.
            (!name.is_empty() && rest[name.len()..].starts_with('(')).then_some(name)
        })
        .collect()
}

/// `text` with every whitespace character removed, so a call rustfmt wrapped
/// across four lines reads as one.
fn squeezed(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

/// ⛔⛔ **CRT1 — THE LOCK OVER EVERY SANDBOX IS NEVER HELD ACROSS A SLOW CALL.**
///
/// ▶ `load_device` held `plugins.hosted` across `Sandbox::spawn` (the 10 s
/// watchdog, or for ever when the spawn's own `Drop` hung) and
/// `device_open_editor` across the editor's round trip. `device_remove` runs on
/// the main thread and takes the same lock, so removing ANY device while one
/// plugin loaded froze the application.
///
/// ⚠ **The rule, per function**: a function that locks the map calls nothing
/// that talks to a plugin. The map is found in a moment and the slow work locks
/// one device's own entry — see `hosting::SandboxMap`.
#[test]
fn the_map_of_sandboxes_is_never_held_across_a_slow_call() {
    const SLOW: &[&str] = &[
        "Sandbox::spawn(",
        ".open_editor(",
        ".close_editor(",
        ".reload(",
        ".save_state(",
        ".load_state(",
        ".shutdown(",
        "load_device(",
    ];
    let main = source("main.rs");
    let mut locking = 0;
    let mut offenders = Vec::new();
    for name in functions(&main) {
        let text = squeezed(&body(&main, &name));
        if !text.contains(".hosted.lock()") {
            continue;
        }
        locking += 1;
        for slow in SLOW {
            if text.contains(slow) {
                offenders.push(format!("`{name}` locks the map and calls `{slow}`"));
            }
        }
    }
    assert!(
        locking > 0,
        "nothing locks `plugins.hosted` any more, so this gate checks nothing"
    );
    assert!(offenders.is_empty(), "{offenders:#?}");
}

/// ⛔⛔ **CRT2 — EVERY WAY A PROJECT CAN CHANGE UNDER THE RACK RECONCILES ITS
/// PLUGINS.**
///
/// ▶ Only `device_add`, *Open* and *Reload* ever loaded a plugin. A project
/// REOPENED from disk played with every VST 3 and CLAP silent; so did one
/// brought back by Undo, a chain preset, *Locate…* or a peer — and New and Open
/// never let the previous project's processes and editor windows go.
#[test]
fn every_change_of_project_reconciles_the_hosted_plugins() {
    const REPLACES_OR_REBUILDS: &[&str] = &[
        "project_new",
        "project_open",
        "project_open_read_only",
        "open_from_argv",
        "project_recovery_accept",
        "room_adopt_snapshot",
        "sync_admit",
        "project_undo",
        // ⚠ H1, weak-test list: *Undo to here* undoes many operations at once
        // and was missing from this list, which is how a gap would hide.
        "project_undo_to",
        "project_redo",
        "chain_preset_load",
        "device_locate",
        // ⚠ A removed TRACK takes its whole chain with it, and nothing let
        // those plugins' processes and windows go until the project was
        // replaced — `hosting::reconcile` releases every sandbox whose device
        // has left the project, which is what this call is for.
        "mixer_remove_track",
    ];
    let main = source("main.rs");
    let missing: Vec<&str> = REPLACES_OR_REBUILDS
        .iter()
        .copied()
        .filter(|name| !body(&main, name).contains("sync_hosted_devices("))
        .collect();
    assert!(
        missing.is_empty(),
        "these change the project and never reconcile its plugins: {missing:?}"
    );
}

/// ⛔⛔ **CRT2 — AND THE RECONCILE LOADS, RELEASES AND REPROJECTS, OFF THE MAIN
/// THREAD.**
///
/// ⚠ **Changed by H1 (review items 12 and 13), and said so.** The plan used to
/// be worked out on the caller's thread and only the loading moved off it; the
/// reconcile is now `hosting::reconcile_serially` — one at a time, reading the
/// project when it runs — on a thread of its own, reaching the application
/// through `AppHost`. Its behaviour is gated in `hosting.rs`; this checks that
/// the application really drives it, and that the host it hands in really
/// releases, loads, reprojects and asks for a state before a release.
#[test]
fn the_reconcile_loads_releases_and_reprojects_off_the_main_thread() {
    let main = source("main.rs");
    let sync = body(&main, "sync_hosted_devices");
    assert!(
        sync.contains("hosting::reconcile_serially("),
        "`sync_hosted_devices` no longer runs the serialized reconcile"
    );
    assert!(
        squeezed(&sync).contains("std::thread::Builder::new()"),
        "the reconcile is not on a thread of its own — Undo and Open are synchronous commands \
         on the main thread, and loading a plugin takes seconds"
    );
    let production = production_half(&main);
    let host = production
        .find("impl hosting::Host for AppHost")
        .map(|at| &production[at..])
        .and_then(|rest| rest.find("\n}\n").map(|end| &rest[..end]))
        .unwrap_or_else(|| panic!("the application no longer hands the reconcile a host"));
    for needle in [
        "release_sandbox(",
        "load_device(",
        "reproject(",
        "hosting::capture_one(",
    ] {
        assert!(
            host.contains(needle),
            "the host the reconcile is handed never calls `{needle}`"
        );
    }
}

/// ⛔⛔ **FINAL REVIEW B, ITEM 7 — THE RECONCILE PUTS BACK A STATE A PEER'S
/// UNDO BROUGHT BACK EMPTY, AND KEEPS IT RATHER THAN COMMITTING IT.**
///
/// ⚠ `hosting::Remembered` is gated in `hosting.rs`
/// (`a_peers_undo_of_a_track_delete_brings_back_a_state_no_plugin_here_held`).
/// This checks the application really hands it in, forgets it when the project
/// is replaced, and writes what it answers through the one door that is not an
/// operation — a commit would be an undo step nobody made, broadcast to a room
/// that must never see a plugin's state.
#[test]
fn the_reconcile_puts_back_a_state_a_peer_brought_back_empty() {
    let main = source("main.rs");
    assert!(
        squeezed(&body(&main, "sync_hosted_devices")).contains("&plugins.remembered,"),
        "the reconcile is not handed what the project last stored for each device"
    );
    let production = production_half(&main);
    let host = production
        .find("impl hosting::Host for AppHost")
        .map(|at| &production[at..])
        .and_then(|rest| rest.find("\n}\n").map(|end| &rest[..end]))
        .unwrap_or_else(|| panic!("the application no longer hands the reconcile a host"));
    let remember = host
        .find("fn remember(")
        .map(|at| &host[at..])
        .map(|rest| rest.find("\n    fn ").map_or(rest, |end| &rest[..end]))
        .unwrap_or_else(|| panic!("the host the reconcile is handed never remembers a state"));
    for needle in [
        "remembered.observe(",
        "session.generation()",
        "hosting::hosted_states(",
        "keep_plugin_states(",
    ] {
        assert!(
            remember.contains(needle),
            "`AppHost::remember` never calls `{needle}`"
        );
    }
    for committed in ["commit_unattributed(", ".commit(", "commit_planned("] {
        assert!(
            !remember.contains(committed),
            "a remembered state is committed (`{committed}`) — an undo step nobody made, sent to a \
             room that must never see a plugin's state"
        );
    }
}

/// ⛔⛔ **CRT2 — *OPEN* ON A PLUGIN WHOSE LATENCY DID NOT MOVE STILL PUTS IT IN
/// THE PLAN.**
///
/// ▶ `load_device` answered "reproject" only when the latency changed, so a
/// plugin loaded for the first time into a project that already knew its
/// latency stayed out of the render plan while the transport was stopped.
#[test]
fn a_newly_installed_voice_asks_for_a_new_plan() {
    let main = source("main.rs");
    assert!(
        squeezed(&body(&main, "load_device")).contains("Ok(changed||installed)"),
        "`load_device` does not ask for a reprojection when it installed a voice"
    );
}

/// ⛔⛔ **IT3 — A SAVE CARRIES EVERY PLUGIN'S STATE, AND A LOAD PUTS IT BACK.**
///
/// ▶ Nothing called `Sandbox::save_state`, `chain::set_state` had no caller and
/// `load_device` never called `load_state`: every hosted plugin reopened at its
/// defaults, whatever the producer had dialled in.
#[test]
fn a_save_captures_the_plugins_state_and_a_load_restores_it() {
    let main = source("main.rs");
    for (command, save) in [
        ("project_save", ".save(now_ms())"),
        ("project_save_as", ".save_as(&chosen"),
    ] {
        let text = body(&main, command);
        let captured = text
            .find("capture_plugin_states(")
            .unwrap_or_else(|| panic!("`{command}` never captures the plugins' state"));
        let saved = text
            .find(save)
            .unwrap_or_else(|| panic!("`{command}` no longer saves, so this checks nothing"));
        assert!(
            captured < saved,
            "`{command}` captures AFTER it saves — the file misses the state and the project \
             shows unsaved work the instant Save returns"
        );
    }
    assert!(
        body(&main, "capture_plugin_states").contains("capture_states_of("),
        "a save no longer pulls the plugins' state"
    );
    // ⛔⛔ **CHANGED BY H1 (review item 3), and said so.** This asserted the
    // capture went through `commit_unattributed` — which was the defect: every
    // capture a whole-track operation in the log, until the file could not be
    // opened. The state is KEPT in the snapshot now, and never committed.
    let capture = body(&main, "capture_states_of");
    assert!(
        capture.contains("pull_states_of("),
        "`capture_states_of` no longer asks the plugins"
    );
    assert!(
        body(&main, "pull_states_of").contains("hosting::capture_one("),
        "the plugins are not asked through the one door that skips an unrestored one"
    );
    assert!(
        capture.contains("keep_plugin_states("),
        "the captured state never reaches the project"
    );
    for committed in ["commit_unattributed(", "commit(", "commit_planned("] {
        assert!(
            !capture.contains(committed),
            "a captured state is committed again (`{committed}`) — a whole-track copy in the log \
             per save"
        );
    }
    assert!(
        body(&main, "load_device").contains(".load_state("),
        "a freshly spawned plugin is never handed the state the project saved"
    );
}

/// ⛔⛔ **F3-3 — A SANDBOX KNOWS WHICH PLUGIN IT RUNS, AND A LOAD HANDS A
/// PARKED STATE ONLY TO THAT PLUGIN.**
///
/// ▶ Every route a plugin's state took was keyed by the device id, and a peer
/// can bring the same id back as another plugin. ⚠ The routes themselves are
/// gated in `hosting.rs` (`a_parked_state_is_handed_only_to_the_plugin_it_came_from`,
/// `a_plugin_swapped_under_a_loaded_device_is_loaded_again_with_nothing_of_the_other`,
/// `a_remembered_state_comes_back_only_to_the_same_plugin`); this checks the
/// one load the application really runs records what it spawned, refuses a
/// state of another plugin, and replaces a sandbox running another plugin
/// rather than reusing it.
#[test]
fn a_sandbox_knows_its_plugin_and_a_load_hands_on_only_that_plugins_state() {
    let main = source("main.rs");
    let load = body(&main, "load_device");
    for needle in [".load_as(", "hosting::state_for(", ".loaded_as()"] {
        assert!(
            load.contains(needle),
            "`load_device` never calls `{needle}` — a state can land on another plugin"
        );
    }
    // ⛔ R5B-5: *Reload* asks the same question before it restarts anything
    // (`hosting::reload_of`, gated in `hosting.rs`).
    let reload = body(&main, "device_reload");
    for needle in ["hosting::reload_of(", ".loaded_as()"] {
        assert!(
            reload.contains(needle),
            "⛔⛔ `device_reload` never calls `{needle}` — it restarts whatever sandbox the \
             entry holds, another plugin's binary with this device's state"
        );
    }
}

/// ⛔⛔ **R6A-4 — *OPEN* ON A DEVICE A PEER SWAPPED KEEPS WHAT THE OLD PLUGIN
/// HELD.** ▶ A peer made X another plugin, and *Open* reached X before the
/// reconcile did: `load_device`'s F3-3 branch dropped the sandbox still
/// running plugin one without asking it anything, so its unsaved tweaks were
/// gone when the peer undid the swap. ⚠ Asked through the capture that skips a
/// plugin at defaults it never chose (`hosting::capture_held`, on the slot this
/// branch already holds), and parked under that plugin before the sandbox
/// goes — as *Reload* (R5B-5) and the reconcile (R5B-3) do.
#[test]
fn opening_a_device_a_peer_swapped_parks_the_old_plugins_state_before_it_goes() {
    let main = source("main.rs");
    let load = squeezed(&body(&main, "load_device"));
    let Some(asked) = load.find(".loaded_as()") else {
        panic!("`load_device` no longer asks what its sandbox runs, so this checks nothing");
    };
    let branch = &load[asked..];
    let Some(dropped) = branch.find("drop(slot.take())") else {
        panic!("`load_device` no longer replaces a sandbox running another plugin");
    };
    let before = &branch[..dropped];
    for needle in ["hosting::capture_held(", ".parked.park(device,"] {
        assert!(
            before.contains(needle),
            "⛔⛔ `load_device` drops a sandbox running another plugin without `{needle}` first \
             — the old plugin's unsaved tweaks are lost when the peer's swap is undone"
        );
    }
}

/// ⛔⛔ **IT3 — A PLUGIN TAKEN OUT COMES BACK ON UNDO WITH THE SOUND IT HAD.**
///
/// ▶ `device_remove` promises *"one undo step, and it comes back with its
/// state"* — and the state the removal recorded was the one from the last
/// save, because the live one was never pulled. A producer who dialled a sound
/// in, removed the plugin and pressed Undo got the sound from before. ⚠ The
/// same for a chain preset loaded over a chain: Undo brings the old chain back,
/// and its plugins have to sound the way they did a moment ago.
#[test]
fn a_removal_records_the_live_state_it_takes_away() {
    let main = source("main.rs");
    let production = production_half(&main);
    for (command, removes) in [
        ("device_remove", "chain::remove_device("),
        ("chain_preset_load", "chain::replace_chain("),
        // ⚠ TASK-374A: a factory chain loaded over a rack replaces it the same way.
        ("chain_factory_load", "chain::replace_chain("),
        ("mixer_remove_track", "ops::remove_track("),
    ] {
        let text = body(&main, command);
        let captured = text.find("capture_states_of(").unwrap_or_else(|| {
            panic!("`{command}` takes plugins away without first pulling their live state")
        });
        let removed = text
            .find(removes)
            .unwrap_or_else(|| panic!("`{command}` no longer removes, so this checks nothing"));
        assert!(
            captured < removed,
            "`{command}` pulls the state AFTER the plugins are gone — Undo brings back the old one"
        );
        // ⚠ A round trip to a plugin is never made on the main thread.
        let at = production
            .find(&format!("\nfn {command}("))
            .unwrap_or_else(|| panic!("`{command}` is not where it was"));
        assert!(
            production[..at]
                .trim_end()
                .ends_with("#[tauri::command(async)]"),
            "`{command}` asks a plugin for its state from the main thread"
        );
    }
}

/// ⛔⛔ **CRT4 — *LOCATE…* PUTS THE FILE IN THE INDEX, AND LOADS IT.**
#[test]
fn locating_a_plugin_teaches_the_scan_where_it_is() {
    let main = source("main.rs");
    let locate = body(&main, "device_locate");
    assert!(
        locate.contains("insert_located("),
        "the located file never reaches the index — the card stays Missing and Open refuses"
    );
    assert!(
        locate.contains(".persist()"),
        "and it is forgotten on restart"
    );
}

/// ⛔⛔ **CRT6 — A RESCAN WRITES THE FOLDERS AS THEY ARE WHEN IT FINISHES.**
///
/// ▶ It captured them when it STARTED and wrote those at the end, so a folder
/// added, removed or switched off during a scan was quietly put back.
#[test]
fn a_rescan_writes_the_folders_as_they_are_when_it_finishes() {
    let main = source("main.rs");
    let rescan = body(&main, "plugins_rescan");
    let starts = rescan
        .find(".start(")
        .unwrap_or_else(|| panic!("`plugins_rescan` no longer starts a scan"));
    let reads = rescan
        .find(".paths()")
        .unwrap_or_else(|| panic!("`plugins_rescan` no longer writes the folders"));
    assert!(
        reads > starts,
        "the folders are read before the scan starts and written when it ends"
    );
}

/// ⛔ **P5 — THE RACK AND A LOAD READ THE SCAN, NOT A COPY OF THE ROSTER.**
///
/// ⚠ `index()` prepends every stock device — about seventeen hundred entries —
/// to a clone of the scan, and `identity::resolve` never matches one of them:
/// it compares formats, and a stock device's format is `Stock`.
#[test]
fn the_rack_and_a_load_do_not_clone_the_roster() {
    let main = source("main.rs");
    for name in ["device_rack", "locate_for_load"] {
        let text = body(&main, name);
        assert!(
            !text.contains("scan.index()"),
            "`{name}` clones the whole roster to resolve hosted plugins"
        );
        // ⚠ `resolvable()` since TASK-361A / TASK-368B: the scan plus the three
        // bundled plugins Wavelyne's installer put down, and still never the
        // roster, so a bundled plugin added on a fresh profile resolves.
        assert!(
            text.contains("scan.resolvable()"),
            "`{name}` no longer reads the scan and the bundled plugins"
        );
    }
}

/// ⛔⛔ **IT6 — A NATIVE DIALOG IS NEVER OPENED FROM THE MAIN THREAD.**
///
/// ▶ `tauri-plugin-dialog` 2.7's `blocking_*` runs the dialog through
/// `run_on_main_thread` and then blocks on a channel. From a synchronous
/// command — which Tauri runs ON the main thread — that is the main thread
/// waiting on itself: on Windows the window stops pumping for as long as the
/// dialog is up, and on macOS, where the panel must be driven by the main run
/// loop, it is a deadlock.
#[test]
fn no_dialog_is_opened_from_a_synchronous_command() {
    const PICKERS: &[&str] = &["pick_file(", "pick_save_as(", "pick_folder("];
    let main = source("main.rs");
    let production = production_half(&main);
    // ⚠ Every body read once: the one-hop search below asks about every pair.
    let bodies: Vec<(String, String)> = functions(&main)
        .into_iter()
        .filter(|name| !name.starts_with("pick_"))
        .map(|name| {
            let text = body(&main, &name);
            (name, text)
        })
        .collect();
    let opening: Vec<&str> = bodies
        .iter()
        .filter(|(_, text)| PICKERS.iter().any(|picker| text.contains(picker)))
        .map(|(name, _)| name.as_str())
        .collect();
    let mut checked = 0;
    let mut offenders = Vec::new();
    for (name, text) in &bodies {
        // ⚠ One hop: `project_save` opens nothing itself and calls
        // `project_save_as`, which does.
        let reaches = opening.contains(&name.as_str())
            || opening
                .iter()
                .any(|other| *other != name && text.contains(&format!("{other}(")));
        if !reaches {
            continue;
        }
        checked += 1;
        let Some(at) = production.find(&format!("\nfn {name}(")) else {
            // `async fn` — never on the main thread.
            continue;
        };
        // ⚠ The attributes directly above this function, and no further: the
        // walk stops at the first line that is neither an attribute nor a
        // comment, so a helper cannot inherit the command above it.
        let sync_command = production[..at]
            .lines()
            .rev()
            .take_while(|line| {
                let line = line.trim_start();
                line.starts_with("#[") || line.starts_with("//")
            })
            .any(|line| line.trim() == "#[tauri::command]");
        if sync_command {
            offenders.push(name.clone());
        }
    }
    assert!(
        checked > 0,
        "no command opens a dialog, so this gate checks nothing"
    );
    assert!(
        offenders.is_empty(),
        "these open a native dialog from a synchronous command, on the main thread: {offenders:?}"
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
    // ⚠ Through the take's own door since M4's code review (R2): it commits past a lock
    // that came mid-take on the track Record was pressed on, then reprojects.
    assert!(
        stop.contains("commit_take_and_reproject("),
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

// ─────────────────────────────────────────────────────────────────────────────
// ⛔⛔ H1 — the review of 2026-09-25 (hosting)
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔⛔ **ITEM 4 — A PLUGIN THAT REFUSED ITS SAVED STATE IS MARKED, AND OPENING
/// ITS WINDOW CLEARS THE MARK.**
///
/// ⚠ The mark's effect — no capture while it holds — is gated in `hosting.rs`
/// (`a_plugin_that_refused_its_state_is_not_captured_until_it_is_worked_with`);
/// this is the half only `main.rs` can do.
#[test]
fn a_refused_state_is_marked_and_opening_the_plugin_clears_it() {
    let main = source("main.rs");
    let load = body(&main, "load_device");
    assert!(
        load.contains(".load_state("),
        "`load_device` no longer hands a state over, so this checks nothing"
    );
    assert!(
        load.contains("entry.mark_unrestored()"),
        "a plugin that refused its saved state is not marked — the next Save captures its \
         defaults over the producer's settings"
    );
    // ⚠ TASK-617: the command's work is `open_editor_on`, which the phone's *Generate* opens
    // MIDI Master's window through too — so the command must go through it, and it must clear
    // the mark, whichever opened the window.
    assert!(
        body(&main, "device_open_editor").contains("open_editor_on("),
        "`device_open_editor` no longer opens the window through `open_editor_on`, so this \
         checks nothing"
    );
    assert!(
        body(&main, "open_editor_on").contains("entry.edited()"),
        "opening a plugin's own window never lets its state be captured again"
    );
}

/// ⛔⛔ **ITEM 5 — THE LATENCY WRITE-BACK IS KEPT, NOT COMMITTED.**
#[test]
fn the_latency_a_plugin_reports_is_kept_not_committed() {
    let main = source("main.rs");
    let load = body(&main, "load_device");
    assert!(
        load.contains("keep_device_latency("),
        "the reported latency no longer reaches the project"
    );
    for committed in ["commit(", "set_latency(", "commit_planned("] {
        assert!(
            !load.contains(committed),
            "`load_device` commits again (`{committed}`) — dirty on open, an undo step nobody \
             made, a broadcast whole-track op in a room"
        );
    }
}

/// ⛔⛔ **ITEM 8 — SAVING A CHAIN PRESET ASKS ONE TRACK'S PLUGINS, AFTER THE
/// DIALOG, AND WRITES NOTHING INTO THE PROJECT.**
///
/// ⚠ The copy the preset is built from is gated in `hosting.rs`
/// (`a_preset_chain_carries_what_its_plugins_hold_now`).
#[test]
fn a_chain_preset_asks_its_own_plugins_after_the_dialog_and_writes_nothing() {
    let main = source("main.rs");
    let save = body(&main, "chain_preset_save");
    let dialog = save
        .find("pick_save_as(")
        .unwrap_or_else(|| panic!("`chain_preset_save` opens no dialog, so this checks nothing"));
    let asked = save
        .find("pull_states_of(")
        .unwrap_or_else(|| panic!("a preset no longer carries what its plugins hold now"));
    assert!(
        dialog < asked,
        "the plugins are asked before the dialog — a cancelled Save Preset still costs every \
         round trip"
    );
    assert!(
        save.contains("hosted_on(&project, track_id)"),
        "a preset asks plugins on other tracks"
    );
    for writes in [
        "capture_plugin_states(",
        "capture_states_of(",
        "keep_plugin_states(",
        "commit",
    ] {
        assert!(
            !save.contains(writes),
            "saving a preset writes into the project (`{writes}`)"
        );
    }
}

/// ⛔⛔ **ITEM 9 — EVERY DIALOG THAT ACTS ON THE PROJECT CHECKS IT AFTERWARDS,
/// AND EVERY PICKER HAS A PARENT.**
///
/// ⚠ The decision itself is gated in `main.rs`'s own tests
/// (`a_dialog_answer_is_refused_for_a_project_that_changed_under_it`).
#[test]
fn every_dialog_checks_the_project_it_was_opened_over() {
    let main = source("main.rs");
    for command in [
        "project_open",
        "project_save_as",
        "chain_preset_save",
        "chain_preset_load",
        "device_locate",
    ] {
        let text = body(&main, command);
        let before = text
            .find("dialog_over(&project)")
            .unwrap_or_else(|| panic!("`{command}` does not note the project before its dialog"));
        let after = text
            .find("still_over(")
            .unwrap_or_else(|| panic!("`{command}` never checks the project after its dialog"));
        assert!(before < after, "`{command}` checks before it notes");
    }
    for picker in ["pick_file", "pick_save_as", "pick_folder"] {
        let text = body(&main, picker);
        assert!(
            text.contains("file_dialog(app)") && text.contains("one_dialog("),
            "`{picker}` opens a dialog with no parent, or while another is up"
        );
    }
    assert!(
        body(&main, "file_dialog").contains(".set_parent("),
        "the dialogs are given no parent window"
    );
}

/// ⛔⛔ **ITEM 13 — A LOAD THAT FINISHES FOR A DEVICE REMOVED MEANWHILE LETS IT
/// GO.**
#[test]
fn a_load_that_outlived_its_device_lets_it_go() {
    let main = source("main.rs");
    let load = body(&main, "load_device");
    let installed = load
        .find(".install(voice)")
        .unwrap_or_else(|| panic!("`load_device` installs nothing, so this checks nothing"));
    let released = load
        .rfind("release_sandbox(plugins, device)")
        .unwrap_or_else(|| {
            panic!("`load_device` never lets go of a device removed while it loaded — an orphan")
        });
    assert!(
        installed < released,
        "the presence check runs before the load finishes, which is the gap it is for"
    );
}

/// ⛔⛔ **ITEM 16 — THE RATE WATCH IS STARTED, AND IT RETUNES.**
///
/// ⚠ `retune` itself is gated in `hosting.rs`
/// (`a_plugin_activated_at_the_wrong_rate_is_activated_again`).
#[test]
fn the_plugins_follow_the_engines_rate() {
    let main = source("main.rs");
    assert!(
        body(&main, "sync_hosted_devices").contains("watch_the_rate(app)"),
        "nothing starts the watch that activates plugins again when the rate moves"
    );
    assert!(
        body(&main, "watch_the_rate").contains("hosting::retune("),
        "the rate watch never activates a plugin again"
    );
}

/// ⛔ **THE WATCH ON A HOSTED PLUGIN'S OWN DELAY IS POLLED** — IT4, from the
/// H1 weak-test list. ⚠ `hosting::latency_moved` is gated in `hosting.rs`
/// (`a_plugin_whose_delay_moved_under_the_plan_asks_for_a_new_one`); nothing
/// checked that anything ASKS it, which is the shape this file keeps finding.
#[test]
fn the_watch_on_a_plugins_own_delay_is_polled() {
    let main = source("main.rs");
    let production = production_half(&main);
    assert!(
        squeezed(production).contains("||hosting::latency_moved(&audio.voices)"),
        "nothing polls `hosting::latency_moved` — a plugin that changes its own delay stays \
         compensated by the old figure until something unrelated rebuilds the plan"
    );
}
