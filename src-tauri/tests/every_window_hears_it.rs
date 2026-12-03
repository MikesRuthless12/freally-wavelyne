//! ⛔ **The three counters every window watches are actually written** —
//! TASK-063A, FR-008.
//!
//! # Why this is a source-level gate
//!
//! A detached panel learns that the project changed, that the producer's
//! attention moved, or that a region went out, from three counters on the meter
//! snapshot. ⛔ **Nothing about a counter that is never incremented looks
//! wrong.** The snapshot still decodes, the window still draws, every test on
//! either side of the seam still passes — and the other window simply never
//! finds out. That is the exact shape this feature has already failed in twice:
//! once as Tauri events that needed a capability nobody had granted, and once as
//! a plan published without its streams.
//!
//! ⚠ **And it cannot be tested any other way from here.** The writers are inside
//! Tauri commands over managed state; `wavelyne-app` cannot reach them and a
//! running application is what the CDP drive is for. What a test *can* do is
//! assert that each of the three places still writes the counter it owns.
//!
//! ⛔ **Found by a false green.** A sabotage that deleted the seam counter's
//! write left every test in the workspace passing.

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

/// The function that owns each counter, and the field it must write.
///
/// ⛔ **The seam counter belongs to `with_session`, NOT to `seam_state`.**
/// Bumping it where the state is BUILT is a feedback loop: a window that sees it
/// move re-reads the seam, the re-read builds a state, the counter moves again.
/// It ran at about three hundred and fifty round trips a second and carried
/// nothing. Only a CHANGE may move it.
///
/// ⛔⛔ **`with_session`, not `commit`, since IT1** (RC review of 2026-09-24).
/// ▶ `commit` was the only writer, so an undo, a redo, an open, a save, a peer's
/// edit or an adopted project reached no other window. `with_session` is every
/// door into the session, and it PUBLISHES the session's own serial when a body
/// moved it — a read moves nothing, so the loop above has nothing to run on.
///
/// ⛔ **And the Pattern / Song switch belongs to `transport_listen`** — R5C-2,
/// M3's closeout round five (2026-10-31). ▶ Only the window that threw the
/// switch heard it: a Pattern Rack in a window of its own drew no playhead.
///
/// ⛔ **And a lesson's ask for the Lyric Lane moves the attention's** — 425.2
/// (F2R6). ▶ The ask was the asking window's store alone, so a popped-out
/// arrangement never showed the lane a making step asked for.
const OWNERS: [(&str, &str); 5] = [
    ("fn with_session<", "signals.seam"),
    ("fn set_attention(", "signals.attention"),
    ("fn lyric_lane_ask(", "signals.attention"),
    ("fn broadcast_panels(", "signals.panels"),
    ("fn transport_listen(", "signals.listen"),
];

fn main_rs() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/main.rs");
    match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => panic!("src/main.rs could not be read: {error}"),
    }
}

/// One function's body, from its signature to the next top-level `fn`.
fn body_of<'a>(source: &'a str, signature: &str) -> &'a str {
    let Some(at) = source.find(signature) else {
        panic!("`{signature}` is gone — it owns one of the cross-window counters");
    };
    let rest = &source[at..];
    let end = rest[1..].find("\nfn ").map_or(rest.len(), |n| n + 1);
    &rest[..end]
}

#[test]
fn every_counter_is_written_by_the_thing_that_owns_it() {
    // ⛔ The gate. A counter nobody increments is a window that never hears.
    let source = main_rs();
    for (signature, field) in OWNERS {
        let body = body_of(&source, signature);
        assert!(
            body.contains(field),
            "`{signature}` no longer writes `{field}` — every other window would \
             stop hearing about it, and nothing on screen would say so"
        );
    }
}

#[test]
fn the_counters_reach_the_snapshot() {
    // ⛔ Written and never read is the same defect wearing the other mask: the
    // URI scheme is where they cross, so it has to pass them on.
    let source = main_rs();
    let at = match source.find("register_uri_scheme_protocol(\"meter\"") {
        Some(at) => at,
        None => panic!("the meter scheme is gone — it is the cross-window channel"),
    };
    let handler = &source[at..source[at..]
        .find("\n        .invoke_handler")
        .map_or(source.len(), |n| at + n)];
    assert!(
        handler.contains("signals"),
        "the meter handler no longer carries the counters; every window is an island"
    );
}

#[test]
fn nothing_reaches_for_a_tauri_event_again() {
    // ⛔ **The trap this design exists to avoid.** `Emitter::emit` needs
    // `core:event:allow-listen` on the page to be heard, and this product grants
    // no capabilities — so an emit is a line of code that runs, returns `Ok`,
    // and does nothing whatsoever. It was written that way once, tested green,
    // and found only by driving the shipped binary.
    //
    // ⚠ If a future task genuinely needs a push channel, granting the capability
    // is the OWNER's decision — and this test is where to come and say so.
    let source = main_rs();
    assert!(
        !source.contains("Emitter::emit"),
        "something emits a Tauri event; without a capability grant no window \
         will hear it. See `lib/backend.ts` and `state/windows.ts`."
    );
}

/// ⛔⛔ **#12 — THE MIXER, THE SERIAL AND THE SUMMARY COME FROM ONE LOCK.**
///
/// ▶ `seam_state` built the mixer inside `reproject`'s lock and then read the
/// serial, the summary and the arrangement inside a SECOND one. A commit
/// between the two gave a window a fresh serial with a stale mixer — and the
/// window then ignored the re-read that would have fixed it, because its
/// serial was the one it already held.
#[test]
fn the_seam_state_is_read_under_one_lock() {
    let source = main_rs();
    let body = body_of(&source, "fn seam_state(");
    assert!(
        body.contains("reproject_with("),
        "`seam_state` no longer builds its mixer through `reproject_with`, under the \
         lock that reads the serial"
    );
    assert!(
        !body.contains("with_session("),
        "⛔ `seam_state` takes the session lock a second time: the mixer and the serial \
         can describe two different moments"
    );
}

/// ⛔ **#12 — THE COURIER NEVER GOES BACKWARDS.** ▶ Two `with_session` calls
/// that finish out of order published the older serial last, and a window
/// that had already absorbed the newer one read the courier as "nothing new".
#[test]
fn the_seam_counter_never_goes_backwards() {
    let source = main_rs();
    let body = body_of(&source, "fn with_session<");
    assert!(
        body.contains("session::publishable("),
        "⛔ `with_session` writes the seam counter without keeping the larger of the \
         two serials — see `wavelyne_app::session::publishable`"
    );
}

#[test]
fn the_seam_counter_is_not_bumped_where_the_state_is_built() {
    // ⛔ **The feedback loop.** `seam_state` answers reads as well as edits —
    // `arrangement_state` and `mixer_state` both call it. A counter moved there
    // is a counter every window's re-read moves again, for ever.
    let source = main_rs();
    let body = body_of(&source, "fn seam_state(");
    assert!(
        !body.contains("signals.seam"),
        "`seam_state` moves the seam counter; every re-read would move it again          and the windows would chase each other at frame rate"
    );
}
