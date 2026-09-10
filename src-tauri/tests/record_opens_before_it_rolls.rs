//! ⛔ **The take file is opened BEFORE the transport rolls, and the transport
//! stops BEFORE the take is closed.**
//!
//! # Why this is a source-level gate
//!
//! Owner's requirement, 2026-08-26: *recording has to start as soon as I press
//! Record and stop as soon as I press stop, not before or after.* The gap the
//! producer was hearing was an **IPC round trip**: the front end called
//! `record_start`, awaited it, and then called `transport_record`. Collapsing
//! the two into one command closed the gap — and moved the ordering guarantee
//! out of a place a front-end test could see it.
//!
//! ⚠ **That is exactly the Phase Gate 2 failure repeating**: three features
//! were fully built, fully unit-tested and did not work, because the logic that
//! joined them lived in the Tauri seam and nothing tested that layer. The two
//! front-end tests that used to assert this ordering were correct and are now
//! about a sequence that no longer exists; deleting them without replacing the
//! guarantee is how a rule quietly stops being enforced.
//!
//! ⛔ **So the ordering is asserted over the source itself.** `main.rs` is a
//! binary and an integration test cannot call into it, and the commands need a
//! live audio device besides. The same technique `wavelyne-project`'s
//! `every_mutation_is_an_op` uses for a rule no signature can express: read the
//! code and check the claim.
//!
//! ⚠ **A gate that selects nothing must never look like a pass** (HANDOFF trap
//! 15). Every check below first asserts that it found the function it is about.
//!
//! # What each ordering costs if it is wrong
//!
//! - **Rolling before the file is open** turns "choose another folder" into
//!   "that performance is gone". `start_take` fails on an unwritable folder, a
//!   full disk, or a take still being closed — and every one of those has to
//!   happen with nothing rolling.
//! - **Closing the take before the transport stops** leaves the writer chasing
//!   a producer who has not stopped producing: the audio thread is still
//!   pushing into the ring while the writer drains it, and the take's own tail
//!   is what it loses.

use std::fs;
use std::path::Path;

// ⚠ An integration test binary links the whole crate's dependency list, so
// `unused_crate_dependencies` fires on every dependency this particular test
// does not name — and CI runs clippy with `-D warnings`. These lines are the
// documented way to say "linked, deliberately not used here". ⛔ They are not an
// `#[allow]`: keeping the lint on means a dependency that becomes genuinely
// unused by the binary is still a build failure.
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

/// The body of a function in `main.rs`, by name.
///
/// ⚠ Braces are counted rather than the body being matched with a pattern: a
/// closure, a `match` or a nested block inside the function would each end a
/// naive match early, and the check would then pass by looking at half of it.
fn body_of(source: &str, name: &str) -> String {
    let signature = format!("fn {name}(");
    let at = source
        .find(&signature)
        .unwrap_or_else(|| panic!("`{name}` is not in main.rs — this gate is checking nothing"));
    let open = source[at..]
        .find('{')
        .unwrap_or_else(|| panic!("`{name}` has no body"));
    let start = at + open;

    let mut depth = 0_i32;
    for (offset, character) in source[start..].char_indices() {
        match character {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return source[start..=start + offset].to_owned();
                }
            }
            _ => {}
        }
    }
    panic!("`{name}`'s body never closes");
}

fn main_rs() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/main.rs");
    match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => panic!("{} could not be read: {error}", path.display()),
    }
}

/// Where a needle first appears, or a failure naming what was missing.
fn position(body: &str, needle: &str, what: &str) -> usize {
    body.find(needle)
        .unwrap_or_else(|| panic!("{what} does not appear at all: expected `{needle}`"))
}

#[test]
fn the_take_is_opened_before_the_transport_rolls() {
    let body = body_of(&main_rs(), "transport_toggle_record");
    let opened = position(&body, "start_take(", "the take never gets opened");
    let rolled = position(&body, "controls.record()", "the transport never rolls");
    assert!(
        opened < rolled,
        "⛔ `transport_toggle_record` rolls the transport before it opens the take.\n\
         An unwritable folder has to be \"choose another folder\", never \"that \
         performance is gone\"."
    );
}

#[test]
fn the_transport_stops_before_the_take_is_closed() {
    let body = body_of(&main_rs(), "transport_toggle_record");
    let stopped = position(&body, "controls.stop()", "the transport never stops");
    let closed = position(&body, "stop_take(", "the take never gets closed");
    assert!(
        stopped < closed,
        "⛔ `transport_toggle_record` closes the take before it stops the \
         transport.\nThe writer would be draining a ring the audio thread is \
         still filling, and the take's own tail is what it loses."
    );
}

#[test]
fn stopping_the_transport_also_closes_the_take_and_in_that_order() {
    // ⚠ The Stop button and the Record toggle are two doors to the same
    // requirement, and only one of them used to be checked.
    let body = body_of(&main_rs(), "transport_stop");
    let stopped = position(&body, "controls.stop()", "the transport never stops");
    let closed = position(&body, "stop_take(", "the take is never closed");
    assert!(
        stopped < closed,
        "⛔ `transport_stop` closes the take before it stops the transport."
    );
}

#[test]
fn the_press_and_the_roll_are_one_command_with_no_round_trip_between_them() {
    // ⛔ **The gap the owner was hearing.** With `record_start` and
    // `transport_record` as two commands, the front end had to `await` the
    // first before posting the second — an IPC round trip and a JavaScript
    // microtask between pressing Record and the transport moving.
    //
    // ⚠ This asserts the *shape* rather than the timing: one command that does
    // both. A timing test would need a real device and would be flaky on the
    // machine that most needs it.
    let source = main_rs();
    let body = body_of(&source, "transport_toggle_record");
    assert!(
        body.contains("start_take(") && body.contains("controls.record()"),
        "⛔ the toggle no longer opens the take and rolls in one command"
    );
    assert!(
        source.contains("transport_toggle_record,"),
        "⛔ `transport_toggle_record` is not registered in `invoke_handler`, so \
         the front end cannot reach it — a command nobody can call looks \
         exactly like one that works."
    );
}
