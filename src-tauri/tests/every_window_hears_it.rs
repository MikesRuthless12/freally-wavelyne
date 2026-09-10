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

use std::path::Path;

// ⚠ Workspace dependencies this test does not use — it reads `main.rs` as text.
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

/// The function that owns each counter, and the field it must write.
///
/// ⛔ **The seam counter belongs to `commit`, NOT to `seam_state`.** Bumping
/// it where the state is BUILT is a feedback loop: a window that sees it move
/// re-reads the seam, the re-read builds a state, the counter moves again. It
/// ran at about three hundred and fifty round trips a second and carried
/// nothing. Only an EDIT may move it.
const OWNERS: [(&str, &str); 3] = [
    ("fn commit(", "signals.seam"),
    ("fn set_attention(", "signals.attention"),
    ("fn broadcast_panels(", "signals.panels"),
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
