//! ⛔ **A render plan reaches the audio thread through ONE function.**
//!
//! # Why this is a source-level gate
//!
//! `RenderPlan` is built from the mixer and handed over by
//! `schedule::Scheduler::publish`. It is inert until the caller attaches two
//! things the mixer knows nothing about:
//!
//! - `set_players`, the clip streams a worker fills. Without it every
//!   `NodeKind::Player` renders **silence** — the whole arrangement goes quiet.
//! - `set_notes`, the note streams. Without it every `NodeKind::Instrument`
//!   drains nothing, so a note that is sounding never gets its *off*.
//! - ⛔ `set_arrangement`, what is ahead of the playhead. Without it
//!   `Context::lookahead` is `Lookahead::default()` — all `None` — and
//!   `Waypoint`, `Guard` and `Lantern` are an ordinary compressor, gate and
//!   delay with a dead Look Ahead control. **That is exactly what shipped for
//!   the whole of Phase 7**, because the setter did not exist and nothing
//!   noticed: every gate on those three hand-built its own `Lookahead` and
//!   asked whether the device *responds* to one, never whether it *receives*
//!   one. It carries the project's seed too, so six note devices stop
//!   humanising every project identically.
//! - ⛔ `set_live`, the notes a producer plays by hand. Without it the virtual
//!   keyboard and every MIDI port are **silent** — which is what shipped, and
//!   for a starker reason than the others: `wavelyne_audio::midi` was built,
//!   tested, and referenced by no crate outside `wavelyne-audio`, so nothing in
//!   the product ever opened a port. There was no path at all from a gesture to
//!   an instrument.
//!
//! ⛔ **Nothing in the type system requires either.** A plan with neither is a
//! perfectly good `RenderPlan`; it simply plays nothing. So the rule is enforced
//! by there being exactly one caller of `publish`, and by this test.
//!
//! # Because it was broken, in code whose whole suite was green
//!
//! TASK-058's automation pass built its own plan on the playback worker and
//! published it directly — no `collect`, no `set_players`, no `set_notes` —
//! **fifty times a second while the transport rolls**. Every clip in the
//! arrangement went silent within twenty milliseconds of pressing Play, and
//! every note stopped being delivered.
//!
//! ⚠ **No test below the seam could have seen it.** `an_arrangement_plays.rs`
//! and `a_pattern_plays.rs` build their own plans and attach their own banks,
//! because that is what a test of the *graph* does. The defect was in the one
//! place that assembles the real thing, and the only two ways to find it are
//! this gate and driving the shipped application. Found by the Phase Gate 5
//! review.

use std::path::Path;

// ⚠ Workspace dependencies this test does not use — it reads `main.rs` as
// text, which is the only way to assert "exactly one caller".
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

/// The one function allowed to hand a plan over.
const DOOR: &str = "fn publish_plan(";

/// What a plan must be given before it is published.
const REQUIRED: [&str; 4] = ["set_players", "set_notes", "set_arrangement", "set_live"];

fn main_rs() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/main.rs");
    match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => panic!("src/main.rs could not be read: {error}"),
    }
}

/// The body of `publish_plan`, from its signature to the next top-level `fn`.
fn the_door(source: &str) -> String {
    let Some(at) = source.find(DOOR) else {
        panic!("`publish_plan` is gone — the one door a render plan goes through");
    };
    let rest = &source[at + DOOR.len()..];
    let end = rest.find("\nfn ").unwrap_or(rest.len());
    rest[..end].to_owned()
}

#[test]
fn a_render_plan_is_published_from_exactly_one_place() {
    // ⛔ **The gate.** Two callers of `publish` is two chances to forget the
    // banks, and the one that forgot them ran fifty times a second.
    let source = main_rs();
    let calls: Vec<&str> = source
        .match_indices(".publish(")
        .map(|(at, _)| {
            let line_start = source[..at].rfind('\n').map_or(0, |n| n + 1);
            let line_end = source[at..].find('\n').map_or(source.len(), |n| at + n);
            source[line_start..line_end].trim()
        })
        // ⚠ The timing scheduler is a different one — `Timing`, not a plan —
        // and it carries nothing that has to be attached.
        .filter(|line| !line.contains("timing"))
        .collect();

    assert_eq!(
        calls.len(),
        1,
        "a render plan is published from {} places, and each is a chance to \
         forget the streams:\n{}",
        calls.len(),
        calls.join("\n")
    );
}

#[test]
fn the_one_place_attaches_the_streams_and_the_notes() {
    // ⛔ Both, and in the same function as the `publish` that needs them. A
    // plan without the players renders silence; a plan without the notes
    // drains nothing.
    let source = main_rs();
    let door = the_door(&source);
    for what in REQUIRED {
        assert!(
            door.contains(what),
            "`publish_plan` does not call `{what}` — a published plan would be inert"
        );
    }
    assert!(
        door.contains(".publish("),
        "`publish_plan` does not publish; the gate above is measuring the wrong function"
    );
}

#[test]
fn every_publisher_collects_first() {
    // ⚠ `Scheduler::collect` is what frees the plan the audio thread has
    // finished with. A publisher that never collects leaks one plan per call —
    // and the automation pass publishes fifty times a second.
    let source = main_rs();
    let publishes = source.matches("publish_plan(").count();
    let collects = source.matches("collect()").count();
    assert!(
        collects + 1 >= publishes,
        "{publishes} calls to publish_plan and only {collects} to collect: \
         a plan is being leaked on every pass"
    );
}
