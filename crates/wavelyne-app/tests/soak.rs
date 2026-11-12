//! ⛔⛔ **THE LONG-SESSION SOAK** — TASK-146.
//!
//! ▶ *"An eight-hour soak with record, undo, plugin load/unload and a room open.
//! Leaks show up here and nowhere else, and the beta is where users will have
//! found the symptom without the cause."*
//!
//! # ⛔ AN EIGHT-HOUR TEST IS NOT A GATE, SO THIS IS TWO THINGS
//!
//! ⚠ **The long form is the owner's**, and it is the same file: `SOAK_CYCLES` is
//! read from the environment, so
//!
//! ```text
//! SOAK_CYCLES=200000 cargo test -p wavelyne-app --test soak -- --nocapture
//! ```
//!
//! is the eight-hour run, and the default is the CI-sized one. ▶ One body, two
//! durations — a separate long test would be a second implementation that only
//! runs when somebody remembers it, and would drift.
//!
//! # ⛔⛔ WHAT A LEAK LOOKS LIKE HERE, AND WHAT IS NOT ONE
//!
//! ⚠ **The operation log GROWS BY DESIGN and that is not a leak.** Every edit is
//! an `Operation` kept for ever — undo is *"a normal operation that happens to
//! reverse another"*, so an undo makes the log **longer**, not shorter. A soak
//! that asserted "memory does not grow" would be asserting against the
//! architecture and would have to be weakened until it meant nothing.
//!
//! ▶ **So what is measured is the growth PER CYCLE, and whether it is
//! CONSTANT.** A log that grows by a fixed amount per edit is correct. Anything
//! that grows by more each time round — a cache nobody evicts, a `Vec` cloned
//! into itself, a map keyed by something new every pass — is the leak, and it is
//! the shape that only shows up over hours.
//!
//! # ⚠ THE COUNTING ALLOCATOR IS COPIED, NOT SHARED
//!
//! ⛔ An integration test is its own binary and cannot import another's. A
//! `#[global_allocator]` in particular has to be declared in the crate that
//! wants it. ▶ `audio_thread.rs` carries its own for the same reason; this is the
//! same shape, narrowed to what a soak needs — **live** allocations, rather than
//! whether a window allocated at all.
//!
//! # ⛔⛔ AND IT IS PROCESS-WIDE, WHICH IS WHY EVERY MEASUREMENT TAKES A LOCK
//!
//! ⛔⛔ **A counting allocator counts the WHOLE PROCESS, and `cargo test` runs
//! this file's tests on PARALLEL THREADS.** So a measurement that does not
//! exclude the others is not a measurement of anything: it is this test's
//! allocations plus whatever the other three happened to be doing.
//!
//! ⚠ **This was not reasoned about — it was found.** The room test reported
//! *"early 27572 B, late 65604 B"* and failed, naming a per-room leak. Run on its
//! own the same code reports **0 B at 200, 400, 800 and 1600 cycles**. ▶ The
//! climb was `a_long_session_...` allocating next door, and a soak that had been
//! written to a looser bound would have PASSED and called it noise.
//!
//! ▶ So [`MEASURING`] is taken for the whole body of every test that reads
//! [`live`]. ⚠ Not around the individual reads — around the body, because the
//! work between two reads must be this test's alone as well.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};

use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AuthorId, Project};

// ⚠ Named rather than the lint weakened.
use engine as _;
use freally_extract as _;
use freally_library as _;
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;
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

// ── The allocator ───────────────────────────────────────────────────────────

/// Bytes handed out and not yet given back.
static LIVE: AtomicUsize = AtomicUsize::new(0);

struct Watching;

// ⛔ `unsafe impl` is required by `GlobalAlloc` itself; every method forwards to
// `System` after adjusting one counter.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for Watching {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LIVE.fetch_add(layout.size(), Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }

    // ⛔ `realloc` is not left to the default. An allocator that grows in place
    // calls neither `alloc` nor `dealloc`, and `Vec::push` on a nearly-full
    // vector is exactly that case — so a grow-in-place would be invisible.
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        LIVE.fetch_add(new_size.saturating_sub(layout.size()), Ordering::Relaxed);
        LIVE.fetch_sub(layout.size().saturating_sub(new_size), Ordering::Relaxed);
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        LIVE.fetch_add(layout.size(), Ordering::Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Watching = Watching;

/// Bytes currently held.
fn live() -> usize {
    LIVE.load(Ordering::Relaxed)
}

/// ⛔⛔ **Held for the whole body of any test that reads [`live`].** See the
/// header: the allocator is the process's, the test threads are not.
static MEASURING: Mutex<()> = Mutex::new(());

/// ⚠ **A poisoned lock is not a reason to stop.** One soak failing its assertion
/// poisons this for the others, and reporting three spurious failures behind the
/// real one is how a red suite stops being read.
fn alone() -> MutexGuard<'static, ()> {
    MEASURING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

// ── The session under soak ──────────────────────────────────────────────────

/// How many times round. ⚠ The CI number; the owner's eight-hour run overrides
/// it from the environment.
fn cycles() -> usize {
    std::env::var("SOAK_CYCLES")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(400)
}

/// A project with something on it, built once outside every measurement.
fn opened() -> (Project, AuthorId, wavelyne_project::TrackId) {
    let author = AuthorId::new();
    let mut project = Project::new(author, "Soak", 0);
    let track = Track::new(TrackKind::Audio, "Drums");
    let id = track.id;
    let _ = project.commit_as(author, ops::add_track(track), 0);
    (project, author, id)
}

/// ⛔ **One producer's minute**: an edit, a mixer move, and taking it back.
///
/// ⚠ Deliberately the gestures TASK-146 names that a project can make without a
/// window — a clip added and removed, and the coalescing fader path, which is
/// the one with a cache in it.
///
/// ⛔⛔ **RETURNS WHAT IT COMMITTED, and the caller must check.** ▶ The first
/// version of this threw the `Result` away with `let _ =`, and the late half of
/// the soak spent 200 cycles committing **nothing**: it placed clips 833 minutes
/// into a project that runs to 120, every call returned
/// `OutOfRange { what: "the timeline" }`, and the gate compared *1048 B/cycle*
/// against *0 B/cycle* and passed. ⚠ A soak that does no work is not a soak that
/// found no leak — trap 15, and it took a sabotage to see it.
fn one_cycle(
    project: &mut Project,
    author: AuthorId,
    track: wavelyne_project::TrackId,
    step: usize,
) -> usize {
    // ⛔ **The position WRAPS.** A clip's home has to be inside the timeline, and
    // `SOAK_CYCLES=200000` would otherwise walk straight out of it again. ▶ The
    // clip is removed in the same cycle, so a repeated position collides with
    // nothing. ⚠ 12 000 slots is about 100 minutes — inside the 120 the product
    // allows, with room to spare.
    let slot = u64::try_from(step % 12_000).unwrap_or(0);
    let at = i64::try_from(step).unwrap_or(0);

    let mut landed = 0_usize;
    let mut commit =
        |project: &mut Project, gesture, what: &str| match project.commit_as(author, gesture, at) {
            Ok(Some(_)) => landed += 1,
            Ok(None) => panic!("{what} at step {step} changed nothing, so the soak idled there"),
            Err(why) => panic!("{what} at step {step} was refused: {why:?}"),
        };

    let clip = ops::blank_clip(track, slot * 960, 960, "Take");
    let clip_id = clip.id;
    commit(project, ops::add_clip(clip), "add_clip");
    // ⚠ **A moving value.** Held at one gain it is a no-op after the first
    // cycle, which is how the first version of this committed exactly ONE `Mix`
    // over 464 cycles without anything saying so.
    // ⚠ **Never 0 dB**, which is where a track starts: at step 0 that is a
    // commit asking for the value already held, the product correctly answers
    // `Ok(None)`, and the cycle idles. Found by the check three lines down.
    #[allow(clippy::cast_precision_loss)]
    let gain = -1.0 - (step % 24) as f32 / 2.0;
    commit(project, ops::set_track_gain(track, gain), "set_track_gain");
    commit(project, ops::remove_clips(&[clip_id]), "remove_clips");
    landed
}

/// ⛔ What [`one_cycle`] commits when everything lands, and the number the
/// measurement is checked against.
const PER_CYCLE: usize = 3;

/// ⛔⛔ **How much dearer the last edit of a session may be than the first.**
///
/// ⚠ **Chosen from measurement, not from caution.** Correct code measures 1.0–1.2
/// across 400, 2000 and 6000 cycles; the `Vec<Vec<u8>>` sabotage measures 2.7 and
/// climbs with the session. ▶ Two sits clear of the first and under the second.
/// A ×3 was the first guess and it let that sabotage through at every size.
const CLIMB: usize = 2;

#[test]
fn a_long_session_grows_by_a_constant_amount_per_edit() {
    let _alone = alone();
    let rounds = cycles();
    let (mut project, author, track) = opened();

    // ⚠ **A warm-up, outside every measurement.** The first passes grow every
    // `Vec` in the project to its working size, and counting that as a leak
    // would make the gate fail on correct code and then be weakened.
    for step in 0..64 {
        one_cycle(&mut project, author, track, step);
    }

    let measure = |project: &mut Project, from: usize, count: usize| -> (usize, usize) {
        let before = live();
        let mut landed = 0;
        for step in 0..count {
            landed += one_cycle(project, author, track, from + step);
        }
        (live().saturating_sub(before), landed)
    };

    // ⛔⛔ **THE FIRST TENTH AGAINST THE LAST, not half against half.** ▶ A
    // per-cycle cost that climbs with the log is diluted by everything between,
    // and halves put the two measurements' midpoints only a factor of ~2 apart.
    // Deciles put them nine apart, which is the difference between a leak this
    // can see and one it cannot.
    //
    // ⚠ **This was not a preference — the halves version LET A SABOTAGE
    // THROUGH.** A `Vec<Vec<u8>>` growing with the log (the "cache nobody
    // evicts" the header names) moved the halves from 1152/1275 to 2722/4675 —
    // a ratio of 1.72 that a ×3 bound waves past. See the bound below.
    let tenth = (rounds / 10).max(1);
    let (early, early_landed) = measure(&mut project, 1_000, tenth);
    let middle = rounds - tenth * 2;
    for step in 0..middle {
        one_cycle(&mut project, author, track, 1_000 + tenth + step);
    }
    let (late, late_landed) = measure(&mut project, 1_000 + tenth + middle, tenth);

    let per_cycle_early = early / tenth;
    let per_cycle_late = late / tenth;
    println!(
        "soak · {rounds} cycles · first tenth {per_cycle_early} B/cycle, last tenth \
         {per_cycle_late} B/cycle ({} operations in the log)",
        project.log().operations().len()
    );

    // ⛔⛔ **IT REALLY DID THE WORK — CHECKED FIRST, AND EXACTLY.** ▶ This is the
    // assertion the first version got wrong: it asked only that the log was
    // longer than the cycle count, which a soak doing a third of its work
    // satisfies comfortably. ⚠ Exact, so silence is impossible.
    assert_eq!(
        (early_landed, late_landed),
        (tenth * PER_CYCLE, tenth * PER_CYCLE),
        "the two measured tenths committed {early_landed} and {late_landed} operations \
         where {} were asked for — the numbers above are of different amounts of work",
        tenth * PER_CYCLE
    );

    // ⛔⛔ **THE CLAIM: the cost of the ten-thousandth edit is the cost of the
    // hundredth.** A log that grows linearly is correct; anything that grows by
    // MORE each pass is the leak, and it is the only shape eight hours finds
    // that eight seconds does not.
    assert!(
        per_cycle_late <= per_cycle_early.saturating_mul(CLIMB).max(4_096),
        "the last tenth of the session cost {per_cycle_late} B per edit against the \
         first tenth's {per_cycle_early} B — something grows faster than the work does"
    );
}

#[test]
fn an_hour_of_fader_movement_is_one_operation_and_flat_memory() {
    let _alone = alone();
    // ⛔⛔ **THE GESTURE THAT WOULD OTHERWISE EAT A SESSION.** A fader drag
    // commits **per frame** — sixty a second — and an hour of mixing is a quarter
    // of a million of them. ▶ `OpKind::Mix` coalesces, so the log keeps ONE, and
    // that is the only reason an afternoon's mixing is not an afternoon's undo
    // presses. This is the soak that holds it.
    //
    // ⚠ **This test was written the other way round and was WRONG.** It asserted
    // the log grew with every gain change, and its own negative control failed
    // with *"no operation was committed"* — because 400 of them had merged into
    // one. ▶ The failure was the finding: what needed defending was the
    // coalescing, not growth through it.
    let rounds = cycles();
    let (mut project, author, track) = opened();

    for at in 0..64 {
        let _ = project.commit_as(author, ops::set_track_gain(track, -3.0), at);
    }

    let before_live = live();
    let before_log = project.log().operations().len();

    // ⚠ A moving value, not one repeated: a log that discarded no-op commits
    // would pass this while coalescing nothing.
    let gain_at = |step: usize| {
        #[allow(clippy::cast_precision_loss)]
        let twelfth = (step % 12) as f32;
        -(1.0 + twelfth * 1.5)
    };
    for step in 0..rounds {
        let at = 1_000 + i64::try_from(step).unwrap_or(0);
        let _ = project.commit_as(author, ops::set_track_gain(track, gain_at(step)), at);
    }

    let grew = live().saturating_sub(before_live);
    let added = project.log().operations().len() - before_log;
    println!("soak · {rounds} fader frames became {added} operation(s), {grew} B held");

    // ⛔ **One drag is one undo press.** ⚠ "A handful" rather than "exactly one":
    // a coalescing run closes when anything else is committed, and a gate
    // demanding exactly one would be asserting about `append_coalescing`'s
    // internals rather than about what a producer sees.
    assert!(
        added < rounds / 8,
        "{rounds} fader frames became {added} operations — they are not coalescing, \
         and an hour of mixing would be a quarter of a million undo presses"
    );

    // ⛔⛔ **And the memory is FLAT**, which is the half a leak hunter cares
    // about: a merged operation is rewritten in place, so the ten-thousandth
    // frame of a drag must cost what the tenth did.
    assert!(
        grew < 128 * 1024,
        "{rounds} coalesced fader frames held on to {grew} B — the run is accumulating \
         something instead of rewriting one operation"
    );

    // ⛔ **And the fader really moved, all the way to the last frame.** Without
    // this the two numbers above are measurements of nothing — trap 15. ⚠ It is
    // the LAST value, not any value: a log that merged by keeping the FIRST
    // would leave the project on frame one and every byte count would agree.
    let want = gain_at(rounds - 1);
    let found = project.track(track).map_or(f32::NAN, |found| found.gain_db);
    assert!(
        (found - want).abs() < 1e-6,
        "the last fader frame asked for {want} dB and the track is at {found} dB — \
         the coalesced operation is not carrying the newest value"
    );
}

#[test]
fn a_room_that_opens_and_closes_all_day_leaves_nothing_behind() {
    let _alone = alone();
    // ⛔⛔ **TASK-146 names "a room open".** A room cannot be opened without a
    // network, but the part that leaks is not the socket — it is the per-peer
    // bookkeeping, and that is testable: grants, and the sharing flag they hang
    // off.
    //
    // ▶ `Session::set_sharing(false)` is what drops the tables. If a cycle of
    // open/close left one entry behind, an eight-hour session of a collaborator
    // reconnecting on a flaky line would accumulate thousands.
    let rounds = cycles();
    let template = wavelyne_project::template::Template::factory();
    let mut session = wavelyne_app::session::Session::new(
        AuthorId::new(),
        &template,
        0,
        Some(std::env::temp_dir().join("wavelyne-soak-journal")),
    );

    let track = session
        .project()
        .tracks()
        .first()
        .map(|found| found.id)
        .expect("the factory template has a track");

    for _ in 0..8 {
        session.set_sharing(true);
        session.grant(
            track,
            wavelyne_project::peer::PeerId::new("0000000000000a11"),
        );
        session.set_sharing(false);
    }

    // ⛔ **Early and late, not a total.** ▶ A single total cannot tell a one-off
    // allocation from a per-cycle leak: the first version of this printed
    // *"84720 B behind"* over 400 cycles, and that number means nothing without
    // knowing whether it is still climbing. Halves separate the two.
    let half = rounds / 2;
    let mut spin = |count: usize| -> usize {
        let before = live();
        for _ in 0..count {
            session.set_sharing(true);
            session.grant(
                track,
                wavelyne_project::peer::PeerId::new("0000000000000a11"),
            );
            session.set_sharing(false);
        }
        live().saturating_sub(before)
    };
    let early = spin(half);
    let late = spin(half);
    println!("soak · {rounds} room open/close cycles: early {early} B, late {late} B");

    // ⛔⛔ **THE CLAIM: the thousandth room costs what the first did.** A room
    // that left one entry behind would make `late` climb away from `early`, and a
    // collaborator reconnecting on a flaky line all afternoon is exactly that
    // cycle, thousands of times over.
    //
    // ⚠ **A RATIO, not an absolute bound.** The owner's eight-hour run sets
    // `SOAK_CYCLES=200000`; a fixed byte ceiling would fail that run for being
    // long rather than for leaking, and would then be raised until it meant
    // nothing.
    assert!(
        late <= early.saturating_mul(2).max(64 * 1024),
        "the late room cycles held {late} B against the early ones' {early} B — \
         something per-room is not being dropped with the room"
    );

    assert!(
        session.grants().is_empty(),
        "closing the room left {} grant(s) behind",
        session.grants().len()
    );
    // ⚠ And an absolute floor under the ratio, so a room that leaked steadily
    // from the very first cycle — early and late alike — cannot ride a ratio of
    // one. ▶ Per cycle, for the same reason the ratio is a ratio.
    let per_cycle = (early + late) / rounds.max(1);
    assert!(
        per_cycle < 512,
        "each open/close cycle held on to {per_cycle} B — over an eight-hour session \
         that is not noise, it is a table nobody empties"
    );
}

#[test]
fn the_counting_allocator_is_actually_counting() {
    let _alone = alone();
    // ⛔ **The negative control for this whole file.** Without it every
    // assertion above passes on an allocator hook that was never installed, and
    // a soak that measures nothing looks exactly like a soak that found nothing
    // — trap 15.
    let before = live();
    let held: Vec<u8> = vec![7; 1_000_000];
    let during = live();
    assert!(
        during > before + 900_000,
        "a megabyte was allocated and the counter moved by {} B",
        during.saturating_sub(before)
    );
    drop(held);
    assert!(
        live() < during - 900_000,
        "a megabyte was freed and the counter did not come back down"
    );
}
