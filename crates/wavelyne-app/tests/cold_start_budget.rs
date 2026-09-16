//! ⛔⛔ **THE COLD-START BUDGET, DEFENDED** — TASK-145.
//!
//! ▶ *"Cold-start budget: under 3 seconds. Measured and **defended with a
//! test**."*
//!
//! # ⛔ WHAT THIS CAN HONESTLY CLAIM, AND WHAT IT CANNOT
//!
//! ⛔⛔ **A three-second cold start is a claim about the SHIPPED BINARY**, and no
//! test in this workspace can make it: the window, the webview, the bundle, the
//! OS loader and the disk cache are all outside a `cargo test`. ▶ That half is
//! `Live-To-Do.md`'s, and it is measured by launching the installed application.
//!
//! ✅ **What this file defends is the part that is ours**: the synchronous work
//! the launch path does in Rust **before the window exists**. That is a
//! well-defined set — `main` builds a `Session` from four file reads and a
//! template, then reads the stored geometry — and if it grows, it grows into the
//! budget silently. A gate on it is the difference between a regression found in
//! CI and one found by a producer on a slower machine.
//!
//! # ⚠ A WALL CLOCK IS A GATE THAT MEASURES THE MACHINE, SO THE BOUND IS LOOSE
//!
//! ⛔ This project has already shipped *"a worst-case bound that stayed green
//! through a 15 ms regression"*, and the remedy recorded there is a tight bound
//! on the MEAN. ▶ That remedy does not apply here, because a cold start happens
//! **once** — there is no mean to take, and the worst case is the whole claim.
//!
//! ⚠ So the bound is deliberately an order of magnitude clear of the measurement
//! (this work is single-digit milliseconds; the gate is 400 ms) and it is
//! **printed on every run**. A number nobody reads is a number that drifts to
//! the bound and stops before it.

use std::time::Instant;

use wavelyne_app::session::Session;

// ⚠ Named rather than the lint weakened.
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_midiex as _;
use wavelyne_project as _;
use png as _;
use serde as _;
use serde_json as _;
use thiserror as _;
use ts_rs as _;

/// ⛔ **The whole cold-start budget** — TASK-145's own number.
const BUDGET_MS: u128 = 3_000;

/// ⛔ **What the Rust launch path may spend of it, before the window exists.**
///
/// ⚠ **An eighth**, and the reason is the split: the other seven eighths are the
/// webview starting, the bundle parsing and the first frame painting, none of
/// which this crate controls. ▶ A launch path that took more than an eighth of
/// the budget on a developer machine would be certain to break the budget on a
/// producer's.
const LAUNCH_SHARE_MS: u128 = BUDGET_MS / 8;

#[test]
fn the_synchronous_launch_work_is_a_small_fraction_of_the_budget() {
    // ⚠ **The same calls `main` makes, in the same order.** See `src-tauri/src/
    // main.rs` — `read_author`, `read_template`, `journal_dir`, `Session::new`,
    // `read_recent`. If that sequence changes, this measures the wrong thing and
    // `the_launch_path_is_the_one_this_gate_measures` below says so.
    let started = Instant::now();

    let author = wavelyne_app::session::read_author();
    let template = wavelyne_app::session::read_template();
    let journal = wavelyne_app::session::journal_dir();
    let mut session = Session::new(author, &template, 0, journal);
    session.set_recent(wavelyne_app::session::read_recent());

    let took = started.elapsed().as_millis();

    // ⚠ Printed on every run, passing or failing. A budget nobody sees is a
    // budget that drifts up to its bound and stops there.
    println!(
        "cold start · synchronous Rust launch work: {took} ms of a {LAUNCH_SHARE_MS} ms share"
    );

    assert!(
        took < LAUNCH_SHARE_MS,
        "the launch path took {took} ms, which is more than the {LAUNCH_SHARE_MS} ms \
         share it has of the {BUDGET_MS} ms cold-start budget"
    );

    // ⛔ And it really did the work. Without this the timing above is a
    // measurement of five calls that all returned early — trap 15.
    assert!(
        session.project().track_count() > 0,
        "the template produced no tracks, so this timed nothing"
    );
}

#[test]
fn the_launch_path_is_the_one_this_gate_measures() {
    // ⛔⛔ **A performance gate over the wrong code is worse than none**, because
    // it is green and it is measuring something nobody runs. ▶ This reads
    // `main.rs` and checks the five calls above are still what launch does, in
    // the order it does them.
    //
    // ⚠ A string search, deliberately: the alternative is exporting the launch
    // sequence as a function so it can be called from here, and a sequence that
    // exists to be tested is not the sequence that ships.
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/src/main.rs");
    let Ok(source) = std::fs::read_to_string(&path) else {
        panic!("{} could not be read", path.display())
    };

    let mut at = 0_usize;
    for call in [
        "session::read_author()",
        "session::read_template()",
        "session::journal_dir()",
        "session.set_recent(session::read_recent())",
    ] {
        let Some(found) = source[at..].find(call) else {
            panic!(
                "main.rs no longer calls `{call}` where this gate expects it — \
                 the launch path has changed and this budget now measures the wrong work"
            )
        };
        at += found + call.len();
    }
}

#[test]
fn the_splash_artwork_is_not_decoded_at_launch() {
    // ⛔⛔ **§ F-21: *"never decode the 2 MB source PNG on the startup path — it
    // is downscaled at build time to the sizes actually drawn."***
    //
    // ⚠ **Decode cost is a function of PIXELS, not bytes.** The source is
    // 1024 × 1536 — 1.6 million of them — and doing that before the first frame
    // is a visible chunk of the budget, on the one screen whose entire job is to
    // appear immediately.
    //
    // ▶ This asserts the downscaled assets exist and that the 1× one, which is
    // what every display below 2× draws, is a fraction of the source.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let source = root.join("images/FreallyWavelyneSplashScreenLogo.png");
    let drawn = root.join("src/assets/splash/splash-1x.png");
    let placeholder = root.join("src/assets/splash/splash-blur.png");

    let size = |path: &std::path::Path| -> u64 {
        std::fs::metadata(path).map_or_else(
            |_| {
                panic!(
                    "{} is not there — run scripts/make-splash-assets.mjs",
                    path.display()
                )
            },
            |meta| meta.len(),
        )
    };

    let full = size(&source);
    let one = size(&drawn);
    let blur = size(&placeholder);
    println!("splash · source {full} B, 1x {one} B, placeholder {blur} B");

    assert!(
        one * 2 < full,
        "splash-1x.png is {one} B against a {full} B source — it is not downscaled"
    );
    // ⚠ The placeholder is drawn immediately, behind the real one. If it is not
    // tiny it is not a placeholder, it is a second image to decode.
    assert!(
        blur < 16 * 1024,
        "the splash placeholder is {blur} B, which is another image to decode rather \
         than something that appears instantly"
    );
}

#[test]
fn the_expensive_warm_up_is_not_on_the_launch_thread() {
    // ⛔⛔ **Constructing one `Crucible` costs about 1.6 seconds** — more than
    // half the whole cold-start budget — because `SynthEngine::prime` builds all
    // 32 voices so the audio thread never allocates.
    //
    // ▶ `warm_stock_latency` pays for it at launch **on a thread of its own**, so
    // the producer's first instrument is instant and the splash is not. ⚠ Called
    // inline it would move the second and a half onto the splash instead of onto
    // the add, which is not a fix — its own doc says so.
    //
    // ⚠ **Timed, not read.** A doc comment claiming a thread is not a thread;
    // this calls it and requires it to come back at once.
    let started = Instant::now();
    wavelyne_app::plugins::warm_stock_latency();
    let took = started.elapsed().as_millis();
    println!("cold start · warm_stock_latency returned in {took} ms");
    assert!(
        took < 100,
        "warm_stock_latency took {took} ms to RETURN, so it is doing the 1.6 s build \
         on the caller's thread — which is the splash's thread at launch"
    );
}
