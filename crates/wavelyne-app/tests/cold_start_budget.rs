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
use engine as _;
use freally_extract as _;
use freally_library as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use serde_json as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_project as _;
use wavelyne_score as _;
use wavelyne_studio as _;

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
fn the_splash_artwork_is_what_is_actually_drawn() {
    // ⛔⛔ **§ F-21: *"never decode the 2 MB source PNG on the startup path"***.
    //
    // ▶ That rule was written against a 1024x1536 figure downscaled at build
    // time into `splash-1x`, `splash-2x` and a blurred placeholder. Since
    // 2026-09-17 the splash plays `splash.gif` at its own 300x300, so there is
    // no downscale step to check and no source to avoid decoding -- the drawn
    // asset IS the shipped asset.
    //
    // ⚠ **What still matters is the SIZE of the thing on the startup path.**
    // Decode cost is a function of pixels, and this is the one screen whose
    // entire job is to appear immediately, so the bound is kept and pointed at
    // the file that is now decoded.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    // ⚠ Since 2026-12-04 (TASK-1342): the page draws the intro kit's scanner over `logo.png`;
    // a Mac's native splash plays `splash.gif`, the same scanner rendered into one sweep.
    let drawn = root.join("src/assets/splash/splash.gif");
    let still = root.join("src/assets/splash/logo.png");

    let size = |path: &std::path::Path| -> u64 {
        std::fs::metadata(path).map_or_else(
            |_| {
                panic!(
                    "{} is not there -- run scripts/make-splash-assets.mjs",
                    path.display()
                )
            },
            |meta| meta.len(),
        )
    };

    let animation = size(&drawn);
    let poster = size(&still);
    println!("splash - animation {animation} B, still {poster} B");

    // ⛔ **A megabyte is the bound.** ⚠ The GIF is 752 kB of 39 frames and
    // only the FIRST has to decode before the window can paint -- the rest
    // arrive as it plays. A multi-megabyte animation would put the whole decode
    // in front of the first frame again, which is the failure § F-21 names.
    assert!(
        animation < 1024 * 1024,
        "the splash animation is {animation} B -- large enough that decoding it          is back on the critical path the splash exists to stay off"
    );

    // ⚠ The reduced-motion still is drawn INSTEAD of the animation, never as
    // well, so it only has to be smaller than the thing it replaces.
    assert!(
        poster < animation,
        "the reduced-motion still is {poster} B against a {animation} B animation          -- it is not a lighter answer, it is a second one"
    );
}

/// ⛔⛔ **THE STATUS BAR'S LOGO IS ON THE MAIN WINDOW'S PATH, AND IT IS THE SIZE IT IS DRAWN.**
///
/// ▶ Owner, 2026-09-17: *"put this somewhere for my app like the bottom left
/// where the status bar is ... just have it replaying over and over again"*, and
/// then *"not at full size, make the gif a smaller size"*.
///
/// ⛔ **It had been made smaller with CSS, not with pixels.** The artwork is
/// 300x300 and 39 frames; `shell.css` draws it in a 16 px box. So the browser
/// decoded 1.4 MB into roughly 14 MB of frame buffers per window, held them for
/// the whole session because the loop never ends, and threw away 99.7 % of
/// every pixel. This test could only put a ceiling on the waste, at what the
/// file cost, because there was no GIF downscaler in the repository.
///
/// ⛔⛔ **Now there is one** — TASK-679D (the owner, 2026-11-16, with the
/// release build's measurements in hand: *"Shrink the file"*).
/// `scripts/lib/gif.mjs` reads the animation and writes it again, and
/// `scripts/make-splash-assets.mjs` makes the status logo at 48 px: three times
/// the box it is drawn in, replaying as it did. ▶ Since 2026-11-17 it is drawn
/// from the icon (`scripts/lib/status-logo.mjs`, 43 frames, about 80 kB). So the
/// ceiling is what a 48 px animation costs, with room for a redrawn one, and a
/// file back at the artwork's own size fails here.
#[test]
fn the_status_bar_logo_is_the_size_it_is_drawn() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let logo = root.join("src/assets/status/logo.gif");

    let Ok(bytes) = std::fs::read(&logo) else {
        panic!(
            "{} is not there -- run scripts/make-splash-assets.mjs",
            logo.display()
        );
    };
    println!("status bar logo - {} B", bytes.len());

    // ⛔ Its own header says how big its picture is: bytes 6..10, two little-endian
    // words. Three times the 16 px it is drawn at, and never the artwork's 300.
    assert!(
        bytes.starts_with(b"GIF8"),
        "{} is not a GIF",
        logo.display()
    );
    let width = u16::from_le_bytes([bytes[6], bytes[7]]);
    let height = u16::from_le_bytes([bytes[8], bytes[9]]);
    assert_eq!(
        (width, height),
        (48, 48),
        "the status bar's logo is {width}x{height}. It is drawn in a 16 px box: \
         scripts/make-splash-assets.mjs makes it at 48 px, and a copy of the 300 px \
         artwork decodes ninety thousand pixels a frame to draw 256."
    );

    // ⚠ A 48 px, 39-frame animation is about 100 kB. The ceiling is a little above
    // that: a redrawn logo passes, the full-size one (1.4 MB) cannot.
    const CEILING: usize = 200 * 1024;
    assert!(
        bytes.len() < CEILING,
        "the status bar's logo is {} B, over the {CEILING} B ceiling. It is drawn in \
         a 16 px box and replays for the whole session, in every window.",
        bytes.len()
    );

    // ⛔⛔ **AND IT IS THE FILE THE SCRIPT COPIES.** ▶ There was a third copy
    // of these bytes at `src/assets/splash/status-logo.gif`, imported by
    // nothing, because both GIFs were dragged into the tree by hand.
    // `make-splash-assets.mjs` owns the copy now, and a stray one is a file this
    // assertion would not find.
    let stray = root.join("src/assets/splash/status-logo.gif");
    assert!(
        !stray.exists(),
        "{} is back. The status logo lives at src/assets/status/logo.gif and          nothing imports a second copy of it.",
        stray.display()
    );
}

#[test]
fn the_expensive_warm_up_is_not_on_the_launch_thread() {
    // ⛔⛔ **Constructing one `Wavelyne Modelled Synth` costs about 1.6 seconds** — more than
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
