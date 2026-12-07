//! ⛔⛔ **WHAT THE REPLAY COSTS, AND THAT IT STAYS LINEAR** — TASK-120, FR-060.
//!
//! ⚠ **This replaces § F-25's `timelapse_cost.rs`, which measured a mechanism
//! that no longer exists.** That gate held a background capture loop under 1 %
//! CPU with a 200-track project open. There is no capture loop: the owner voided
//! it on 2026-09-09 and the frames are derived at export time instead. So the
//! cost moved, and this measures where it moved to.
//!
//! # ⛔ The claim is a SHAPE, not a millisecond
//!
//! ⚠ **Trap: a gate that measures the machine.** A wall-clock bound on a
//! developer laptop passes on a fast machine and fails on a loaded one, and this
//! project has already shipped a worst-case bound that stayed green through a
//! 15 ms regression. ▶ What is asserted here instead is the **growth**: doubling
//! the frame count must not double the work, because the work is one forward
//! walk of the log whatever the frame count is.
//!
//! ⛔ **That is the bug this gate exists to catch, and it is a real one.** The
//! obvious implementation replays from zero for every frame — `replay_to(.., at,
//! None)` in a loop — which is O(frames × operations) and, at 1 800 frames over
//! a long session, is minutes. The shipped one keeps a single shadow project and
//! walks it forward, which is O(operations). Those two differ by a factor the
//! frame count chooses, so comparing two frame counts separates them.
//!
//! ⚠ **What a frame costs is measured, not assumed.** On the machine this was
//! written on, one walk of 20 000 operations is ~100 ms and one 640×360 frame is
//! ~18 ms — so the two are within an order of magnitude of each other, and an
//! earlier draft of this gate that compared two FRAME COUNTS could not tell them
//! apart at all. It went red on correct code, which is how the numbers above
//! came to be measured rather than guessed.

use std::sync::OnceLock;
use std::time::Instant;

use wavelyne_app::timelapse::{plan, write, FrameSize, TimelapseOptions};
use wavelyne_project::id::AuthorId;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, Project};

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

/// How many operations the long session holds.
///
/// ⚠ Long enough that a per-frame replay is unmistakably slower, small enough
/// that the linear version is a blink. ⛔ Above `rewind::SNAPSHOT_EVERY` by a
/// wide margin, so nothing here is accidentally inside one snapshot's window.
const OPERATIONS: usize = 20_000;

/// The fixture, built once. ⚠ Twenty thousand commits is a second or two of
/// real work and three tests want the same one; building it per test would make
/// this file's own runtime the thing somebody optimises.
fn a_long_session() -> &'static Project {
    static ONCE: OnceLock<Project> = OnceLock::new();
    ONCE.get_or_init(build_a_long_session)
}

/// A long session: sixteen tracks and twenty thousand edits across six hours.
fn build_a_long_session() -> Project {
    let author = AuthorId::new();
    let mut project = Project::new(author, "Long", 0);
    let mut now = 0_i64;

    let mut tracks = Vec::new();
    for at in 0..16_u32 {
        let kind = if at % 2 == 0 {
            TrackKind::Audio
        } else {
            TrackKind::Midi
        };
        let track = Track::new(kind, format!("Track {at}"));
        tracks.push(track.id);
        now += 1_000;
        let _ = project.commit_as(author, ops::add_track(track), now);
    }

    let mut at = 0_usize;
    while project.log().operations().len() < OPERATIONS {
        let track = tracks[at % tracks.len()];
        now += 1_000;
        #[allow(clippy::cast_possible_truncation)]
        let tick = (at as u64) * 480;
        let _ = project.commit_as(
            author,
            ops::add_clip(ops::blank_clip(track, tick, 480, "Hit")),
            now,
        );
        at += 1;
    }
    project
}

/// Writes a timelapse to a scratch file and says how long it took.
fn cost(project: &Project, frames: u32) -> std::time::Duration {
    let options = TimelapseOptions {
        seconds: frames,
        fps: 1,
        size: FrameSize::Small,
        include_chapters: false,
    };
    let mut path = std::env::temp_dir();
    path.push(format!(
        "wavelyne-timelapse-cost-{}-{frames}.png",
        std::process::id()
    ));
    let started = Instant::now();
    let written = write(project, options, &[], &path);
    let took = started.elapsed();
    let _ = std::fs::remove_file(&path);
    assert!(
        written.is_ok(),
        "the cost run must actually write something"
    );
    took
}

#[test]
fn the_log_is_walked_once_however_many_frames_are_asked_for() {
    let project = a_long_session();

    // ⚠ A warm run first. The first call pays for the allocator growing and
    // for whatever the filesystem does the first time, and attributing that to
    // the algorithm is how a cost gate reports a regression that is not there.
    let _ = cost(project, 4);

    // ⛔ **Both numbers are measured HERE, on THIS machine, in THIS run.** A
    // millisecond bound would measure the machine — the trap this project has
    // already been caught by, where a worst-case bound stayed green through a
    // 15 ms regression. A ratio between two things measured together cannot.
    //
    // ⛔⛔ **AND THE BEST OF SEVERAL ATTEMPTS, WHICH `ci:linux` FORCED.**
    //
    // ▶ A ratio is the right shape and it was still not enough. `per_frame` is a
    // DIFFERENCE of two timings, and a difference amplifies noise: whatever
    // deschedules the 40-frame run and not the 10-frame run lands in full on the
    // subtraction. ⚠ On the Linux runner, with `cargo-test-parallel`'s four
    // lanes at **851 % average CPU and 1414 % peak**, that pushed one frame to
    // 18.5 ms against a 34.7 ms walk — a ratio of 1.88, and red.
    //
    // ✅ **Measured, not assumed:** the same binary, in the same image and the
    // same volume, run ALONE — **three attempts, three passes.** So the code was
    // never the problem; the gate was reading the scheduler.
    //
    // ▶ **Best-of-N is the standard answer** and it does not weaken anything: the
    // least-contended sample is the honest estimate of what the algorithm costs,
    // and a sabotage is slow in EVERY sample, so the kill survives — which was
    // re-checked rather than assumed, see the sabotage note below.
    const ATTEMPTS: usize = 3;

    let mut best_ratio = 0.0_f64;
    let mut best_frame = 0.0_f64;
    let mut best_walk = 0.0_f64;
    let mut operations = 0_u32;

    for _ in 0..ATTEMPTS {
        let started = Instant::now();
        let planned = plan(project, TimelapseOptions::default());
        let walk = started.elapsed().as_secs_f64();
        operations = planned.operations;

        let few = cost(project, 10).as_secs_f64();
        let many = cost(project, 40).as_secs_f64();
        // ⚠ The MARGINAL cost of one extra frame: the fixed cost of the walk
        // cancels out of the subtraction, leaving only what a frame itself costs.
        let per_frame = (many - few) / 30.0;

        // ⚠ A non-positive difference means the 40-frame run came out no slower
        // than the 10-frame one — noise swamping the signal entirely. That is
        // not evidence of speed, so it is not allowed to win the best-of.
        if per_frame <= 0.0 {
            continue;
        }
        let ratio = walk / per_frame;
        if ratio > best_ratio {
            best_ratio = ratio;
            best_frame = per_frame;
            best_walk = walk;
        }
    }

    assert!(
        operations >= 12_000,
        "the fixture must really be long, or this gate measures nothing"
    );

    // ⛔ **A frame must cost less than half a walk**, and BOTH sides of that
    // were measured rather than argued:
    //
    // - ✅ **Green, three runs:** walk 27–33 ms, frame 5.3–6.0 ms — a ratio near
    //   five, so the bound is met with about 2.5x to spare.
    // - ⛔ **Red, sabotaged** by putting the obvious implementation back —
    //   `shadow = Project::new(…)` before each frame, replaying from zero:
    //   frame 33 ms against a 31 ms walk. It failed, which is the only thing
    //   that makes this gate worth having.
    //
    // ⚠ Neither side is near the line, which is what a ratio between two
    // numbers measured in the same run buys over a millisecond bound.
    assert!(
        best_ratio > 2.0,
        "the best of {ATTEMPTS} attempts still had one frame cost {best_frame:.4}s \
         against a {best_walk:.4}s walk of {operations} operations (ratio \
         {best_ratio:.2}) — the log is being replayed per frame rather than \
         walked once"
    );
}

#[test]
fn planning_a_long_session_walks_the_log_once_and_finds_its_chapters() {
    let project = a_long_session();
    let started = Instant::now();
    let planned = plan(project, TimelapseOptions::default());
    let took = started.elapsed();

    assert!(
        planned.exportable,
        "a four-thousand-operation session is exportable"
    );
    assert!(
        !planned.chapters.is_empty(),
        "a session with tracks, clips and a span has chapters"
    );
    assert!(
        planned.operations >= 12_000,
        "the plan must report the log it read"
    );
    // ⚠ **A ceiling, not a measurement.** One walk of 4 000 operations is
    // milliseconds; this is loose enough to survive a loaded CI machine and
    // tight enough that a quadratic plan — which is what `plan` would become if
    // somebody replayed per chapter candidate — cannot pass it.
    assert!(
        took.as_secs() < 5,
        "planning took {took:?}; a single walk of {} operations cannot",
        planned.operations
    );
}

#[test]
fn the_derivation_does_not_touch_the_callers_project() {
    // ⛔ § F-10's rule, applied here: a replay is a VIEW. `plan` and `write` both
    // build their own shadow, and a producer whose export failed halfway must be
    // exactly where they were.
    let project = a_long_session();
    let before = project.log().operations().len();
    let tracks = project.track_count();
    let end = project.content_end_tick();

    let _ = plan(project, TimelapseOptions::default());
    let mut path = std::env::temp_dir();
    path.push(format!(
        "wavelyne-timelapse-view-{}.png",
        std::process::id()
    ));
    let _ = write(
        project,
        TimelapseOptions {
            seconds: 2,
            fps: 2,
            size: FrameSize::Small,
            include_chapters: false,
        },
        &[],
        &path,
    );
    let _ = std::fs::remove_file(&path);

    assert_eq!(project.log().operations().len(), before);
    assert_eq!(project.track_count(), tracks);
    assert_eq!(project.content_end_tick(), end);
}
