//! ⛔ **Crash recovery to the moment of the crash — a write-ahead journal.**
//!
//! **Owner's decision, 2026-08-25:** *"Let's do the autosave at crash, as long
//! as you can recover the entire workflow from the moment the crash happened."*
//! The outcome is the requirement. ⛔ **The mechanism is not a save-on-crash
//! handler, and that is not a compromise — it is the only thing that actually
//! delivers it.**
//!
//! # ⛔ You cannot reliably save during a crash
//!
//! A `SIGSEGV`, an OOM kill or a power cut gives no opportunity to run anything,
//! and code that tries — allocating, locking, touching the project model from a
//! signal handler — is undefined behaviour that turns a recoverable crash into a
//! corrupt file. The answer is to have **already saved**, continuously, so there
//! is nothing to do at crash time.
//!
//! Every [`Operation`] is appended here as it happens. Recovery replays the
//! journal onto the last saved `.wavelyne` and lands on the last operation that
//! reached disk — which is the moment of the crash. ⚠ This is only affordable
//! because the log already exists and because appending is not rewriting.
//!
//! # ⛔ `fsync` is batched, not per-operation
//!
//! **Re-read this before changing it.** A marquee drag emits hundreds of
//! operations a second; an `fsync` on each one stalls the UI thread on disk
//! during exactly the gesture it is meant to protect. So: flush on idle, on a
//! bounded interval ([`FLUSH_INTERVAL_MS`]), and **immediately** at the
//! boundaries that matter — see [`FlushReason`].
//!
//! ⚠ [`FLUSH_INTERVAL_MS`] is stated in the UI rather than implied, because
//! *"your work is always saved"* is a promise and this is the size of the
//! asterisk on it.
//!
//! # What each failure costs, honestly
//!
//! | Failure | What is lost |
//! |---|---|
//! | A plugin crashes | ⚠ Nothing — it is sandboxed out of process (TASK-067) |
//! | Wavelyne panics | Nothing. The panic unwinds, so the hook flushes before the crash report |
//! | Hard kill (`SIGKILL`, Task Manager) | At most the operations still in the OS page cache — and the OS writes those anyway |
//! | Power loss | At most one flush interval, because only `fsync` survives it |
//!
//! # ⛔ The `.wavelyne` file itself is never overwritten automatically
//!
//! Recovery presents *"this is a recovered version"* and the user accepts or
//! discards. Replaying a journal over somebody's saved file without asking is
//! the version of this feature that **destroys** work instead of saving it.

use std::fs;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use thiserror::Error;

use crate::op::Operation;
use crate::project::Project;

/// What a journal file starts with.
pub const MAGIC: &[u8; 8] = b"OSCILJ\x1a\x0a";

/// ⛔⛔ **WHAT A JOURNAL WRITTEN BEFORE THE RENAME STARTS WITH.**
///
/// ▶ The product was **Freally Ronin** until 2026-09-10. ⚠ A journal is the
/// crash-recovery record — refusing to read the old one would throw away exactly
/// the work a producer lost power in the middle of, which is the one moment this
/// file exists for.
///
/// ⚠ **Read-only.** A recovered journal is rewritten with the new magic.
///
/// ⛔ Six characters, because [`MAGIC`] is eight bytes and two of them are the
/// newline trap — `OSCILJ`, not `OSCILLATEJ`.
pub const MAGIC_BEFORE_THE_RENAME: &[u8; 8] = b"RONINJ\x1a\x0a";

/// The journal layout this build reads and writes.
pub const JOURNAL_VERSION: u32 = 1;

/// ⛔ **A journal's file extension** (step 6, 2026-12-06: the product's old name out of what it
/// writes).
pub const EXTENSION: &str = "wavelynejournal";

/// ⛔ The extension journals had before: one left by an older build is still found, recovered
/// and swept, never lost.
pub const EXTENSION_BEFORE: &str = "oscillatejournal";

/// Whether `path` is a journal, of either name.
#[must_use]
pub fn is_journal(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext == EXTENSION || ext == EXTENSION_BEFORE)
}

/// ⛔ **The size of the asterisk on "your work is always saved".**
///
/// At most this much wall-clock work is at risk from a power cut. ⚠ Stated in
/// the UI rather than implied — the seam reads this constant so the number
/// cannot drift from what the code does.
pub const FLUSH_INTERVAL_MS: u64 = 3_000;

/// How many operations pass between snapshots.
///
/// ⚠ **Snapshots exist to bound replay, not to be the recovery.** Replaying
/// forty thousand operations from an empty project is slow; a snapshot every N
/// means recovery starts from the nearest one. Session Rewind needs exactly the
/// same snapshots, so they are built once.
pub const SNAPSHOT_EVERY: usize = 500;

/// The most bytes one journal record may claim.
///
/// ⛔ **A journal is untrusted input like anything else on disk.** A corrupt
/// length is 4 bytes and, without this, an allocation the process aborts on. ⚠ A
/// snapshot record holds a whole project, so this is generous — but it is a
/// number, and `u32::MAX` is not.
pub const MAX_RECORD_BYTES: u32 = 256 * 1024 * 1024;

// ⚠ Every sync this journal makes, counted — only in this crate's tests, which cannot see a
// platter. (A plain comment: a doc comment on a macro call documents nothing.)
#[cfg(test)]
thread_local! {
    static SYNCS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// What kind of record follows.
const RECORD_OPERATION: u8 = 1;
const RECORD_SNAPSHOT: u8 = 2;

/// Why a flush is happening now.
///
/// ⛔ **The named boundaries are the ones where losing three seconds of work is
/// not acceptable**, and each is a moment the producer would describe as
/// "finished doing something" rather than as "in the middle of a gesture".
///
/// ⛔ **It crosses the seam as a typed binding, like every other enum in this
/// crate.** It used to be a bare `String` mapped by hand in `main.rs` with
/// `_ => Interval` as the fallback — so a typo or a renamed variant turned
/// *"the producer just closed a dialog, sync now"* into *"do not sync"*,
/// silently, in the mechanism whose whole promise is bounded loss. Nothing
/// checked the string literals against the variants; now `check-bindings` does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum FlushReason {
    /// The interval elapsed. ⚠ The ordinary case.
    Interval,
    /// Nothing has happened for a moment, so the disk is free.
    Idle,
    /// ⛔ The transport stopped.
    TransportStopped,
    /// ⛔ A take finished. ⚠ The audio is not in the journal, but the operations
    /// that placed it are.
    TakeFinished,
    /// ⛔ A dialog closed, so the producer just committed to something.
    DialogClosed,
    /// ⛔ The project was saved, so the journal can start again from there.
    ProjectSaved,
    /// ⛔ Wavelyne is panicking and the hook is flushing before the report.
    Panicking,
    /// The session is ending normally.
    Closing,
}

impl FlushReason {
    /// Whether this reason means "sync to the platter now, do not wait".
    #[must_use]
    pub const fn is_immediate(self) -> bool {
        !matches!(self, Self::Interval | Self::Idle)
    }
}

/// Why a journal could not be written or read.
#[derive(Debug, Error)]
pub enum JournalError {
    /// The disk said no.
    #[error("{path}: {source}")]
    Disk {
        /// Which file.
        path: PathBuf,
        /// What the operating system said.
        source: std::io::Error,
    },
    /// It does not start with [`MAGIC`].
    #[error("this is not a Wavelyne journal")]
    NotAJournal,
    /// ⛔ A record too big for the reader to ever accept.
    ///
    /// ⛔ **Refused at the WRITE, because the reader stops at the first record
    /// it cannot believe.** See `Journal::write_record`.
    #[error("a journal record of {bytes} bytes is over the {limit}-byte limit")]
    TooBig {
        /// How big the payload was.
        bytes: usize,
        /// The most a record may claim.
        limit: u32,
    },
    /// It is from a newer Wavelyne.
    #[error("this journal is version {found}, and this Wavelyne reads {ours}")]
    TooNew {
        /// What the file says.
        found: u32,
        /// What this build understands.
        ours: u32,
    },
}

/// The length header for a payload, or why it cannot have one.
///
/// ⚠ Separate from `write_record` so the bound can be tested without
/// allocating a quarter of a gigabyte to prove a comparison.
fn record_length(bytes: usize) -> Result<u32, JournalError> {
    let too_big = || JournalError::TooBig {
        bytes,
        limit: MAX_RECORD_BYTES,
    };
    let length = u32::try_from(bytes).map_err(|_| too_big())?;
    if length > MAX_RECORD_BYTES {
        return Err(too_big());
    }
    Ok(length)
}

fn disk(path: &Path) -> impl FnOnce(std::io::Error) -> JournalError + '_ {
    move |source| JournalError::Disk {
        path: path.to_path_buf(),
        source,
    }
}

/// The sidecar file every operation is appended to as it happens.
#[derive(Debug)]
pub struct Journal {
    path: PathBuf,
    writer: BufWriter<fs::File>,
    /// How many operations have gone in since the last snapshot.
    since_snapshot: usize,
    /// How many operations have gone in since the last `fsync`.
    unsynced: usize,
    /// Whether this file holds any record at all yet — see [`Self::is_fresh`].
    holds_records: bool,
}

impl Journal {
    /// Opens a journal, creating it if it is not there.
    ///
    /// ⚠ Appends rather than truncates. A journal that already exists belongs to
    /// a session that did not close cleanly, and throwing it away here would
    /// discard the very thing this module is for.
    pub fn open(path: &Path) -> Result<Self, JournalError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(disk(parent))?;
            }
        }

        let fresh = !path.exists() || fs::metadata(path).map(|m| m.len() == 0).unwrap_or(true);
        let file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(disk(path))?;

        let mut journal = Self {
            path: path.to_path_buf(),
            writer: BufWriter::new(file),
            since_snapshot: 0,
            unsynced: 0,
            // ⚠ A journal that already had bytes belongs to a session that did
            // not close cleanly, and it already holds what recovery needs.
            holds_records: !fresh,
        };

        if fresh {
            journal.writer.write_all(MAGIC).map_err(disk(path))?;
            journal
                .writer
                .write_all(&JOURNAL_VERSION.to_le_bytes())
                .map_err(disk(path))?;
        }
        Ok(journal)
    }

    /// ⛔⛔ **A JOURNAL THAT STARTS AGAIN, FOR A PROJECT ADOPTED WHOLE** — CRPA18,
    /// RC review of 2026-09-24.
    ///
    /// ▶ A journal is named for the project's id, and a room guest who leaves
    /// and rejoins adopts the host's snapshot of the SAME id — so
    /// [`Self::open`], which appends by design, handed them last session's
    /// journal: its snapshot and its operations, with this session's work
    /// written on top. ⚠ Not fresh, so the application's *snapshot before the
    /// first edit of an unsaved project* never ran, and a recovery replayed the
    /// old session and then the new one's operations onto it — a project that
    /// never existed.
    ///
    /// ⛔ **Only for a project adopted whole** — a peer's snapshot. Whatever the
    /// old file held described a different project state, and nothing in it can
    /// be replayed onto this one. ⚠ A FILE opened from disk must still use
    /// [`Self::open`], which keeps a crashed session's journal for the recovery
    /// offer.
    ///
    /// # Errors
    /// [`JournalError::Disk`] when the old file cannot be removed or the new one
    /// cannot be created.
    pub fn begin(path: &Path) -> Result<Self, JournalError> {
        discard(path)?;
        Self::open(path)
    }

    /// Where this journal lives.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Whether nothing has been written to this journal yet.
    ///
    /// ⚠ True only for a journal opened over an empty file and not yet appended
    /// to. ▶ `Session` uses it to put a snapshot in FIRST for a project that has
    /// never been saved — see [`newest_orphan`] for why that matters.
    #[must_use]
    pub fn is_fresh(&self) -> bool {
        !self.holds_records
    }

    /// Appends one operation.
    ///
    /// ⛔ **Buffered, not synced.** See the module note on why an `fsync` here
    /// would stall the UI thread during the exact gesture the journal protects.
    /// Returns `true` when a snapshot is now due.
    pub fn append(&mut self, operation: &Operation) -> Result<bool, JournalError> {
        let payload = serde_json::to_vec(operation).unwrap_or_default();
        self.write_record(RECORD_OPERATION, &payload)?;
        self.since_snapshot += 1;
        self.unsynced += 1;
        Ok(self.since_snapshot >= SNAPSHOT_EVERY)
    }

    /// Writes a whole project, so recovery replays from here rather than from
    /// the beginning.
    pub fn snapshot(&mut self, project: &Project) -> Result<(), JournalError> {
        let payload = serde_json::to_vec(project).unwrap_or_default();
        self.write_record(RECORD_SNAPSHOT, &payload)?;
        self.since_snapshot = 0;
        self.unsynced += 1;
        Ok(())
    }

    /// Pushes everything to the operating system, and to the platter when the
    /// reason says so.
    ///
    /// ⚠ `flush` moves the bytes out of Wavelyne; only `sync_all` survives a power
    /// cut. The two are separate on purpose and the reason decides.
    pub fn flush(&mut self, reason: FlushReason) -> Result<(), JournalError> {
        self.writer.flush().map_err(disk(&self.path))?;
        // ⛔ Gemini's review, B-13: an interval or idle flush syncs too whenever anything is not on
        // the platter yet: `unsynced` counts exactly that, and it is zeroed only after the sync
        // (a failed one returns above). Writing to the system's cache alone left the count at zero
        // with a power cut still able to take the work. A flush with nothing new touches nothing.
        if reason.is_immediate() || self.unsynced > 0 {
            self.writer.get_ref().sync_all().map_err(disk(&self.path))?;
            #[cfg(test)]
            SYNCS.with(|syncs| syncs.set(syncs.get() + 1));
        }
        self.unsynced = 0;
        Ok(())
    }

    /// How many operations are not yet on the platter.
    ///
    /// ⚠ What the UI shows when it states the size of the asterisk.
    #[must_use]
    pub const fn unsynced(&self) -> usize {
        self.unsynced
    }

    /// ⛔ **Refuses a record the reader would refuse.**
    ///
    /// ⛔ **The two bounds have to be the same bound.** `read` stops at the
    /// first length over [`MAX_RECORD_BYTES`] and reports the rest of the file
    /// as `ended_mid_record` — the ordinary crash case, which the recovery offer
    /// presents as normal. So a writer that let an oversized record through
    /// would throw away **every operation after it** and tell the producer
    /// nothing: the journal would look healthy and be truncated at the point the
    /// session got interesting. ⚠ And a payload past `u32::MAX` wrote a
    /// *wrong* length, which desynchronises the stream and loses the file from
    /// that byte on.
    ///
    /// ⚠ Nothing is written when this refuses, so the journal stays readable
    /// up to the last record that fit, and `append` reports the failure to the
    /// caller that asked for it.
    fn write_record(&mut self, kind: u8, payload: &[u8]) -> Result<(), JournalError> {
        let length = record_length(payload.len())?;
        self.holds_records = true;
        self.writer.write_all(&[kind]).map_err(disk(&self.path))?;
        self.writer
            .write_all(&length.to_le_bytes())
            .map_err(disk(&self.path))?;
        self.writer.write_all(payload).map_err(disk(&self.path))?;
        Ok(())
    }
}

/// What was found in a journal.
#[derive(Debug, Clone, Default)]
pub struct Replay {
    /// The most recent whole-project snapshot, if there is one.
    pub snapshot: Option<Project>,
    /// Every operation after that snapshot, in order.
    pub operations: Vec<Operation>,
    /// ⛔ Whether the journal ended in the middle of a record.
    ///
    /// ⚠ **Expected, not an error.** A journal that was being written when the
    /// process died ends mid-record almost by definition. The partial record is
    /// dropped and everything before it is kept, which is the whole point.
    pub ended_mid_record: bool,
    /// How many records could not be understood and were skipped.
    pub skipped: usize,
}

impl Replay {
    /// Whether there is anything to recover.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.snapshot.is_none() && self.operations.is_empty()
    }
}

/// Reads a journal.
///
/// ⛔ **A truncated tail is expected and is not an error.** Everything before
/// the partial record is returned; [`Replay::ended_mid_record`] says it
/// happened.
///
/// ⛔ **Every length is bounds-checked before it reaches an allocator**, exactly
/// as in [`crate::file::chunk`], and for the same reason.
pub fn read(path: &Path) -> Result<Replay, JournalError> {
    let bytes = fs::read(path).map_err(disk(path))?;

    if bytes.len() < 12 {
        return Err(JournalError::NotAJournal);
    }
    // ⚠ **Either magic opens a journal.** See `MAGIC_BEFORE_THE_RENAME`: a
    // producer who lost power the day before the rename still gets their work.
    if &bytes[..8] != MAGIC && &bytes[..8] != MAGIC_BEFORE_THE_RENAME {
        return Err(JournalError::NotAJournal);
    }
    let version = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    if version > JOURNAL_VERSION {
        return Err(JournalError::TooNew {
            found: version,
            ours: JOURNAL_VERSION,
        });
    }

    let mut replay = Replay::default();
    let mut at = 12_usize;

    while at < bytes.len() {
        let kind = bytes[at];
        // ⚠ A record needs its kind byte and its four length bytes before
        // anything else can be believed.
        let Some(length_bytes) = bytes.get(at + 1..at + 5) else {
            replay.ended_mid_record = true;
            break;
        };
        let Ok(length_array) = <[u8; 4]>::try_from(length_bytes) else {
            replay.ended_mid_record = true;
            break;
        };
        let length = u32::from_le_bytes(length_array);

        // ⛔ THE bounds check, before anything is sized from this number.
        if length > MAX_RECORD_BYTES {
            replay.ended_mid_record = true;
            break;
        }

        let start = at + 5;
        let Some(end) = start.checked_add(length as usize) else {
            replay.ended_mid_record = true;
            break;
        };
        let Some(payload) = bytes.get(start..end) else {
            // ⛔ The ordinary crash case: the length was written and the payload
            // was not. Keep everything before it.
            replay.ended_mid_record = true;
            break;
        };

        match kind {
            RECORD_OPERATION => match serde_json::from_slice::<Operation>(payload) {
                Ok(operation) => replay.operations.push(operation),
                // ⚠ A record that parses as neither is skipped rather than
                // fatal: one damaged operation must not cost the producer the
                // hundred good ones after it.
                Err(_) => replay.skipped += 1,
            },
            RECORD_SNAPSHOT => match serde_json::from_slice::<Project>(payload) {
                Ok(mut project) => {
                    // ⛔ **The second of the two doors a `Project` arrives
                    // through from disk.** The per-track clip index is derived
                    // and is not in the record; it is rebuilt from the clips
                    // that are. See `Project::reindex`.
                    project.reindex();
                    // ⛔ **And checked, as a file is** — CRPA14. A journal is a
                    // file on disk like any other; its snapshot is a whole
                    // project arriving in one piece, and `Project::repaired` is
                    // the door every such project now passes.
                    match project.repaired() {
                        Ok((project, _)) => {
                            // ⚠ A snapshot supersedes everything before it,
                            // which is what makes replay bounded rather than
                            // proportional to the session.
                            replay.snapshot = Some(project);
                            replay.operations.clear();
                        }
                        Err(_) => replay.skipped += 1,
                    }
                }
                Err(_) => replay.skipped += 1,
            },
            _ => replay.skipped += 1,
        }

        at = end;
    }

    Ok(replay)
}

/// A recovered session, **offered rather than applied**.
///
/// ⛔ The user accepts or discards. Replaying a journal over somebody's saved
/// file without asking is the version of this feature that destroys work.
#[derive(Debug, Clone)]
pub struct Recovery {
    /// The project as it was at the moment of the crash.
    pub recovered: Project,
    /// ⛔ **How many operations the recovered project holds beyond the saved
    /// file** — CRPA5, RC review of 2026-09-24.
    ///
    /// ▶ This counted only the operations replayed AFTER the journal's last
    /// snapshot, so a crash just after a snapshot — every [`SNAPSHOT_EVERY`]
    /// operations, the snapshot holding all of them — answered `0`, and the
    /// application (which offers only when this is above zero) never offered
    /// five hundred operations of unsaved work; the next save threw the journal
    /// away. ⚠ Now measured against the saved file's own log: the snapshot's
    /// operations count too, and a snapshot of exactly what was saved counts
    /// nothing, so the session never offers to recover itself.
    pub replayed: usize,
    /// ⚠ Whether the recovery started from a snapshot in the journal rather
    /// than from the saved file — CRPA5.
    pub had_snapshot: bool,
    /// Whether the journal ended mid-record — i.e. whether it really was a crash.
    pub ended_mid_record: bool,
    /// How many damaged records were skipped.
    pub skipped: usize,
    /// Where the journal is, so accepting or discarding can clean it up.
    pub journal_path: PathBuf,
}

/// Builds the recovery offer by replaying a journal onto the last saved project.
///
/// ⚠ `saved` is what is on disk — the project the producer last chose to write.
/// Operations that will not apply are counted and skipped rather than aborting
/// the recovery: a partially recoverable session is worth far more than none.
pub fn recover(saved: Project, journal_path: &Path) -> Result<Option<Recovery>, JournalError> {
    if !journal_path.is_file() {
        return Ok(None);
    }
    let replay = read(journal_path)?;
    if replay.is_empty() {
        return Ok(None);
    }

    let had_snapshot = replay.snapshot.is_some();
    // ⛔ CRPA5: what the saved file already holds, by id AND stamp — a drag that
    // went on after the save merged into an operation the file has, and moved
    // its stamp, and that is work the file does not have.
    let in_the_file: std::collections::HashSet<(crate::id::OpId, u64)> = saved
        .log()
        .operations()
        .iter()
        .map(|operation| (operation.id, operation.lamport))
        .collect();
    let mut project = replay.snapshot.unwrap_or(saved);
    let mut skipped = replay.skipped;

    // ⚠ **The set is built once**, not scanned per operation. It used to be a
    // `.iter().any(...)` inside the loop against a log that grows as `accept`
    // appends — O(n·m), and n is the whole session's log. Recovery is the one
    // moment a producer is already anxious; it should not also be slow.
    // ⛔ S1, item 7: the newest stamp applied for each id, not only whether
    // it was seen.
    let mut seen: std::collections::HashMap<crate::id::OpId, u64> =
        std::collections::HashMap::new();
    for operation in project.log().operations() {
        let newest = seen.entry(operation.id).or_insert(operation.lamport);
        *newest = (*newest).max(operation.lamport);
    }

    for operation in &replay.operations {
        // ⚠ Already-applied operations are the normal case when the snapshot is
        // newer than some of them, so a skip here is not alarming.
        //
        // ⛔⛔ **BUT A LATER FRAME OF A DRAG IS NOT ONE OF THEM** — IPA2, RC
        // review of 2026-09-24. ▶ A coalesced drag keeps ONE id for every frame
        // (`Project::commit_as` hands back the operation the log holds), and
        // every frame is journalled — so the journal holds that id several
        // times, each newer. Skipped by id, a recovery put the fader back where
        // the drag's first frame left it. ⚠ A repeat of the id the log ENDS on,
        // with a newer stamp, is that drag going on: `accept` merges it into the
        // entry exactly as the live session did.
        //
        // ⛔⛔ **ANY REPEAT WITH A NEWER STAMP, NOT ONLY THE LAST ENTRY'S** — S1,
        // review of 2026-09-25 (item 7). ▶ A PEER's frames all carry their one
        // id; a frame that arrived after an edit of this producer's could not
        // merge and is a second entry of the live log, under the same id. ⚠
        // Replayed only when the log ENDED on that id, every such frame was
        // skipped and the peer's fader came back where their drag was
        // interrupted. `accept` appends it exactly as the live session did.
        if seen
            .get(&operation.id)
            .is_some_and(|applied| *applied >= operation.lamport)
        {
            continue;
        }
        seen.insert(operation.id, operation.lamport);
        if project.accept(operation).is_err() {
            skipped += 1;
        }
    }

    let replayed = project
        .log()
        .operations()
        .iter()
        .filter(|operation| !in_the_file.contains(&(operation.id, operation.lamport)))
        .count();
    if replayed == 0 && !had_snapshot {
        return Ok(None);
    }

    Ok(Some(Recovery {
        // ⛔ S1, item 3: a battle belongs to a room, and the room this session
        // was in is gone — see `Project::without_battle`.
        recovered: project.without_battle(),
        replayed,
        had_snapshot,
        ended_mid_record: replay.ended_mid_record,
        skipped,
        journal_path: journal_path.to_path_buf(),
    }))
}

/// Throws a journal away — what *Discard* does.
///
/// ⛔ **Discard means discard.** The offer must not return on the next launch,
/// and the producer's own `.wavelyne` must not have moved.
pub fn discard(journal_path: &Path) -> Result<(), JournalError> {
    if journal_path.is_file() {
        fs::remove_file(journal_path).map_err(disk(journal_path))?;
    }
    Ok(())
}

/// Removes journals that provably hold nothing.
///
/// ⛔ **Every launch opens a journal for the session it just created**, and a
/// session the producer closed without saving leaves that file behind. Found by
/// running the real application rather than by any test: one empty
/// journal per launch, for ever.
///
/// ⛔ **Only zero-length files, and never the one passed in.** A journal with
/// *any* content might hold work nobody has recovered yet, and deleting that is
/// precisely the failure this whole module exists to prevent — so the rule is
/// not "old enough" or "probably fine", it is **provably empty**. A zero-length
/// file cannot even hold the magic.
///
/// ⚠ Returns how many went, and never fails: housekeeping that could stop a
/// session starting would be worse than the litter.
pub fn sweep_empty(dir: &Path, keep: &Path) -> usize {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if path == keep || !is_journal(&path) {
            continue;
        }
        let is_empty = fs::metadata(&path)
            .map(|meta| meta.len() == 0)
            .unwrap_or(false);
        if is_empty && fs::remove_file(&path).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// Where a project's journal lives.
///
/// ⚠ In Wavelyne's own data directory rather than beside the `.wavelyne`, for two
/// reasons: an unsaved project has no folder of its own to put one in, and a
/// producer's project folder is theirs — a stray `.journal` beside their song is
/// litter they did not ask for and would reasonably delete.
#[must_use]
pub fn journal_path_in(dir: &Path, project: &Project) -> PathBuf {
    dir.join(format!("{}.{EXTENSION}", project.id()))
}

/// How old an orphaned journal may be and still be offered — OWNER-C2.
///
/// ⚠ A journal is a crash artefact, and one from a month ago is litter rather
/// than a rescue. ⛔ Offering stale ones would teach a producer to dismiss this
/// dialog by reflex, and it is the one dialog in the product that must never be
/// dismissed by reflex.
pub const ORPHAN_MAX_AGE: Duration = Duration::from_secs(60 * 60 * 24 * 7);

/// The newest recoverable journal in `dir` that is not `keep` — the work of a
/// session that crashed **before it was ever saved**. OWNER-C2.
///
/// ⛔⛔ **A SNAPSHOT IS REQUIRED, AND THAT IS THE WHOLE SAFETY PROPERTY.**
/// [`recover`] replays onto the `saved` project it is given *unless* the journal
/// carries a snapshot of its own. An orphan has no `saved` — the project it
/// belonged to was never written to disk — so a journal without a snapshot would
/// be replayed onto whatever base happened to be open and would produce a
/// project **that never existed**. ▶ Requiring one makes this offer exactly as
/// trustworthy as an ordinary recovery, and `Session` writes a snapshot on an
/// unsaved session's first edit so the case this exists for qualifies.
///
/// ⚠ Never fails: an unreadable directory means no offer, not an error on the
/// launch path.
///
/// # ⚠ What this widens, reviewed rather than assumed
///
/// ▶ Launch used to parse exactly ONE file — the journal named for the project
/// being opened. It now scans the data directory and may parse **any**
/// journal in it, so the surface is worth stating:
///
/// - ⛔ **Bounded.** [`read`] refuses anything without the magic, caps each
///   record at [`MAX_RECORD_BYTES`], and counts damaged records as `skipped`
///   rather than trusting them.
/// - ⚠ **Not a new trust boundary.** This directory is Wavelyne's own per-user
///   data directory. Anyone able to drop a file here can already rewrite the
///   producer's `.wavelyne` files and preferences outright.
/// - ▶ **No injection path.** The only attacker-influenced string that reaches
///   the UI is the recovered project's name, which is interpolated into React
///   text — escaped, never markup.
/// - ✅ **Consent is required.** Nothing is applied until the producer accepts,
///   and the dialog says out loud that this is not their saved project.
#[must_use]
pub fn newest_orphan(dir: &Path, keep: &Path, now: SystemTime) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    let mut best: Option<(SystemTime, PathBuf)> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        if path == keep || !is_journal(&path) {
            continue;
        }
        let Ok(modified) = entry.metadata().and_then(|meta| meta.modified()) else {
            continue;
        };
        // ⚠ `duration_since` fails when the file is in the FUTURE, which a clock
        // that moved backwards produces. ▶ Treat that as recent: the failure a
        // producer cannot forgive is losing work, not being offered it twice.
        if now.duration_since(modified).unwrap_or_default() > ORPHAN_MAX_AGE {
            continue;
        }
        if !read(&path).is_ok_and(|replay| replay.snapshot.is_some()) {
            continue;
        }
        if best.as_ref().is_none_or(|(seen, _)| modified > *seen) {
            best = Some((modified, path));
        }
    }
    best.map(|(_, path)| path)
}

#[cfg(test)]
mod tests {

    /// ⛔ **The writer's bound is the reader's bound.**
    ///
    /// `read` stops at the first record over [`MAX_RECORD_BYTES`] and reports
    /// everything after it as `ended_mid_record` — the ordinary crash case, which
    /// the recovery offer presents as normal. A writer that let one through would
    /// silently discard every operation after it. ⚠ Checked as a number rather
    /// than by writing 256 MB, which is the point of `record_length`.
    #[test]
    fn a_record_the_reader_would_refuse_is_never_written() {
        assert!(record_length(0).is_ok(), "an empty record is legal");
        assert!(
            record_length(MAX_RECORD_BYTES as usize).is_ok(),
            "a record exactly at the limit is legal, because `read` accepts it"
        );

        match record_length(MAX_RECORD_BYTES as usize + 1) {
            Err(JournalError::TooBig { bytes, limit }) => {
                assert_eq!(bytes, MAX_RECORD_BYTES as usize + 1);
                assert_eq!(limit, MAX_RECORD_BYTES);
            }
            other => panic!("a record past the reader's limit was accepted: {other:?}"),
        }

        // ⚠ And the one that used to write a WRONG length rather than a
        // refusal: `u32::try_from(..).unwrap_or(u32::MAX)` desynchronises the
        // whole stream. Only reachable on a 64-bit target.
        #[cfg(target_pointer_width = "64")]
        assert!(
            record_length(u32::MAX as usize + 1).is_err(),
            "a payload that does not fit a u32 length was given one anyway"
        );
    }
    use super::*;
    use crate::id::AuthorId;
    use crate::ops;
    use crate::track::{Track, TrackKind};

    /// ⛔ Step 6: a journal left under the old name is still a journal — found, recovered, swept.
    #[test]
    fn a_journal_under_the_old_name_is_still_one() {
        assert!(is_journal(Path::new("a.wavelynejournal")));
        assert!(is_journal(Path::new("a.oscillatejournal")));
        assert!(!is_journal(Path::new("a.wavelyne")));
        assert!(!is_journal(Path::new("a")));
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join("wavelyne-journal-tests");
        let _ = fs::create_dir_all(&dir);
        let path = dir.join(format!("{name}.{EXTENSION}"));
        let _ = fs::remove_file(&path);
        path
    }

    fn a_session() -> (Project, AuthorId) {
        let author = AuthorId::new();
        (Project::new(author, "Journalled", 0), author)
    }

    /// ⛔ Gemini's review (2026-12-01), B-13: an interval flush handed the bytes to the system's
    /// cache and zeroed the count of operations "not yet on the platter" without putting them
    /// there; the count read zero while a power cut could still take them.
    #[test]
    fn an_interval_flush_puts_what_is_unsynced_on_the_platter_and_only_then_counts_it_synced() {
        let path = scratch("interval-sync");
        let (mut project, _) = a_session();
        let mut journal = Journal::open(&path).unwrap();
        let op = project
            .commit(ops::add_track(Track::new(TrackKind::Audio, "Vocal")), 1)
            .unwrap()
            .unwrap();
        journal.append(&op).unwrap();
        let before = SYNCS.with(std::cell::Cell::get);
        journal.flush(FlushReason::Interval).unwrap();
        assert_eq!(
            SYNCS.with(std::cell::Cell::get) - before,
            1,
            "an interval flush with an operation unsynced did not sync it"
        );
        assert_eq!(journal.unsynced(), 0);
        // ⚠ And a flush with nothing new does not touch the disk again.
        journal.flush(FlushReason::Idle).unwrap();
        assert_eq!(SYNCS.with(std::cell::Cell::get) - before, 1);
        drop(journal);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn an_operation_written_and_flushed_comes_back() {
        let path = scratch("basic");
        let (mut project, _) = a_session();

        let mut journal = Journal::open(&path).unwrap();
        let op = project
            .commit(ops::add_track(Track::new(TrackKind::Audio, "Vocal")), 1)
            .unwrap()
            .unwrap();
        journal.append(&op).unwrap();
        journal.flush(FlushReason::TransportStopped).unwrap();
        drop(journal);

        let replay = read(&path).unwrap();
        assert_eq!(replay.operations.len(), 1);
        assert_eq!(replay.operations[0].id, op.id);
        assert!(!replay.ended_mid_record);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn recovery_lands_on_the_last_operation_that_reached_disk() {
        // ⛔ The owner's requirement, stated as a test: recover the entire
        // workflow from the moment the crash happened.
        let path = scratch("to-the-moment");
        let (mut saved, _) = a_session();

        // What the producer last chose to save.
        let track = Track::new(TrackKind::Midi, "Keys");
        let track_id = track.id;
        saved.commit(ops::add_track(track), 1).unwrap().unwrap();
        let on_disk = saved.clone();

        // Twelve more edits after the save, journalled as they happen.
        let mut journal = Journal::open(&path).unwrap();
        for n in 0..12_i64 {
            let op = saved
                .commit(ops::rename_track(track_id, format!("Keys {n}")), 10 + n)
                .unwrap()
                .unwrap();
            journal.append(&op).unwrap();
        }
        journal.flush(FlushReason::Interval).unwrap();
        drop(journal); // ⚠ Stands in for the process dying.

        let recovery = recover(on_disk, &path).unwrap().unwrap();
        assert_eq!(recovery.replayed, 12);
        assert_eq!(recovery.recovered.track(track_id).unwrap().name, "Keys 11");
        assert_eq!(recovery.recovered, saved);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn a_journal_that_ends_mid_record_keeps_everything_before_it() {
        // ⛔ The ordinary crash shape: the length was written and the payload
        // was not. Expected, not an error — and dropping the whole journal
        // because of it would lose the entire session.
        let path = scratch("torn-tail");
        let (mut project, _) = a_session();

        let mut journal = Journal::open(&path).unwrap();
        for n in 0..5_i64 {
            let op = project
                .commit(
                    ops::add_track(Track::new(TrackKind::Audio, format!("T{n}"))),
                    n,
                )
                .unwrap()
                .unwrap();
            journal.append(&op).unwrap();
        }
        journal.flush(FlushReason::Closing).unwrap();
        drop(journal);

        // Tear the file in the middle of the last record.
        let mut bytes = fs::read(&path).unwrap();
        bytes.truncate(bytes.len() - 30);
        fs::write(&path, &bytes).unwrap();

        let replay = read(&path).unwrap();
        assert!(replay.ended_mid_record);
        assert_eq!(
            replay.operations.len(),
            4,
            "the four whole records survived"
        );
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn every_truncation_of_a_journal_reads_without_panicking() {
        // ⛔ A journal is untrusted input on disk like any other file.
        let path = scratch("every-cut");
        let (mut project, _) = a_session();
        let mut journal = Journal::open(&path).unwrap();
        for n in 0..4_i64 {
            let op = project
                .commit(
                    ops::add_track(Track::new(TrackKind::Audio, format!("T{n}"))),
                    n,
                )
                .unwrap()
                .unwrap();
            journal.append(&op).unwrap();
        }
        journal.flush(FlushReason::Closing).unwrap();
        drop(journal);

        let good = fs::read(&path).unwrap();
        for cut in 0..good.len() {
            fs::write(&path, &good[..cut]).unwrap();
            // ⚠ Any outcome except a crash. A short prefix is not a journal;
            // a longer one is a journal with a torn tail.
            let _ = read(&path);
        }
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn a_corrupt_record_length_errors_rather_than_allocating() {
        // ⛔ Four bytes of corruption, and without the cap an allocation the
        // process aborts on. Same bug as the container's, same answer.
        let path = scratch("huge-length");
        let (mut project, _) = a_session();
        let mut journal = Journal::open(&path).unwrap();
        let op = project
            .commit(ops::add_track(Track::new(TrackKind::Audio, "T")), 1)
            .unwrap()
            .unwrap();
        journal.append(&op).unwrap();
        journal.flush(FlushReason::Closing).unwrap();
        drop(journal);

        let mut bytes = fs::read(&path).unwrap();
        bytes[13..17].copy_from_slice(&u32::MAX.to_le_bytes());
        fs::write(&path, &bytes).unwrap();

        let replay = read(&path).unwrap();
        assert!(replay.ended_mid_record);
        assert!(replay.operations.is_empty());
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn a_snapshot_bounds_the_replay() {
        // ⚠ Snapshots exist to bound replay, not to be the recovery.
        let path = scratch("snapshotted");
        let (mut project, _) = a_session();
        let track = Track::new(TrackKind::Audio, "A");
        let track_id = track.id;
        project.commit(ops::add_track(track), 0).unwrap().unwrap();

        let mut journal = Journal::open(&path).unwrap();
        for n in 0..10_i64 {
            let op = project
                .commit(ops::rename_track(track_id, format!("A{n}")), n)
                .unwrap()
                .unwrap();
            journal.append(&op).unwrap();
        }
        journal.snapshot(&project).unwrap();
        for n in 10..15_i64 {
            let op = project
                .commit(ops::rename_track(track_id, format!("A{n}")), n)
                .unwrap()
                .unwrap();
            journal.append(&op).unwrap();
        }
        journal.flush(FlushReason::Closing).unwrap();
        drop(journal);

        let replay = read(&path).unwrap();
        assert!(replay.snapshot.is_some());
        // ⛔ Only what came after the snapshot has to be replayed.
        assert_eq!(replay.operations.len(), 5);

        let recovery = recover(Project::new(AuthorId::new(), "irrelevant", 0), &path)
            .unwrap()
            .unwrap();
        assert_eq!(recovery.recovered.track(track_id).unwrap().name, "A14");
        let _ = fs::remove_file(&path);
    }

    /// ⛔⛔ **A JOURNAL THAT ENDS ON A SNAPSHOT STILL HOLDS WORK** — CRPA5.
    ///
    /// ▶ A snapshot is written every [`SNAPSHOT_EVERY`] operations. ⚠ A crash
    /// right after one leaves a journal whose LAST record is that snapshot —
    /// five hundred operations of work that is in no saved file — and `recover`
    /// reported `replayed: 0` for it, because nothing came after the snapshot.
    /// The application offers a recovery only when `replayed > 0`, so that work
    /// was never offered, and the next save threw the journal away.
    ///
    /// ⛔ `replayed` is *how many operations the recovered project has beyond
    /// the saved one* — the snapshot's own operations included.
    #[test]
    fn a_journal_that_ends_on_a_snapshot_still_offers_its_work() {
        let path = scratch("ends-on-a-snapshot");
        let (mut project, _) = a_session();
        let saved = project.clone();

        let mut journal = Journal::open(&path).unwrap();
        for n in 0..3_i64 {
            let op = project
                .commit(
                    ops::add_track(Track::new(TrackKind::Audio, format!("T{n}"))),
                    n,
                )
                .unwrap()
                .unwrap();
            journal.append(&op).unwrap();
        }
        journal.snapshot(&project).unwrap();
        journal.flush(FlushReason::Closing).unwrap();
        drop(journal);

        let recovery = recover(saved, &path).unwrap().unwrap();
        assert_eq!(recovery.recovered, project);
        assert_eq!(
            recovery.replayed, 3,
            "⛔⛔ three operations of unsaved work sit in the snapshot and the \
             offer said there was nothing to recover"
        );
        let _ = fs::remove_file(&path);
    }

    /// ⚠ **THE NEGATIVE CONTROL.** A snapshot of exactly what is already held —
    /// what `accept_recovery` writes the instant a recovery is taken — offers
    /// nothing, or the session would offer to recover itself.
    #[test]
    fn a_snapshot_of_what_is_already_held_offers_nothing() {
        let path = scratch("snapshot-of-the-same");
        let (mut project, _) = a_session();
        project
            .commit(ops::add_track(Track::new(TrackKind::Audio, "A")), 1)
            .unwrap()
            .unwrap();
        let mut journal = Journal::open(&path).unwrap();
        journal.snapshot(&project).unwrap();
        journal.flush(FlushReason::Closing).unwrap();
        drop(journal);

        let recovery = recover(project.clone(), &path).unwrap();
        assert!(
            recovery.is_none_or(|recovery| recovery.replayed == 0),
            "⛔ the session would offer to recover what it already holds"
        );
        let _ = fs::remove_file(&path);
    }

    /// ⛔⛔ **A RECOVERED DRAG ENDS WHERE THE DRAG ENDED** — IPA2's journal half.
    ///
    /// ▶ Every frame of a fader drag is one operation under ONE id now, and every
    /// frame is journalled as it happens. ⚠ `recover` skipped an id it had seen,
    /// so it replayed the first frame and dropped the rest: the fader came back
    /// where the drag started, not where it ended.
    #[test]
    fn a_recovered_drag_lands_on_its_last_frame() {
        let path = scratch("drag-frames");
        let (mut project, _) = a_session();
        let track = Track::new(TrackKind::Audio, "Vocal");
        let id = track.id;
        project.commit(ops::add_track(track), 1).unwrap().unwrap();
        let saved = project.clone();

        let mut journal = Journal::open(&path).unwrap();
        for (frame, gain) in [-1.0_f32, -4.0, -9.0].into_iter().enumerate() {
            let op = project
                .commit(ops::set_track_gain(id, gain), 2 + frame as i64)
                .unwrap()
                .unwrap();
            journal.append(&op).unwrap();
        }
        journal.flush(FlushReason::Closing).unwrap();
        drop(journal);

        let recovery = recover(saved, &path).unwrap().unwrap();
        assert_eq!(
            recovery.recovered.track(id).map(|track| track.gain_db),
            Some(-9.0),
            "⛔⛔ the recovered fader is not where the drag ended"
        );
        assert_eq!(recovery.recovered, project);
        assert_eq!(recovery.replayed, 1, "⚠ one drag is one operation");
        let _ = fs::remove_file(&path);
    }

    /// ⛔⛔ **A PEER'S DRAG THAT THIS PRODUCER'S OWN EDIT INTERRUPTED RECOVERS
    /// TO ITS LAST FRAME TOO** — S1, review of 2026-09-25 (item 7).
    ///
    /// ▶ A peer's frames all carry one id (their log coalesced them). A frame
    /// arriving after an edit of this producer's is a second entry in THIS log,
    /// under the same id. ⚠ Recovery replayed a repeated id only when it was the
    /// log's LAST entry, so every later frame behind an interleaved edit was
    /// skipped and the fader came back where the drag was interrupted.
    #[test]
    fn a_recovered_peer_drag_interleaved_with_my_edit_lands_on_its_last_frame() {
        let path = scratch("peer-drag-frames");
        let (mut project, _) = a_session();
        let track = Track::new(TrackKind::Audio, "Vocal");
        let id = track.id;
        project.commit(ops::add_track(track), 1).unwrap().unwrap();
        let saved = project.clone();
        let them = AuthorId::new();

        let mut journal = Journal::open(&path).unwrap();
        // ⚠ The peer's drag: ONE id for every frame, as their log holds it.
        let (kind, edits) = ops::set_track_gain(id, -3.0);
        let mut frame = Operation::new(them, project.log().lamport() + 1, kind, edits, 2);
        let landed = project.accept(&frame).unwrap();
        journal.append(&landed).unwrap();
        // ⚠ This producer's own edit lands between two of the peer's frames.
        let mine = project
            .commit(ops::rename_track(id, "Lead"), 3)
            .unwrap()
            .unwrap();
        journal.append(&mine).unwrap();
        // ⚠ And the drag goes on: the same id, a newer stamp, a newer value.
        frame.lamport = project.log().lamport() + 1;
        frame.edits[0].after = crate::op::Value::Real(-12.0);
        let landed = project.accept(&frame).unwrap();
        journal.append(&landed).unwrap();
        journal.flush(FlushReason::Closing).unwrap();
        drop(journal);

        let recovery = recover(saved, &path).unwrap().unwrap();
        assert_eq!(
            recovery.recovered.track(id).map(|track| track.gain_db),
            Some(-12.0),
            "⛔⛔ the recovered fader is where the peer's drag was interrupted, \
             not where it ended"
        );
        assert_eq!(recovery.recovered, project);
        let _ = fs::remove_file(&path);
    }

    /// ⛔⛔ **A ROOM GUEST WHO REJOINS DOES NOT RECOVER LAST SESSION'S WORK ONTO
    /// THIS ONE** — CRPA18.
    ///
    /// ▶ The journal is named for the project id, and a rejoin adopts the same
    /// id — so the old journal, snapshot and all, was appended to. It was not
    /// fresh, so the application's snapshot-before-the-first-edit rule never
    /// ran, and a recovery replayed the old session and then this one's edits on
    /// top: a project that never existed.
    #[test]
    fn a_journal_begun_for_an_adopted_project_holds_nothing_of_the_last_session() {
        let path = scratch("rejoin");
        // ⚠ Last session: the room's project, journalled, one edit in.
        let (mut last, _) = a_session();
        let mut journal = Journal::open(&path).unwrap();
        journal.snapshot(&last).unwrap();
        let op = last
            .commit(ops::add_track(Track::new(TrackKind::Audio, "Last time")), 1)
            .unwrap()
            .unwrap();
        journal.append(&op).unwrap();
        journal.flush(FlushReason::Closing).unwrap();
        drop(journal);

        // ⚠ This session: the host's snapshot, adopted whole.
        let (adopted, _) = a_session();
        let mut journal = Journal::begin(&path).unwrap();
        assert!(
            journal.is_fresh(),
            "⛔⛔ the adopted project was handed last session's journal, so the \
             snapshot-before-the-first-edit rule will never run"
        );
        // ⚠ What `Session::journal_append` does before the first edit of a
        // project that has never been saved.
        journal.snapshot(&adopted).unwrap();
        let mut now = adopted.clone();
        let op = now
            .commit(ops::add_track(Track::new(TrackKind::Audio, "This time")), 2)
            .unwrap()
            .unwrap();
        journal.append(&op).unwrap();
        journal.flush(FlushReason::Closing).unwrap();
        drop(journal);

        let recovery = recover(adopted, &path).unwrap().unwrap();
        assert_eq!(
            recovery.recovered, now,
            "⛔⛔ the recovery is not the session that was running"
        );
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn the_sweep_removes_only_what_provably_holds_nothing() {
        // ⛔ A journal with ANY content might hold work nobody has recovered.
        // The rule is not "old enough" — it is **provably empty**.
        let dir = std::env::temp_dir().join("wavelyne-journal-sweep");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let empty = dir.join(format!("empty.{EXTENSION}"));
        let holds_something = dir.join(format!("full.{EXTENSION}"));
        let current = dir.join(format!("current.{EXTENSION}"));
        let not_ours = dir.join("something-else.txt");

        fs::write(&empty, b"").unwrap();
        fs::write(&holds_something, MAGIC).unwrap();
        fs::write(&current, b"").unwrap();
        fs::write(&not_ours, b"").unwrap();

        assert_eq!(sweep_empty(&dir, &current), 1);

        assert!(!empty.exists(), "an empty journal went");
        assert!(holds_something.exists(), "⛔ a journal with content stayed");
        assert!(current.exists(), "⛔ the session's own journal stayed");
        assert!(
            not_ours.exists(),
            "a file that is not a journal was left alone"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_sweep_on_a_directory_that_is_not_there_is_not_an_error() {
        // ⚠ Housekeeping that could stop a session starting would be worse than
        // the litter.
        assert_eq!(
            sweep_empty(Path::new("/definitely/not/a/folder"), Path::new("/x")),
            0
        );
    }

    #[test]
    fn there_is_nothing_to_offer_when_nothing_crashed() {
        let path = scratch("no-journal");
        let (project, _) = a_session();
        assert!(recover(project, &path).unwrap().is_none());
    }

    #[test]
    fn discard_means_discard() {
        // ⛔ The offer must not return on the next launch.
        let path = scratch("discarded");
        let (mut project, _) = a_session();
        let mut journal = Journal::open(&path).unwrap();
        let op = project
            .commit(ops::add_track(Track::new(TrackKind::Audio, "T")), 1)
            .unwrap()
            .unwrap();
        journal.append(&op).unwrap();
        journal.flush(FlushReason::Closing).unwrap();
        drop(journal);

        assert!(recover(Project::new(AuthorId::new(), "x", 0), &path)
            .unwrap()
            .is_some());
        discard(&path).unwrap();
        assert!(recover(Project::new(AuthorId::new(), "x", 0), &path)
            .unwrap()
            .is_none());
        assert!(!path.exists());
    }

    #[test]
    fn reopening_a_journal_appends_rather_than_starting_again() {
        // ⛔ A journal that already exists belongs to a session that did not
        // close cleanly. Truncating it here would throw away the recovery.
        let path = scratch("reopened");
        let (mut project, _) = a_session();

        let mut journal = Journal::open(&path).unwrap();
        let first = project
            .commit(ops::add_track(Track::new(TrackKind::Audio, "One")), 1)
            .unwrap()
            .unwrap();
        journal.append(&first).unwrap();
        journal.flush(FlushReason::Closing).unwrap();
        drop(journal);

        let mut journal = Journal::open(&path).unwrap();
        let second = project
            .commit(ops::add_track(Track::new(TrackKind::Audio, "Two")), 2)
            .unwrap()
            .unwrap();
        journal.append(&second).unwrap();
        journal.flush(FlushReason::Closing).unwrap();
        drop(journal);

        let replay = read(&path).unwrap();
        assert_eq!(replay.operations.len(), 2);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn only_the_boundaries_that_matter_sync_to_the_platter() {
        // ⛔ The decision to re-read before changing it: an `fsync` per operation
        // stalls the UI thread on disk during exactly the gesture the journal
        // protects.
        assert!(!FlushReason::Interval.is_immediate());
        assert!(!FlushReason::Idle.is_immediate());
        for reason in [
            FlushReason::TransportStopped,
            FlushReason::TakeFinished,
            FlushReason::DialogClosed,
            FlushReason::ProjectSaved,
            FlushReason::Panicking,
            FlushReason::Closing,
        ] {
            assert!(reason.is_immediate(), "{reason:?} must sync");
        }
    }

    #[test]
    fn something_that_is_not_a_journal_is_named_as_such() {
        let path = scratch("not-a-journal");
        fs::write(&path, b"just some text in a file").unwrap();
        assert!(matches!(read(&path), Err(JournalError::NotAJournal)));
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn a_snapshot_becomes_due_after_the_interval() {
        let path = scratch("due");
        let (mut project, _) = a_session();
        let track = Track::new(TrackKind::Audio, "A");
        let track_id = track.id;
        project.commit(ops::add_track(track), 0).unwrap().unwrap();

        let mut journal = Journal::open(&path).unwrap();
        let mut due_at = None;
        for n in 0..SNAPSHOT_EVERY as i64 {
            let op = project
                .commit(ops::rename_track(track_id, format!("A{n}")), n)
                .unwrap()
                .unwrap();
            if journal.append(&op).unwrap() && due_at.is_none() {
                due_at = Some(n);
            }
        }
        assert_eq!(due_at, Some(SNAPSHOT_EVERY as i64 - 1));
        let _ = fs::remove_file(&path);
    }
}
