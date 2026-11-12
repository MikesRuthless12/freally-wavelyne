//! ⛔⛔ **KILLED AT TEN POINTS, AND RECOVERED EACH TIME** — TASK-148.
//!
//! ▶ *"Kill the process at ten different points and confirm recovery each time.
//! ⛔ No crash reporter, no phoning home — recovery is local, and the report is
//! written for the user to send if they choose."*
//!
//! # ⛔ WHY THIS EXISTS WHEN `journal.rs` ALREADY HAS SIXTEEN TESTS
//!
//! ⚠ **Those sixteen are very good and they are about FILE STATES.** They
//! truncate a journal at every byte, corrupt a record length, tear a record in
//! half, and require each one to read without panicking. ▶ Every one of them
//! constructs the damaged file **by writing it deliberately**.
//!
//! ⛔⛔ **A process that dies does not write a damaged file deliberately.** It
//! stops between two instructions, with a `BufWriter` half-full, a page not yet
//! on the platter, and destructors that never run. ⚠ The difference is not
//! academic: a journal is *correct* exactly when what survives a real death
//! matches what the tests say survives a simulated one, and nothing in this
//! workspace had ever killed the process to find out.
//!
//! # ⛔ HOW THE KILL IS DONE, AND WHY IT IS `abort`
//!
//! ▶ Each point re-executes **this test binary** as a child, with
//! `WAVELYNE_CRASH_POINT` naming where to die. The child builds a session, does
//! that point's work, and calls [`std::process::abort`].
//!
//! ⚠ **`abort` rather than the parent sending a kill**, and the reason is
//! determinism: an asynchronous kill lands at an instruction nobody chose, so a
//! red run cannot be reproduced and a green one proves nothing in particular.
//! ▶ `abort` is a real death — **no unwinding, no destructors, no flush** — at a
//! point named in the source. ⛔ It is what a power cut does to the process;
//! what it cannot model is the platter, and `io.rs` carries that half.
//!
//! ⚠ **A child that exits 0 is a failed test**, not a passed one: it means the
//! point fell through without aborting, and the parent would then be recovering
//! a session that shut down cleanly. Every case asserts the child really died.
//!
//! # ⛔⛔ WHAT THIS FOUND: THE JOURNAL IS KEYED BY PROJECT ID
//!
//! `journal_path_in` is `dir/<project id>.oscillatejournal`, and
//! `Session::pending_recovery` looks for the journal belonging to **the project
//! now open**. ▶ So a recovery reaches a producer when the next launch opens the
//! same project, and a save is what makes that possible.
//!
//! ⚠ A session that was **never saved** used to leave its journal orphaned: the
//! next launch minted a new project with a new id and never looked for it — the
//! case a producer is in when they most want recovery. ✅ **Closed 2026-09-15 on
//! the owner's decision (OWNER-C2)**: an unsaved session snapshots its base on
//! the first edit, and a launch with nothing of its own is offered the newest
//! recoverable orphan. The gates for it follow `an_unsaved_session`.

use std::path::{Path, PathBuf};
use std::process::Command;

use wavelyne_project::journal::FlushReason;
use wavelyne_project::template::Template;
use wavelyne_project::{ops, AuthorId};

use wavelyne_app::session::Session;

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

/// The environment variable that turns this binary into the dying child.
const POINT: &str = "WAVELYNE_CRASH_POINT";

/// Where the child puts its journal, so the parent can find it.
const DIR: &str = "WAVELYNE_CRASH_DIR";

/// How many edits the multi-edit points make before their flush.
const EDITS: usize = 12;

/// ⛔ **Every point a session can die at, in the order a session reaches them.**
///
/// ⚠ **Named, not numbered**, so a failure says *which* moment rather than
/// *"point 7"* — and so adding one is a decision somebody writes down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Point {
    /// Before a single edit. ⚠ There is nothing to recover, and that must not be
    /// reported as a crash with no work in it.
    JournalOpenedNothingDone,
    /// One edit made, **nothing flushed**. ▶ The `FLUSH_INTERVAL_MS` asterisk.
    OneEditUnflushed,
    /// One edit made and flushed. ⚠ The simplest thing that must come back.
    OneEditFlushed,
    /// Mid-gesture: several edits committed, none flushed.
    MidGestureUnflushed,
    /// Many edits, flushed, then more that were not.
    FlushedThenMore,
    /// Immediately after a transport-stop flush.
    JustAfterSnapshot,
    /// After that flush **and** further edits on top of it.
    SnapshotThenEdits,
    /// While a room is open, because `set_sharing` rebuilds state the journal
    /// knows nothing about.
    WhileSharing,
    /// After a save. ⚠ The journal restarts from there, so there is nothing to
    /// offer — and offering anyway is the failure this file cares about most.
    JustAfterSaving,
    /// After a save **and** edits made since it.
    SavedThenEdited,
}

impl Point {
    const EVERY: [Self; 10] = [
        Self::JournalOpenedNothingDone,
        Self::OneEditUnflushed,
        Self::OneEditFlushed,
        Self::MidGestureUnflushed,
        Self::FlushedThenMore,
        Self::JustAfterSnapshot,
        Self::SnapshotThenEdits,
        Self::WhileSharing,
        Self::JustAfterSaving,
        Self::SavedThenEdited,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::JournalOpenedNothingDone => "journal-opened-nothing-done",
            Self::OneEditUnflushed => "one-edit-unflushed",
            Self::OneEditFlushed => "one-edit-flushed",
            Self::MidGestureUnflushed => "mid-gesture-unflushed",
            Self::FlushedThenMore => "flushed-then-more",
            Self::JustAfterSnapshot => "just-after-snapshot",
            Self::SnapshotThenEdits => "snapshot-then-edits",
            Self::WhileSharing => "while-sharing",
            Self::JustAfterSaving => "just-after-saving",
            Self::SavedThenEdited => "saved-then-edited",
        }
    }

    fn parse(name: &str) -> Option<Self> {
        Self::EVERY.into_iter().find(|point| point.name() == name)
    }

    /// ⛔ **How many operations must survive, at the very least.**
    ///
    /// ⚠ **A floor, not an equality**, and deliberately: the journal's promise is
    /// *"everything that reached the disk"*, and the flush interval means more
    /// may have reached it than the point strictly required. ▶ A test demanding
    /// an exact count would be asserting about `FLUSH_INTERVAL_MS` rather than
    /// about what a producer gets back.
    fn must_recover_at_least(self) -> usize {
        match self {
            // ⛔ Nothing outstanding, so nothing is owed — and nothing must be
            // invented either. See `nothing_is_offered_when_nothing_was_done`.
            Self::JournalOpenedNothingDone | Self::JustAfterSaving => 0,
            // ⚠ Unflushed work is the one case the journal does NOT promise, and
            // saying so is the honest thing. What it promises is that whatever
            // did reach the disk is intact — which every case here checks.
            Self::OneEditUnflushed | Self::MidGestureUnflushed => 0,
            Self::OneEditFlushed => 1,
            Self::FlushedThenMore
            | Self::JustAfterSnapshot
            | Self::SnapshotThenEdits
            | Self::WhileSharing
            | Self::SavedThenEdited => EDITS,
        }
    }
}

/// Where the child's project is written, so the parent can reopen **the same
/// project** afterwards — see the header on why that is what recovery needs.
fn project_path(dir: &Path) -> PathBuf {
    dir.join("crash.wavelyne")
}

/// A fresh session pointed at `dir`, saved once so it has a file and an id.
// ⚠ **`allow-expect-in-tests` is on** (see `clippy.toml`), and clippy applies it
// to `#[test]` bodies only — it cannot see that these helpers have no other
// caller. The policy is already "expect is fine in a test"; this says so where
// the lint can read it.
#[allow(clippy::expect_used)]
fn a_saved_session(dir: &Path) -> (Session, wavelyne_project::TrackId) {
    let author = AuthorId::new();
    let template = Template::factory();
    let mut session = Session::new(author, &template, 0, Some(dir.to_path_buf()));
    let track = session
        .project()
        .tracks()
        .first()
        .map(|found| found.id)
        .expect("the factory template has a track");
    session
        .save_as(&project_path(dir), 100)
        .expect("a session saves to a temporary directory");
    (session, track)
}

/// One edit that changes something a recovery can be checked against.
fn an_edit(session: &mut Session, track: wavelyne_project::TrackId, step: usize) {
    let at = 1_000 + i64::try_from(step).unwrap_or(0);
    let clip = ops::blank_clip(track, u64::try_from(step).unwrap_or(0) * 3_840, 960, "Take");
    let _ = session.commit(ops::add_clip(clip), at);
}

// ── The children ────────────────────────────────────────────────────────────

#[test]
fn the_child_that_dies() {
    // ⚠ **A no-op in an ordinary run.** This only does anything when the parent
    // re-executes this binary with `WAVELYNE_CRASH_POINT` set, which is how one
    // test binary becomes both halves.
    let Ok(name) = std::env::var(POINT) else {
        return;
    };
    let Some(point) = Point::parse(&name) else {
        return;
    };
    let dir = PathBuf::from(std::env::var(DIR).expect("the parent names a directory"));

    let (mut session, track) = a_saved_session(&dir);

    match point {
        Point::JournalOpenedNothingDone => {}
        Point::OneEditUnflushed => {
            an_edit(&mut session, track, 0);
        }
        Point::OneEditFlushed => {
            an_edit(&mut session, track, 0);
            session.flush(FlushReason::DialogClosed);
        }
        Point::MidGestureUnflushed => {
            for step in 0..EDITS {
                an_edit(&mut session, track, step);
            }
        }
        Point::FlushedThenMore => {
            for step in 0..EDITS {
                an_edit(&mut session, track, step);
            }
            session.flush(FlushReason::DialogClosed);
            for step in EDITS..EDITS * 2 {
                an_edit(&mut session, track, step);
            }
        }
        Point::JustAfterSnapshot => {
            for step in 0..EDITS {
                an_edit(&mut session, track, step);
            }
            session.flush(FlushReason::TransportStopped);
        }
        Point::SnapshotThenEdits => {
            for step in 0..EDITS {
                an_edit(&mut session, track, step);
            }
            session.flush(FlushReason::TransportStopped);
            for step in EDITS..EDITS + 5 {
                an_edit(&mut session, track, step);
            }
            session.flush(FlushReason::DialogClosed);
        }
        Point::WhileSharing => {
            session.set_sharing(true);
            for step in 0..EDITS {
                an_edit(&mut session, track, step);
            }
            session.flush(FlushReason::DialogClosed);
        }
        Point::JustAfterSaving => {
            for step in 0..EDITS {
                an_edit(&mut session, track, step);
            }
            // ⛔ A second save, so the journal is reset and there is genuinely
            // nothing outstanding — the case that must offer NOTHING.
            let _ = session.save(9_000);
        }
        Point::SavedThenEdited => {
            let _ = session.save(9_000);
            for step in 0..EDITS {
                an_edit(&mut session, track, step);
            }
            session.flush(FlushReason::DialogClosed);
        }
    }

    // ⛔⛔ **THE DEATH.** No unwinding, no destructors, no flush — whatever is on
    // the disk at this instant is all the producer has.
    std::process::abort();
}

#[test]
fn the_child_that_never_saved() {
    let Ok(name) = std::env::var(POINT) else {
        return;
    };
    if name != "never-saved" {
        return;
    }
    let dir = PathBuf::from(std::env::var(DIR).expect("the parent names a directory"));
    let author = AuthorId::new();
    let template = Template::factory();
    let mut session = Session::new(author, &template, 0, Some(dir));
    let track = session
        .project()
        .tracks()
        .first()
        .map(|found| found.id)
        .expect("the factory template has a track");
    for step in 0..EDITS {
        an_edit(&mut session, track, step);
    }
    session.flush(FlushReason::DialogClosed);
    std::process::abort();
}

// ── The parent ──────────────────────────────────────────────────────────────

/// Runs this binary as a child that dies, and answers its exit code.
// ⚠ **`allow-expect-in-tests` is on** (see `clippy.toml`), and clippy applies it
// to `#[test]` bodies only — it cannot see that these helpers have no other
// caller. The policy is already "expect is fine in a test"; this says so where
// the lint can read it.
#[allow(clippy::expect_used)]
fn kill_at(child: &str, point: &str, dir: &Path) -> std::process::Output {
    let exe = std::env::current_exe().expect("a test binary knows where it is");
    Command::new(exe)
        .args([child, "--exact", "--nocapture"])
        .env(POINT, point)
        .env(DIR, dir)
        .output()
        .expect("the child runs")
}

/// [`kill_at`], and the child died by `abort` at its point — or its own
/// words, in the failure.
// ⚠ **`allow-expect-in-tests` is on** (see `clippy.toml`); see [`kill_at`].
#[allow(clippy::expect_used)]
fn killed(child: &str, point: &str, dir: &Path) {
    let done = kill_at(child, point, dir);
    assert!(
        died_by_abort(done.status),
        "the child ({point}) did not die by abort ({:?}):
{}",
        done.status,
        String::from_utf8_lossy(&done.stderr)
    );
}

/// ⛔ **Died at the crash point, by `abort` — not by a panic on the way to
/// it.** A child whose setup failed (its first save, say) also exits non-zero,
/// and the case then fails later with only "no such file" to go on — which is
/// all GitHub's macOS runner said (2026-09-30). `abort` is SIGABRT on Unix and
/// `0xC0000409` (a fail-fast) on Windows.
fn died_by_abort(status: std::process::ExitStatus) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        status.signal() == Some(6)
    }
    #[cfg(windows)]
    {
        status.code() == Some(0xC000_0409_u32 as i32)
    }
    #[cfg(not(any(unix, windows)))]
    {
        !status.success()
    }
}

/// A directory of this case's own, removed first so a rerun starts clean —
/// **under its test's own folder**.
///
/// ⛔⛔ **The test's name is part of the path, and the race it closes was real.**
/// `killing_the_process_at_ten_points_recovers_every_time` and
/// `nothing_is_offered_when_nothing_was_done` both walk `journal-opened-nothing-done`
/// and `just-after-saving`, and the test harness runs them at the same time: one's
/// `remove_dir_all` took the other's directory away while its child was saving into it
/// (GitHub's macOS runner, rc/1.0.0, 2026-10-01: *"a session saves to a temporary
/// directory: … No such file or directory"*). A case's directory is now its test's
/// alone, so no two tests can share one however they are scheduled.
// ⚠ **`allow-expect-in-tests` is on** (see `clippy.toml`), and clippy applies it
// to `#[test]` bodies only — it cannot see that these helpers have no other
// caller. The policy is already "expect is fine in a test"; this says so where
// the lint can read it.
#[allow(clippy::expect_used)]
fn a_directory(test: &str, name: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join("wavelyne-crash-points")
        .join(test)
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a temporary directory");
    dir
}

/// ⛔ **The next launch**: a fresh session that opens the file the child saved,
/// which is what gives it the same project id and therefore the same journal.
// ⚠ **`allow-expect-in-tests` is on** (see `clippy.toml`), and clippy applies it
// to `#[test]` bodies only — it cannot see that these helpers have no other
// caller. The policy is already "expect is fine in a test"; this says so where
// the lint can read it.
#[allow(clippy::expect_used)]
fn the_next_launch(dir: &Path) -> Session {
    let author = AuthorId::new();
    let template = Template::factory();
    let mut session = Session::new(author, &template, 0, Some(dir.to_path_buf()));
    session
        .open(&project_path(dir), 20_000)
        .expect("the project the child saved reopens");
    session
}

#[test]
fn killing_the_process_at_ten_points_recovers_every_time() {
    let mut report: Vec<String> = Vec::new();

    for point in Point::EVERY {
        let dir = a_directory("ten-points", point.name());
        let child = kill_at("the_child_that_dies", point.name(), &dir);

        // ⛔⛔ **THE CHILD REALLY DIED.** ⚠ Without this every case below passes
        // on a child that returned cleanly — trap 15, and the likeliest way this
        // whole file becomes decorative. And it died *at the point*, by `abort`:
        // a child that panicked first proves nothing either, and says why here.
        assert!(
            died_by_abort(child.status),
            "the child for {} did not die by abort at its point ({:?}), so this point \
             proved nothing:\n{}",
            point.name(),
            child.status,
            String::from_utf8_lossy(&child.stderr)
        );

        // ⛔ **Asked the way the product asks.** `Session::recovery_offer` is what
        // the launch path calls; going to `journal::recover` directly would test
        // a function the application does not reach in the state it reaches it.
        let session = the_next_launch(&dir);
        let offer = session.recovery_offer();

        let replayed = offer.as_ref().map_or(0, |found| found.replayed) as usize;
        let skipped = offer.as_ref().map_or(0, |found| found.skipped);
        let torn = offer.as_ref().is_some_and(|found| found.ended_mid_record);

        report.push(format!(
            "{:<30} replayed {replayed:>3}, skipped {skipped}, torn {torn}",
            point.name()
        ));

        assert!(
            replayed >= point.must_recover_at_least(),
            "{} recovered {replayed} operations and owed at least {}",
            point.name(),
            point.must_recover_at_least()
        );

        // ⛔ **Nothing is ever invented.** ▶ A recovery that replayed operations
        // the producer never made would be worse than one that lost some, and a
        // count is the only thing standing between the two.
        assert_eq!(
            skipped,
            0,
            "{} skipped {skipped} damaged records — a clean abort leaves whole \
             records behind, so this is the writer tearing one",
            point.name()
        );
    }

    println!("\n  killed at ten points:");
    for line in &report {
        println!("    {line}");
    }
    println!();
}

#[test]
fn nothing_is_offered_when_nothing_was_done() {
    // ⛔⛔ **THE FAILURE THAT IS WORSE THAN LOSING WORK.** A launch that offers to
    // recover a session in which nothing happened teaches a producer to dismiss
    // the dialog — and the one time it matters, they dismiss that too.
    for point in [Point::JournalOpenedNothingDone, Point::JustAfterSaving] {
        let dir = a_directory("nothing-offered", point.name());
        killed("the_child_that_dies", point.name(), &dir);
        let offer = the_next_launch(&dir).recovery_offer();
        assert!(
            offer.is_none(),
            "{} offered a recovery of {:?} operations, and there was nothing outstanding",
            point.name(),
            offer.map(|found| found.replayed)
        );
    }
}

#[test]
fn a_dead_process_leaves_a_journal_that_reads_the_same_way_twice() {
    // ⛔ **The rule, restated at the process level.** `journal.rs` proves every
    // *deliberate* truncation reads safely; this proves it of the file a real
    // death leaves, which is the one that will be on a producer's disk.
    //
    // ⚠ And it reads it TWICE: recovery is offered on launch, and a producer who
    // closes the dialog without answering and launches again must get the same
    // offer rather than a different one.
    let point = Point::FlushedThenMore;
    let dir = a_directory("read-twice", "read-twice");
    killed("the_child_that_dies", point.name(), &dir);

    let first = the_next_launch(&dir).recovery_offer();
    let second = the_next_launch(&dir).recovery_offer();
    assert_eq!(
        first.as_ref().map(|found| found.replayed),
        second.as_ref().map(|found| found.replayed),
        "two launches after one crash offered different recoveries"
    );
    assert!(first.is_some(), "a crash with flushed work offered nothing");

    // ⛔ **And accepting it puts the work back.** ▶ An offer nobody can take is
    // the mechanism-with-no-caller this codebase keeps finding, and the count
    // above would look identical either way.
    let mut session = the_next_launch(&dir);
    let before = session.project().log().operations().len();
    assert!(session.accept_recovery(), "the offer could not be accepted");
    let after = session.project().log().operations().len();
    assert!(
        after > before,
        "accepting the recovery left the log at {after} operations, from {before}"
    );
}

#[test]
fn an_unsaved_session_that_crashes_is_orphaned_and_that_is_worth_knowing() {
    // ⛔⛔ **THE HALF OF RECOVERY THAT DOES NOT REACH A PRODUCER, STATED OUT
    // LOUD.** ▶ A journal is named `<project id>.oscillatejournal` and
    // `pending_recovery` looks for the one belonging to the project now open. A
    // session that was **never saved** has no file to reopen, so the next launch
    // mints a brand-new project with a brand-new id — and the journal holding an
    // afternoon of work is never looked for.
    //
    // ⚠ **This is the case a producer is in when they most want recovery**: they
    // have been working since lunch and have not saved once.
    //
    // ⛔ **Gated rather than fixed**, because the fix is a decision: scanning the
    // journal directory for orphans and offering the newest means offering a
    // recovery for a project the producer has not opened, which changes what the
    // dialog means. That is the owner's call — OWNER-C2.
    let dir = a_directory("never-saved", "never-saved");

    killed("the_child_that_never_saved", "never-saved", &dir);

    // ⛔ The work IS on the disk — this is not a test about a lost file.
    let journals: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("the directory is there")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext == "oscillatejournal")
        })
        .filter(|path| std::fs::metadata(path).is_ok_and(|meta| meta.len() > 0))
        .collect();
    assert_eq!(
        journals.len(),
        1,
        "the crashed session left {} non-empty journals behind",
        journals.len()
    );

    // ⛔⛔ **AND A FRESH LAUNCH IS NOW OFFERED IT.** ▶ This assertion is the
    // inverse of the one that stood here until 2026-09-15, and the old one asked
    // in writing to be replaced by "one that checks the offer is the RIGHT one"
    // if the behaviour ever changed. The owner changed it — OWNER-C2.
    let author = AuthorId::new();
    let template = Template::factory();
    let session = Session::new(author, &template, 0, Some(dir.clone()));
    let offer = session
        .recovery_offer()
        .expect("the work of a never-saved session was on the disk and not offered");

    // ⛔ **And it is the right offer**, which is the whole of what the old gate
    // asked for: it says where it came from, so the dialog can say so too.
    assert!(
        offer.from_unsaved_session,
        "an orphan was offered as though it were this project's own recovery"
    );
    assert!(
        offer.replayed > 0 || offer.ended_mid_record,
        "an offer that replays nothing is not a rescue"
    );
}

/// ⛔⛔ **THE OFFER IS TAKEN, AND THE WORK COMES BACK.**
///
/// ▶ An offer nobody can accept is the shape this project produces more than any
/// other. ⚠ So this drives the whole gesture: crash unsaved, launch, accept, and
/// look for the clips the dead child made.
#[test]
fn an_orphan_can_be_accepted_and_the_work_comes_back() {
    let dir = a_directory("orphan-accepted", "orphan-accepted");
    killed("the_child_that_never_saved", "never-saved", &dir);

    let author = AuthorId::new();
    let template = Template::factory();
    let mut session = Session::new(author, &template, 0, Some(dir.clone()));
    let before = clip_count(&session);
    assert!(session.recovery_offer().is_some(), "nothing was offered");
    assert!(session.accept_recovery(), "the offer could not be accepted");

    let after = clip_count(&session);
    assert!(
        after > before,
        "accepting brought back no work: {before} clips before, {after} after"
    );

    // ⚠ **And it is not offered a second time.** Accepting consumes the journal;
    // leaving it would offer the same work on every launch for ever.
    assert!(
        session.recovery_offer().is_none(),
        "the orphan was still on offer after it had been accepted"
    );
}

/// ⛔⛔ **DISCARD MUST DELETE THE JOURNAL THAT WAS OFFERED.**
///
/// ⛔ `discard_recovery` recomputed the path from the CURRENT project, which for
/// an orphan names a different file — so it deleted this launch's own empty
/// journal and left the orphan exactly where it was. ▶ The producer would be
/// offered the same work again on the next launch, and on every launch after
/// that, with the one gesture meant to stop it doing nothing.
#[test]
fn discarding_an_orphan_actually_gets_rid_of_it() {
    let dir = a_directory("orphan-discarded", "orphan-discarded");
    killed("the_child_that_never_saved", "never-saved", &dir);

    let author = AuthorId::new();
    let template = Template::factory();
    let mut session = Session::new(author, &template, 0, Some(dir.clone()));
    assert!(session.recovery_offer().is_some(), "nothing was offered");
    assert!(
        session.discard_recovery(),
        "the offer could not be discarded"
    );
    assert!(
        session.recovery_offer().is_none(),
        "the orphan came back after being discarded — the wrong file was deleted"
    );

    // ⛔ **And it is gone from the DISK**, not merely out of sight: a session
    // that still has the file would offer it again on the next launch.
    let left: Vec<PathBuf> = recoverable_journals(&dir);
    assert!(
        left.is_empty(),
        "discard left {} recoverable journal(s) behind: {left:?}",
        left.len()
    );
}

/// ⛔ **A SESSION THAT HAS STARTED WORK IS NOT INTERRUPTED.**
///
/// ▶ The offer means *there is work here that is not yours*. ⚠ In front of
/// somebody halfway through a take that is an interruption, not a rescue — and
/// accepting it would replace what they are doing.
#[test]
fn an_orphan_is_never_offered_to_a_session_already_working() {
    let dir = a_directory("orphan-not-interrupting", "orphan-not-interrupting");
    killed("the_child_that_never_saved", "never-saved", &dir);

    let author = AuthorId::new();
    let template = Template::factory();
    let mut session = Session::new(author, &template, 0, Some(dir.clone()));
    let track = session
        .project()
        .tracks()
        .first()
        .map(|found| found.id)
        .expect("the factory template has a track");

    // ⚠ One edit is enough: the producer has started.
    an_edit(&mut session, track, 0);
    assert!(
        session.recovery_offer().is_none(),
        "a producer who had started work was offered somebody else's session"
    );
}

/// ⛔⛔ **A JOURNAL WITHOUT A SNAPSHOT IS NEVER OFFERED, AND THAT IS THE SAFETY
/// PROPERTY OF THE WHOLE FEATURE.**
///
/// ▶ `journal::recover` replays onto the project it is given unless the journal
/// carries a snapshot. An orphan has no saved file to replay onto, so offering
/// one without a snapshot would replay somebody's operations onto whatever base
/// happened to be open and produce **a project that never existed**.
#[test]
fn a_journal_with_no_snapshot_of_its_own_is_not_an_orphan_offer() {
    use wavelyne_project::journal::{self, Journal};
    use wavelyne_project::Project;

    let dir = a_directory("orphan-no-snapshot", "orphan-no-snapshot");
    let author = AuthorId::new();

    // ⚠ Built by hand rather than by crashing a child, because what is being
    // gated is precisely the case the product no longer produces.
    let mut stranger = Project::new(author, "Someone else", 0);
    let path = journal::journal_path_in(&dir, &stranger);
    {
        let mut journal = Journal::open(&path).expect("a journal opens");
        let track = wavelyne_project::Track::new(wavelyne_project::TrackKind::Audio, "Drums");
        let operation = stranger
            .commit_as(author, ops::add_track(track), 0)
            .expect("the commit is legal")
            .expect("the commit produced an operation");
        journal.append(&operation).expect("the append lands");
        journal
            .flush(FlushReason::DialogClosed)
            .expect("it flushes");
    }

    assert!(
        journal::read(&path).is_ok_and(|replay| replay.snapshot.is_none()),
        "the fixture was supposed to have NO snapshot — this gate proves nothing now"
    );

    let template = Template::factory();
    let session = Session::new(AuthorId::new(), &template, 0, Some(dir.clone()));
    assert!(
        session.recovery_offer().is_none(),
        "a journal with no snapshot was offered — it would be replayed onto the \
         wrong base and produce a project that never existed"
    );
}

/// ⛔⛔ **ACCEPTING A RECOVERY MUST NOT LEAVE THE WORK PROTECTED BY NOTHING.**
///
/// ▶ `accept_recovery` adopts the recovered project, marks it dirty — it is in
/// no file — and **deletes the journal that was holding it**. The journal
/// `attach_journal` then opens is empty, and before this gate nothing wrote to
/// it until the producer's next edit.
///
/// ⛔ **So there was a window in which the work existed only in memory**, and
/// for an orphan that means it existed nowhere else at all: a crash there loses
/// the session a second time, immediately after the producer has been told it
/// was saved. ⚠ That is the moment they are least likely to hit Save.
///
/// ▶ This asserts the durable thing rather than the in-memory one: after
/// accepting, the journal on disk must **on its own** reconstruct what was
/// recovered — which is the same standard `newest_orphan` holds an orphan to.
#[test]
fn accepting_a_recovery_is_immediately_durable() {
    let dir = a_directory("accept-is-durable", "accept-is-durable");
    killed("the_child_that_never_saved", "never-saved", &dir);

    let author = AuthorId::new();
    let template = Template::factory();
    let mut session = Session::new(author, &template, 0, Some(dir.clone()));
    assert!(session.recovery_offer().is_some(), "nothing was offered");
    assert!(session.accept_recovery(), "the offer could not be accepted");

    let recovered_clips = clip_count(&session);
    assert!(
        recovered_clips > 0,
        "accepting brought back no work to protect"
    );

    // ⛔ **No edit, no save — exactly the window.** Whatever is on the disk right
    // now is everything the producer has.
    let on_disk = recoverable_journals(&dir);
    assert_eq!(
        on_disk.len(),
        1,
        "expected exactly one journal holding the accepted work, found {}",
        on_disk.len()
    );

    // ⚠ **Replayed from the FILE**, not read out of the live session — the
    // session still holding it in memory is what the defect looked like.
    let path = on_disk.first().expect("one journal");
    let blank = wavelyne_project::Project::new(AuthorId::new(), "Nothing", 0);
    let recovered = wavelyne_project::journal::recover(blank, path)
        .expect("the journal reads")
        .expect("the journal holds a recovery");

    let clips: usize = recovered
        .recovered
        .tracks()
        .iter()
        .map(|track| recovered.recovered.clips_on(track.id).len())
        .sum();
    assert_eq!(
        clips, recovered_clips,
        "the journal on disk rebuilt {clips} clips but the accepted session has \
         {recovered_clips} — a crash here would lose the difference"
    );
}

/// How many clips a session holds, across every track.
fn clip_count(session: &Session) -> usize {
    let project = session.project();
    project
        .tracks()
        .iter()
        .map(|track| project.clips_on(track.id).len())
        .sum()
}

/// Every journal in `dir` that `newest_orphan` would consider recoverable.
fn recoverable_journals(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext == "oscillatejournal")
        })
        .filter(|path| {
            wavelyne_project::journal::read(path)
                .is_ok_and(|replay| replay.snapshot.is_some() || !replay.operations.is_empty())
        })
        .collect()
}
