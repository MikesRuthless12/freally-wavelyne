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
//!   `Wavelyne Section Compressor`, `Wavelyne Smart Gate` and `Wavelyne Ducking Delay` are an ordinary compressor, gate and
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
// `tests/common/mod.rs`. ⚠ `unused_crate_dependencies` is a per-crate lint, so a
// `use` inside this module satisfies it for the whole binary.
#[allow(unused_imports, dead_code)]
mod common;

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

/// The body of a column-0 function of `main.rs`, from its name to the next
/// column-0 `fn`, with every whitespace character removed.
fn squeezed_body(source: &str, name: &str) -> String {
    let Some(at) = source.find(&format!("\nfn {name}")) else {
        panic!("`{name}` is not in main.rs");
    };
    let rest = &source[at + 1..];
    let end = rest[1..].find("\nfn ").map_or(rest.len(), |end| end + 1);
    rest[..end].chars().filter(|c| !c.is_whitespace()).collect()
}

/// ⛔⛔ **R6A-3 — THE RELOCATION A COMMIT MAKES NEVER OVERRIDES A NEWER
/// LOCATE.**
///
/// ▶ `reproject_with` reads where the playhead is headed under the session's
/// lock, and locates once every lock is given back: a `transport_locate` that
/// landed in between — a click on the ruler while a step toggled — was undone
/// by a relocation worked out from where the playhead had been before it. ⚠
/// The locates are counted under the listening lock, before the heading is
/// read (`Controls::locates`); the relocation lands only if none came since
/// (`Controls::relocate`), under the same lock every locate is posted under.
#[test]
fn the_relocation_after_a_commit_never_overrides_a_newer_locate() {
    let source = main_rs();
    let reproject = squeezed_body(&source, "reproject_with");
    let counted = reproject.find(".controls.locates()");
    let headed = reproject.find(".controls.heading()");
    assert!(
        counted.is_some_and(|counted| headed.is_some_and(|headed| counted < headed)),
        "⛔⛔ `reproject_with` does not count the locates before it reads where the playhead is \
         headed — its relocation cannot tell a newer locate came"
    );
    assert!(
        !reproject.contains(".controls.locate(") && reproject.contains(".controls.relocate("),
        "⛔⛔ `reproject_with` relocates over whatever locate was asked for since it read the \
         heading"
    );
    // ⛔⛔ R7, the closeout's seventh review round: **and it posts it under the
    // session's lock and the listening guard it counted under**, before the
    // closure gives either back.
    //
    // ⚠ A whitespace-free text match: `})?.ok_or_else(` is where the
    // `with_session` closure ends. ▶ Posted after, two reprojects could race:
    // the older one's relocation landed between the newer one's count and its
    // post, and the newer one's — worked out from the newer project — was the
    // one dropped. ⚠ One `listening.lock()` in the function, so the count and
    // the post are under the same guard.
    let locked = reproject.find(".listening.lock()");
    let posted = reproject.find(".controls.relocate(");
    let closed = reproject.find("})?.ok_or_else(");
    assert!(
        reproject.matches(".listening.lock()").count() == 1
            && matches!((locked, posted, closed), (Some(locked), Some(posted), Some(closed))
                if locked < posted && posted < closed),
        "⛔⛔ `reproject_with` posts its relocation after the session's lock is given back — a \
         second reproject's relocation, from the newer project, can be the one dropped"
    );
    // ⚠ And every other locate is posted while the listening lock is held, so
    // none falls between the relocation's count and its write: before the
    // guard is let go, or inside the arm that holds it.
    for (name, held_until) in [
        ("transport_locate", "drop(listening)"),
        ("transport_listen", "listening.state()"),
    ] {
        let body = squeezed_body(&source, name);
        let locked = body.find(".listening.lock()");
        // ⚠ TASK-679D: through `ask_transport`, the one door that also wakes the
        // playback worker (`tests/the_workers_sleep_until_rung.rs`).
        let posted = body.find("|transport|transport.locate(");
        let released = body.find(held_until);
        assert!(
            matches!((locked, posted, released), (Some(locked), Some(posted), Some(released))
                if locked < posted && posted < released),
            "⛔⛔ `{name}` posts its locate outside the listening lock — between a relocation's \
             count and its write"
        );
    }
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
