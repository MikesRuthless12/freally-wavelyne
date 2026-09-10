//! ⛔ **FR-012's two numbers, measured rather than asserted in prose.**
//!
//! *"10,000 operations stay under 200 MB and undo in under 16 ms."* The roadmap
//! says to assert both, so both are measured here — the memory with a counting
//! allocator, the latency with a clock.
//!
//! ⚠ **16 ms is one frame at 60 fps, and that is why it is the number.** An undo
//! that takes longer than a frame is an undo the producer sees stutter, which in
//! a DAW is indistinguishable from the transport hiccupping.
//!
//! ⚠ **The memory ceiling is the honest measurement, not an estimate.** A
//! serialised size would have been easier and would have been a different
//! number: the log holds `Operation`s in memory with their `String`s and
//! `Box`es, and that is what has to fit.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use wavelyne_project::history::History;
use wavelyne_project::id::AuthorId;
use wavelyne_project::op::{Edit, OpKind, Operation};
use wavelyne_project::ops;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::Project;

// ⚠ Linked, deliberately unnamed here — see `every_mutation_is_an_op.rs`.
use serde as _;
use serde_json as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

/// How many bytes are live right now, across the whole process.
static LIVE: AtomicUsize = AtomicUsize::new(0);

/// A global allocator that keeps a running total of live bytes.
///
/// ⛔ **Process-wide and always on, unlike `wavelyne-audio`'s.** That gate arms a
/// window around one call because it is asking "did *this* allocate at all";
/// this one is asking "how big did the log get", which is a difference between
/// two readings of the same counter and needs no window. ⚠ Test threads add
/// noise to the absolute value, so the assertion is on the **delta** across
/// building the log, and the test runs alone in its own binary.
struct Counting;

// SAFETY: every method forwards to the system allocator unchanged and only adds
// an atomic counter around it. The pointers, layouts and lifetimes are the
// system allocator's own.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            LIVE.fetch_add(layout.size(), Ordering::Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        unsafe { System.dealloc(ptr, layout) };
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let out = unsafe { System.realloc(ptr, layout, new_size) };
        if !out.is_null() {
            LIVE.fetch_add(new_size, Ordering::Relaxed);
            LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        }
        out
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Commits a gesture, or says exactly what went wrong.
///
/// ⚠ `unwrap`/`expect` are denied by the workspace lints and `clippy.toml`'s
/// test exemption does not reach a free function in an integration test binary.
/// ⛔ The explicit `panic!` is better anyway: `Ok(None)` means the gesture
/// changed nothing, which is a *different* bug from a refusal and used to look
/// identical in the failure output.
fn committed(project: &mut Project, gesture: (OpKind, Vec<Edit>), timestamp: i64) -> Operation {
    match project.commit(gesture, timestamp) {
        Ok(Some(operation)) => operation,
        Ok(None) => panic!("the gesture changed nothing, so it was not recorded"),
        Err(error) => panic!("the gesture was refused: {error}"),
    }
}

/// FR-012's ceiling.
const MEMORY_CEILING: usize = 200 * 1024 * 1024;
/// FR-012's latency budget — one frame at 60 fps.
const UNDO_BUDGET_MICROS: u128 = 16_000;
/// FR-012's operation count.
const OPERATIONS: usize = 10_000;

/// A project carrying `OPERATIONS` real operations, and the history over it.
fn ten_thousand_operations() -> (Project, History, AuthorId, usize) {
    let author = AuthorId::new();
    let mut project = Project::new(author, "Ten thousand", 0);
    let mut history = History::new();

    // ⚠ A spread of tracks rather than one, so the maps are the size a real
    // session would make them and a lookup is not a one-entry special case.
    let mut tracks = Vec::new();
    for n in 0..64 {
        let track = Track::new(TrackKind::Audio, format!("Track {n}"));
        tracks.push(track.id);
        let op = committed(&mut project, ops::add_track(track), n);
        history.observe(&op);
    }

    let before = LIVE.load(Ordering::Relaxed);

    for n in 0..OPERATIONS {
        let track = tracks[n % tracks.len()];
        // ⚠ Renames rather than fader moves: `Mix` coalesces, and a test whose
        // ten thousand operations collapsed into a handful would measure
        // nothing. This is the shape that actually fills the log.
        // ⚠ A name that cannot collide with the one the track was created
        // with. A gesture that changes nothing is correctly NOT recorded, so
        // `Track {n}` for n < 64 produced `Ok(None)` and the log never filled.
        let gesture = ops::rename_track(track, format!("Take {n}"));
        let op = committed(&mut project, gesture, n as i64);
        history.observe(&op);
    }

    let grew_by = LIVE.load(Ordering::Relaxed).saturating_sub(before);
    (project, history, author, grew_by)
}

#[test]
fn ten_thousand_operations_stay_under_two_hundred_megabytes() {
    let (project, history, author, grew_by) = ten_thousand_operations();

    assert_eq!(project.log().len(), OPERATIONS + 64);
    assert_eq!(history.undo_depth(author), OPERATIONS + 64);

    assert!(
        grew_by < MEMORY_CEILING,
        "⛔ {OPERATIONS} operations took {} MB of live memory, and FR-012 allows \
         {} MB. The log holds every operation's before and after — if this has \
         grown, something started storing a whole entity where a field would do.",
        grew_by / 1024 / 1024,
        MEMORY_CEILING / 1024 / 1024
    );

    // ⚠ Reported either way. A budget nobody can see the headroom on is a
    // budget that gets blown by a change nobody connected to it.
    println!(
        "{OPERATIONS} operations: {} bytes live ({:.1} MB), {:.0} bytes each",
        grew_by,
        grew_by as f64 / 1024.0 / 1024.0,
        grew_by as f64 / OPERATIONS as f64
    );
}

#[test]
fn undo_stays_inside_one_frame_at_ten_thousand_operations() {
    let (mut project, mut history, author, _) = ten_thousand_operations();

    // ⚠ Measured at the deep end of the stack, which is where a linear scan
    // would show. A hundred is enough to catch an O(n) undo — at ten thousand
    // operations that is the difference between microseconds and milliseconds —
    // without making the test slow.
    let mut worst = 0_u128;
    let mut total = 0_u128;
    for _ in 0..100 {
        let started = Instant::now();
        let step = history.undo(&mut project, author, 0).unwrap();
        let elapsed = started.elapsed().as_micros();
        assert!(step.is_some());
        worst = worst.max(elapsed);
        total += elapsed;
    }

    println!(
        "undo at {OPERATIONS} operations: worst {worst} µs, mean {} µs, budget \
         {UNDO_BUDGET_MICROS} µs",
        total / 100
    );

    assert!(
        worst < UNDO_BUDGET_MICROS,
        "⛔ the slowest undo took {worst} µs and FR-012 allows {UNDO_BUDGET_MICROS} µs \
         — one frame at 60 fps. An undo that misses a frame is one the producer \
         sees stutter."
    );
}

#[test]
fn undo_all_ten_thousand_and_the_project_is_where_it_started() {
    // ⛔ "Unlimited" is the word FR-012 uses, so the test undoes all of them
    // rather than a sample. ⚠ A depth cap would pass every other test in this
    // file and fail this one.
    let (mut project, mut history, author, _) = ten_thousand_operations();
    let depth = history.undo_depth(author);

    for _ in 0..depth {
        history
            .undo(&mut project, author, 0)
            .unwrap()
            .expect("the stack said there was more to undo");
    }

    assert!(!history.can_undo(author));
    assert_eq!(project.track_count(), 0);
    assert_eq!(history.redo_depth(author), depth);

    // ⚠ And all the way back again.
    for _ in 0..depth {
        history.redo(&mut project, author, 0).unwrap().unwrap();
    }
    assert_eq!(project.track_count(), 64);
    // ⚠ The last rename that landed on the first track: the highest multiple
    // of 64 below OPERATIONS.
    let last = (OPERATIONS - 1) / 64 * 64;
    assert_eq!(project.tracks()[0].name, format!("Take {last}"));
}
