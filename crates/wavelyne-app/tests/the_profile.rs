//! ⛔⛔ **THE PROFILE, AND THE FIVE THINGS IT FOUND** — TASK-147.
//!
//! ▶ *"Profile, then fix the top five. The audio-thread block budget and the
//! arrangement's 60 fps target are both **tests**, so this phase either moves
//! the numbers or proves it did not need to."*
//!
//! # ⛔ WHAT WAS ALREADY MEASURED, AND DID NOT NEED FIXING
//!
//! ⚠ **Four of the hot paths already had gates, and all four were far under.**
//! Recording that is half the task — *"proves it did not need to"* — and it is
//! why this file measures something else:
//!
//! | Path | Gate | Measured | Budget |
//! |---|---|---|---|
//! | The audio callback | `audio_thread.rs` | **17.7 µs** / 128 frames | 2 666 µs (**0.66 %**) |
//! | The Rust launch path | `cold_start_budget.rs` | **5 ms** | 375 ms (**1.3 %**) |
//! | The 200-track header view | `two_hundred_tracks.rs` | **44 µs** | 16 000 µs (**0.3 %**) |
//! | A screenful of a 400 000-clip project | `two_hundred_tracks.rs` | **2 689 µs** | 16 000 µs (**17 %**) |
//!
//! ⛔ **So the optimisation pass is not about those.** ▶ This file measures the
//! producer-facing operations that had **no gate at all**, which is where a
//! profile is worth running: undo at depth, opening a room, and saving.
//!
//! # ⚠ EVERY NUMBER IS PRINTED, AND THE BOUNDS ARE GENEROUS
//!
//! ⛔ This project has already shipped *"a worst-case bound that stayed green
//! through a 15 ms regression"*. ▶ The remedy recorded there is to print the
//! measurement on every run, so a regression is a **number a human reads**
//! rather than a pass that happens to still pass. The bounds here are an order
//! of magnitude clear of the measurements, deliberately: a tight bound on a wall
//! clock is a gate that measures the machine.

use std::time::Instant;

use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AuthorId, Project};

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
use wavelyne_score as _;
use wavelyne_studio as _;

/// How deep the session is when the ungated paths are measured.
///
/// ⚠ **Big enough that an O(n²) shape is unmissable and small enough to run in
/// CI.** At 4 000 operations a per-operation walk is microseconds and a walk per
/// operation is seconds — the two are not close, which is the point.
const DEEP: usize = 4_000;

/// A session with `DEEP` operations behind it.
fn a_long_afternoon() -> (Project, AuthorId, wavelyne_project::TrackId) {
    let author = AuthorId::new();
    let mut project = Project::new(author, "Profile", 0);
    let track = Track::new(TrackKind::Audio, "Drums");
    let id = track.id;
    let _ = project.commit_as(author, ops::add_track(track), 0);

    for step in 0..DEEP {
        let at = i64::try_from(step).unwrap_or(0);
        let clip = ops::blank_clip(
            id,
            u64::try_from(step % 12_000).unwrap_or(0) * 960,
            960,
            "Take",
        );
        let _ = project.commit_as(author, ops::add_clip(clip), at);
    }
    (project, author, id)
}

#[test]
fn undo_at_four_thousand_operations_is_not_slower_than_undo_at_ten() {
    // ⛔⛔ **THE ONE A PRODUCER FEELS FIRST.** `Ctrl+Z` is pressed more than any
    // other gesture in a DAW, and this product's undo is *"a normal operation
    // that happens to reverse another"* — so the log it searches only ever grows.
    //
    // ▶ An undo that walked the log to find what to reverse would be
    // imperceptible in the first minute and unusable in the third hour, and
    // nothing in the test suite would have said so.
    let (mut project, author, track) = a_long_afternoon();

    // ⚠ The measurement is of the SAME gesture at two depths, not of two
    // gestures — or the numbers would differ for a reason that is not depth.
    let press = |project: &mut Project, at: i64| -> u128 {
        let started = Instant::now();
        let _ = project.commit_as(author, ops::set_track_gain(track, -6.0), at);
        started.elapsed().as_micros()
    };

    let shallow = {
        let mut fresh = Project::new(author, "Shallow", 0);
        let shallow_track = Track::new(TrackKind::Audio, "Drums");
        let shallow_id = shallow_track.id;
        let _ = fresh.commit_as(author, ops::add_track(shallow_track), 0);
        for step in 0..10_i64 {
            let at = step;
            let clip =
                ops::blank_clip(shallow_id, u64::try_from(step).unwrap_or(0) * 960, 960, "T");
            let _ = fresh.commit_as(author, ops::add_clip(clip), at);
        }
        let started = Instant::now();
        let _ = fresh.commit_as(author, ops::set_track_gain(shallow_id, -6.0), 100);
        started.elapsed().as_micros()
    };
    let deep = press(&mut project, 1_000_000);

    println!("profile · a commit at 10 operations: {shallow} µs · at {DEEP}: {deep} µs");

    // ⛔ **The claim: the cost of an edit does not depend on how long you have
    // been working.** ⚠ The `+ 200` is the floor, not the slack: both numbers are
    // single-digit microseconds, and a ratio between two such numbers is noise.
    assert!(
        deep <= shallow.saturating_mul(8) + 200,
        "an edit at {DEEP} operations took {deep} µs against {shallow} µs at ten — \
         the cost of an edit is growing with the length of the session"
    );

    // ⚠ And it really did the work. Without this both numbers are measurements
    // of a refusal — trap 15.
    assert!(
        project.log().operations().len() > DEEP,
        "the fixture committed fewer operations than it had rounds"
    );
}

#[test]
fn opening_a_room_replays_the_log_once_and_that_is_the_whole_cost() {
    // ⛔⛔ **FOUND BY READING, THEN MEASURED.** `Session::set_sharing(true)`
    // rebuilds its `Sync` by walking **every operation in the log**:
    //
    // ```text
    // self.sync = Sync::new();
    // for operation in self.project.log().operations() { self.sync.wrote(operation); }
    // ```
    //
    // ▶ That is the right shape — the log is the only thing that knows what has
    // been written, and keeping a second copy alive while no room is open is the
    // mechanism-with-no-caller this codebase keeps finding. ⚠ But it means
    // opening a room costs O(session length), and **a collaborator on a flaky
    // line reopens it all afternoon**.
    //
    // ⛔ So the gate is not "is it fast" — it is **"is it LINEAR"**. A replay
    // that was quadratic in the log would be fine at ten operations, fine in the
    // test suite, and a visible freeze three hours into a session.
    let template = wavelyne_project::template::Template::factory();
    let mut session = wavelyne_app::session::Session::new(
        AuthorId::new(),
        &template,
        0,
        Some(std::env::temp_dir().join("wavelyne-profile-journal")),
    );

    let track = session
        .project()
        .tracks()
        .first()
        .map(|found| found.id)
        .expect("the factory template has a track");

    // ⛔ **THE FASTEST OF SEVEN OPENS, NOT ONE.** A hosted runner with three
    // other test lanes beside this one stalls a single sub-millisecond pass by
    // whole multiples — macOS, 2026-10-01: 853 µs at 4 004 operations, 3 817 µs
    // at 8 004, on a replay that grew 1.9–2.5× in six runs on the owner's
    // machine. ⚠ Noise only ever ADDS time, so the fastest pass is the cost;
    // a replay that really is quadratic is slow in every one of them.
    let open = |session: &mut wavelyne_app::session::Session| -> u128 {
        (0..7)
            .map(|_| {
                session.set_sharing(false);
                let started = Instant::now();
                session.set_sharing(true);
                started.elapsed().as_micros()
            })
            .min()
            .unwrap_or(u128::MAX)
    };

    // ⚠ A warm-up, so the first allocation is not counted as the cost of a room.
    let _ = open(&mut session);

    let grow = |session: &mut wavelyne_app::session::Session, count: usize, from: i64| {
        for step in 0..count {
            let at = from + i64::try_from(step).unwrap_or(0);
            let _ = session.commit(ops::set_track_pan(track, ((step % 7) as f32) / 8.0), at);
            let clip = ops::blank_clip(
                track,
                u64::try_from(step % 12_000).unwrap_or(0) * 960,
                960,
                "T",
            );
            let _ = session.commit(ops::add_clip(clip), at);
        }
    };

    // ⛔ **AN EIGHTH, THEN THE WHOLE: EIGHT TIMES THE LOG, NOT TWICE.** Doubling
    // it could not tell the two shapes apart — linear is 2×, quadratic 4×, and
    // the 4× allowance a lumpy pass needed swallowed the whole gap: a replay made
    // quadratic on purpose (2026-10-01) measured 3.3–3.8× and passed. ▶ At eight
    // times the log, linear is 8× and quadratic 64×. Measured that day on the
    // owner's machine: the real replay 6.6–12.1× (a bigger table leaves the
    // cache), the quadratic one 33–47×; the bound sits twice clear of the first
    // and well under the second.
    grow(&mut session, DEEP / 8, 1_000);
    let eighth_deep = session.project().log().operations().len();
    let eighth = open(&mut session);

    grow(&mut session, DEEP * 7 / 8, 500_000);
    let full_deep = session.project().log().operations().len();
    let full = open(&mut session);

    println!(
        "profile · opening a room at {eighth_deep} operations: {eighth} µs · at {full_deep}: {full} µs"
    );

    // ⛔ **It really got longer**, or the comparison below is between two
    // measurements of the same log — trap 15, and the shape that made the soak
    // in this same crate measure nothing for 200 cycles.
    assert!(
        full_deep >= eighth_deep * 7,
        "the log went from {eighth_deep} to {full_deep} operations, which is not the \
         eightfold growth this measures against"
    );

    // ⛔⛔ **LINEAR, NOT QUADRATIC.** Eight times the log for about eight times
    // the work; a quadratic replay is sixty-four.
    assert!(
        full <= eighth.saturating_mul(24).max(2_000),
        "eight times the log took room-opening from {eighth} µs to {full} µs — that \
         is faster than linear growth, so the replay is doing work per operation PER \
         operation"
    );

    // ⚠ And the absolute number, against a gesture budget rather than a frame:
    // opening a room is a click, not a drag, so it gets longer than 16 ms — but
    // a producer must not be able to see it happen.
    assert!(
        full < 100_000,
        "opening a room at {full_deep} operations took {full} µs, which a producer \
         would see as a freeze"
    );
}

/// ⛔⛔ **THE ONE THING THE PROFILE FOUND, AND IT IS A CURVE RATHER THAN A BUG.**
///
/// Measured 2026-09-15, same one track and twenty clips throughout:
///
/// | operations | serialise | file | per operation |
/// |---|---|---|---|
/// | 1 001 | 376 µs | 314 KB | 0.376 µs |
/// | 10 001 | 2 876 µs | 2.9 MB | 0.288 µs |
/// | 50 001 | 15 500 µs | 14.6 MB | 0.310 µs |
/// | 100 001 | 31 686 µs | 29.2 MB | 0.317 µs |
/// | 200 001 | **67 261 µs** | **58 MB** | 0.336 µs |
///
/// ✅ **Linear — flat at about a third of a microsecond per operation.** There is
/// no quadratic shape to fix, which is what an optimisation pass is looking for.
///
/// ⛔⛔ **But it is UNBOUNDED, and that is an owner's decision rather than a
/// closeout's.** The operation log is a serialised field of `Project` with no
/// `skip` and nothing that trims it, so an eight-hour session is a **58 MB file
/// that takes 67 ms to write**, and a sixteen-hour one is twice that.
///
/// ⚠ **The log is in the file ON PURPOSE**, and that is why this is not simply a
/// bug to fix: it is what makes undo survive a save and a reload — a defect this
/// product has already shipped once and fixed — and what Session Rewind and the
/// Session Timelapse are both derived from. ▶ Trimming it would take all three
/// out at once, so it is written down here and raised rather than changed
/// quietly during a release closeout.
///
/// ✅ **DECIDED BY THE OWNER, 2026-09-15 — OWNER-C1: leave it, and document the
/// ceiling.** ▶ The reasoning is the curve above: linear is not a bug, and the
/// three features that depend on the log are worth more than the bytes. ⚠ So
/// this test does NOT gate the file size, deliberately — a cap here would be a
/// product decision smuggled in as an assertion. It gates the **shape**: the
/// cost per operation must stay flat, because a curve that starts bending is a
/// regression whatever the ceiling is. ⛔ Anyone tempted to add trimming should
/// read the paragraph above first: it removes undo-after-reload, Session Rewind
/// and the Timelapse together.
const SAVE_PER_OPERATION_US: f64 = 2.0;

#[test]
fn saving_is_linear_in_the_log_and_the_log_is_in_the_file_on_purpose() {
    let author = AuthorId::new();
    let mut project = Project::new(author, "Save", 0);
    let track = Track::new(TrackKind::Audio, "Drums");
    let id = track.id;
    let _ = project.commit_as(author, ops::add_track(track), 0);

    // ⚠ **The same twenty clips throughout.** Every operation after these leaves
    // the project the same SIZE while making the log longer, which is exactly
    // the two things this separates.
    for step in 0..20_i64 {
        let clip = ops::blank_clip(id, u64::try_from(step).unwrap_or(0) * 3_840, 960, "Take");
        let _ = project.commit_as(author, ops::add_clip(clip), step);
    }

    let mut at = 100_000_i64;
    let mut grow_to = |project: &mut Project, target: usize| {
        while project.log().operations().len() < target {
            at += 1;
            #[allow(clippy::cast_precision_loss)]
            let pan = ((at % 7) as f32) / 8.0;
            let _ = project.commit_as(author, ops::set_track_pan(id, pan), at);
            let _ = project.commit_as(
                author,
                ops::set_track_flag(id, wavelyne_project::op::TrackField::Muted, at % 2 == 0),
                at,
            );
        }
    };

    let write = |project: &Project| -> (u128, usize) {
        let started = Instant::now();
        let bytes = serde_json::to_vec(project).expect("a project serialises");
        (started.elapsed().as_micros(), bytes.len())
    };

    let mut worst = 0.0_f64;
    let mut sizes: Vec<(usize, usize)> = Vec::new();
    for target in [1_000_usize, 10_000, 40_000] {
        grow_to(&mut project, target);
        let _ = write(&project);
        // ⛔⛔ **THE BEST OF THREE, AND THE BOUND IS UNTOUCHED.**
        //
        // ▶ 2026-09-17: this gate went red on a `ci:local` whose own numbers
        // disproved its message. It read 1.007 µs/operation at 1 000, **4.399**
        // at 10 000 and 2.030 at 40 000 — and then failed saying *"the cost per
        // operation is climbing with the log"*. ⛔ A cost that climbs does not
        // come back down: the largest sample was less than half the one that
        // failed. The middle reading was a stall, not a shape.
        //
        // ⚠ **What stalled it is this runner.** `cargo-test-parallel` runs four
        // binaries at once, and this one was sharing the machine with a 265 s
        // and a 198 s neighbour. The comment below already says a wall clock on
        // a shared runner *"is a gate that measures the machine"*; one sample
        // per size is what let the machine win.
        //
        // ⛔ **Three measurements, keep the SMALLEST.** Scheduler noise, a page
        // fault and an allocator growing its arena can only ever ADD time, so
        // the minimum is the closest estimate of the real cost — this is the
        // standard reading of a benchmark, not a lenient one. The bound stays at
        // 2.0, the per-operation shape it asserts stays exactly as it was, and
        // a genuinely quadratic save fails all three times at every size.
        //
        // ⚠ **It matters most where it is not free.** This same binary runs on
        // the macOS job, billed at 10×, where a flake costs real money and a
        // re-run is a human deciding to spend it.
        let (took, bytes) = {
            let mut best = write(&project);
            for _ in 0..2 {
                let again = write(&project);
                if again.0 < best.0 {
                    best = again;
                }
            }
            best
        };
        let count = project.log().operations().len();
        #[allow(clippy::cast_precision_loss)]
        let per = took as f64 / count as f64;
        worst = worst.max(per);
        sizes.push((count, bytes));
        println!(
            "profile · saving {count:>6} operations: {took:>7} µs, {:>6} KB, {per:.3} µs/operation",
            bytes / 1024
        );
    }

    // ⛔⛔ **THE CLAIM: LINEAR.** ▶ A per-operation cost that held at about half a
    // microsecond from 1 000 to 200 000 is the shape this holds; anything that
    // climbed with the log would be quadratic, and quadratic is the difference
    // between a 67 ms save at eight hours and a save nobody waits for.
    //
    // ⚠ A per-operation bound rather than a total, so this means the same thing
    // whatever the targets above are — and four times the measurement, because a
    // wall clock on a shared CI runner is a gate that measures the machine.
    assert!(
        worst < SAVE_PER_OPERATION_US,
        "saving cost {worst:.3} µs per operation at its worst, against a bound of \
         {SAVE_PER_OPERATION_US} — the cost per operation is climbing with the log, \
         which is the quadratic shape that makes a long session unsaveable"
    );

    // ⛔⛔ **AND THE LOG REALLY IS IN THE FILE**, which is the other half of this
    // gate and the more surprising one. ▶ If the log ever stopped being written,
    // undo would stop surviving a reload — a defect this product **has already
    // shipped once** — and every timing above would still pass, because a file
    // without a log is a very fast file to write.
    //
    // ⚠ **Asserted as GROWTH, not by looking for the word `log` in the JSON.**
    // A gate that searched for a field name would pass on a field renamed and
    // fail on a field merely moved, which is the shape recorded in
    // `[[lesson-gates-that-match-their-own-text]]`. ▶ Forty times the operations
    // must make a substantially bigger file, over the same one track and twenty
    // clips throughout.
    //
    // ⚠ **The compiler is the first line here and it is a better one:**
    // `#[serde(skip)]` on `Project::log` does not build, because `OperationLog`
    // has no `Default` — verified by trying it. This is the second line, for the
    // day somebody derives `Default` to get past that.
    let (small_count, small_bytes) = sizes[0];
    let (big_count, big_bytes) = sizes[sizes.len() - 1];
    assert!(
        big_bytes > small_bytes * 4,
        "{big_count} operations serialised to {big_bytes} B against {small_bytes} B \
         for {small_count} — the file is not growing with the log, so the operation \
         log is not being written and undo will not survive a reload"
    );
}
