//! ⛔ **The seam between the project model and the application** — what a
//! producer's *Save*, *Undo* and *Open recent* actually reach.
//!
//! # Why this module exists at all
//!
//! ⚠ **Phase Gate 2's whole lesson.** Three features were fully built, fully
//! unit-tested, and did not work at all, because the tests covered the *pieces*
//! and never the **seam** between them: the audio callback passed no record tap,
//! a strip's meter slot was assigned only to the master, and the meter snapshot
//! carried no CORS header. Each was a `None`, a hard-coded index or a constant
//! that should have been a variable, sitting in exactly this layer.
//!
//! So [`Session`] is a real type with real tests rather than a handful of
//! statements inside a `#[tauri::command]`. Everything a command does is one
//! method here, and the methods are tested without a window.
//!
//! # What it owns
//!
//! The project, the undo history, the journal, the recent list and the default
//! template — because all five have to move together. A *Save* touches the
//! project, the journal and the recent list; an *Open* touches all five.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use wavelyne_project::file::KeptChunk;
use wavelyne_project::history::{History, Step};
use wavelyne_project::id::{AudioSourceId, AuthorId, TrackId};
use wavelyne_project::io::{self as project_io, RecentProjects};
use wavelyne_project::journal::{self, FlushReason, Journal, Recovery};
use wavelyne_project::kumite::{Arena, Battle, Seat, Verdict as TurnVerdict};
use wavelyne_project::log::LogMark;
use wavelyne_project::op::{Edit, OpKind, Operation, Value};
use wavelyne_project::peer::PeerId;
use wavelyne_project::project::{ApplyError, Committed};
use wavelyne_project::sync::{Permissions, Sync, SyncError, Verdict, MAX_EDITS};
use wavelyne_project::takeover::{Grant, Grants};
use wavelyne_project::template::Template;
use wavelyne_project::Project;

use crate::relink::Relinkable;
use crate::store;

/// Where the recent-projects list is kept.
pub const RECENT_FILE: &str = "recent-projects.json";
/// Where the producer's own default session is kept.
pub const TEMPLATE_FILE: &str = "default-session.json";

/// ⛔⛔ **WHO THIS PRODUCER IS, AND IT HAS TO SURVIVE A RESTART.**
///
/// ⚠ **The author id used to be `AuthorId::new()` at every launch**, and that
/// was a real, shipping defect that TASK-106 is what finally showed:
///
/// | What | Why it broke |
/// |---|---|
/// | ⛔ **Undo did nothing after opening a saved project** | `commit` attributes an operation to the *log's* author — the one stored in the file — and `undo` asks `History` for the *session's*. After an open the two are different ids, so `can_undo` was false and `Ctrl+Z` did nothing, silently |
/// | ⛔ `history.rs` promises *"save, quit and reopen restores the undo stack for free"* | It cannot, if "you" are a different person every launch |
/// | ⛔ A room could not tell two peers apart across a reconnect | Rejoining made you a stranger to your own operations |
///
/// ▶ So it is minted once and kept. ⚠ **It is not an account and not a name** —
/// it is a random id in this machine's own data directory, and it identifies a
/// *seat*, not a person.
pub const AUTHOR_FILE: &str = "author.json";

/// What the front end is told about the open project.
///
/// ⚠ Deliberately a **summary**, not the project. The arrangement view (Phase 4)
/// reads the model; a menu bar needs a name, a dirty flag and whether undo is
/// available, and sending four hundred thousand clips through `invoke` to
/// decide whether to grey out a menu item is the shape `prd.md` § 2.4 warns
/// about for meters.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ProjectSummary {
    /// What the producer calls it.
    pub name: String,
    /// Where it is saved, if it has been.
    pub path: Option<String>,
    /// ⛔ Whether there are changes the `.wavelyne` on disk does not have.
    pub dirty: bool,
    /// Whether it may be edited. ⚠ False for a project a newer Wavelyne wrote.
    pub read_only: bool,
    /// How many tracks it has.
    pub track_count: u32,
    /// How many clips it has.
    pub clip_count: u32,
    /// How many patterns it has.
    pub pattern_count: u32,
    /// Whether there is anything to undo.
    pub can_undo: bool,
    /// Whether there is anything to redo.
    pub can_redo: bool,
    /// The translation key naming the gesture undo would reverse.
    pub undo_label_key: Option<String>,
    /// The translation key naming the gesture redo would restore.
    pub redo_label_key: Option<String>,
    /// How many operations are in the log.
    pub operations: u32,
    /// ⚠ How long a power cut could cost, in milliseconds. See
    /// [`journal::FLUSH_INTERVAL_MS`] — the promise's asterisk, stated rather
    /// than implied.
    #[ts(type = "number")]
    pub flush_interval_ms: u64,
    /// ⛔⛔ **A CRASHED SESSION'S WORK THAT HAS NOT BEEN ANSWERED** — CRPA1, RC
    /// review of 2026-09-24.
    ///
    /// ▶ The offer was read by the File menu when it MOUNTED and never again, so
    /// a project opened afterwards — from the menu, a recent row or a
    /// double-click — never showed its own journal's work, and the next Save
    /// deleted the journal. ⚠ It rides the summary now, which every door that
    /// replaces the project already answers with, so no path can open a project
    /// without the page hearing its offer. Cheap: held, not recomputed.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery: Option<RecoveryOffer>,
    /// ⛔ **What was repaired as this project opened**, as one sentence — CRPA14.
    /// ⚠ Present only after an open that changed something, until the next
    /// save writes the repaired project back.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repaired: Option<String>,
    /// ⛔⛔ **A LESSON IS OPEN, AND THIS IS ITS OWN PROJECT** — TASK-401
    /// (FR-112, owner 2026-11-04). The producer's project is parked, untouched,
    /// until the lesson closes: its name and whether it has unsaved changes, so
    /// the window can say so. ⚠ Absent for every project that is not a
    /// lesson's.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lesson: Option<LessonOpen>,
}

/// ⛔ **What a lesson's scratch project says of the project it parked** —
/// [`ProjectSummary::lesson`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct LessonOpen {
    /// The producer's project's name.
    pub producer: String,
    /// Whether it has changes its file does not — kept, parked, untouched.
    pub producer_dirty: bool,
}

/// What the front end is told about a recovery that is on offer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct RecoveryOffer {
    /// What the recovered project is called.
    pub name: String,
    /// Which file it belongs to, if it had one.
    pub path: Option<String>,
    /// How many operations would be replayed.
    pub replayed: u32,
    /// ⚠ Whether the journal ended mid-record — i.e. whether it really crashed.
    pub ended_mid_record: bool,
    /// How many damaged records were skipped.
    pub skipped: u32,
    /// ⛔⛔ Whether this is an **orphan** — the work of a session that crashed
    /// before it was ever saved, found by scanning rather than by name.
    ///
    /// ⚠ The dialog must say so. An ordinary recovery offers back the project
    /// the producer already has open; this one offers a project they have not
    /// opened, and wording the two the same way would make a claim that is not
    /// true. See `Session::pending_orphan` — OWNER-C2.
    pub from_unsaved_session: bool,
}

/// Whether a recovery actually has something to give back.
///
/// ⛔⛔ **"THE JOURNAL IS NOT EMPTY" IS A DIFFERENT QUESTION.** ▶ Since
/// `accept_recovery` began writing a snapshot immediately — so accepted work is
/// durable before the next edit — this project's own journal is non-empty the
/// instant a recovery is taken. ⚠ Asking only whether it holds bytes made the
/// session **offer to recover itself**, over work it was already holding.
///
/// ▶ `replayed` is how many operations would go ON TOP of what the project has,
/// which is exactly the question: zero means the journal describes the state in
/// memory rather than anything beyond it.
///
/// ⚠ `ended_mid_record` is deliberately NOT enough on its own — a torn trailing
/// record whose complete operations were all already applied restores nothing.
fn worth_offering(recovery: &Recovery) -> bool {
    recovery.replayed > 0
}

/// Whether `a` and `b` name the same file: the same path, or — both there — the
/// same file once each is resolved (another case or separator on Windows, a link).
fn same_file(a: &Path, b: &Path) -> bool {
    a == b
        || matches!(
            (std::fs::canonicalize(a), std::fs::canonicalize(b)),
            (Ok(a), Ok(b)) if a == b
        )
}

/// ⛔⛔ **THE LARGEST PROJECT A ROOM MAY HAND THIS MACHINE.**
///
/// ⚠ **The same number as `MAX_SNAPSHOT_CHARS` in `src/lib/room/relay.ts`**, and
/// both exist on purpose: the page refuses before it spends the bandwidth, and
/// this refuses before it spends the memory. ▶ `the_snapshot_bound_agrees` in
/// `tests/a_preset_cannot_be_a_bomb.rs`'s sibling holds them equal.
///
/// ⛔ A project this size is already far past what a room is for — a snapshot
/// crosses as base64 through a data channel, in 64 KiB pieces.
pub const MAX_SNAPSHOT_BYTES: usize = 64 * 1024 * 1024;

/// Why the session refused.
///
/// ⛔ **A refusal is not "nothing changed", and conflating them was a real
/// defect.** `Project::commit` returns `Ok(None)` for a gesture that turned out
/// to be a no-op — a drag that ended where it started — and the seam used to
/// return the same thing when a read-only project refused the edit. The
/// producer then pressed an enabled *Undo* on a project a newer Wavelyne wrote and
/// got silence, which is the failure `src/state/project.ts` names as the one
/// this application is least allowed to have.
#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    /// The project came from a newer Wavelyne and may only be read.
    #[error("this project was saved by a newer Wavelyne and can only be read")]
    ReadOnly,
    /// ⛔⛔ **THIS TRACK IS HANDED OVER AND SOMEBODY ELSE IS HOLDING IT** —
    /// TASK-112, § F-02.
    ///
    /// ⚠ **This is the OWNER's own refusal.** *"While held, they are the only
    /// writer for that scope — including the owner, who sees their own edits
    /// refused."* ▶ A grant that bound everybody except the person who gave it
    /// would be a suggestion, not a handover.
    #[error("you handed that track over — take it back to edit it again")]
    HandedOver {
        /// Which track, so the panel can name it.
        track: TrackId,
    },
    /// The operation itself was refused — see [`ApplyError`].
    #[error(transparent)]
    Apply(#[from] ApplyError),
    /// ⛔ **A peer's operation was refused** — TASK-106. ⚠ Distinct from
    /// [`Self::Apply`] on purpose: this one is a *strike* against the peer that
    /// sent it, and three strikes disconnects them. An `Apply` failure is this
    /// machine's own model saying no.
    #[error(transparent)]
    Sync(#[from] SyncError),
    /// ⛔ **A peer's project snapshot could not be read** — TASK-106A. ⚠ Also a
    /// strike: these bytes came from them, through the same reader a `.wavelyne`
    /// goes through.
    #[error(transparent)]
    Snapshot(#[from] wavelyne_project::file::ManifestError),
    /// ⛔⛔ **A peer sent more project than this build will take in.**
    ///
    /// ▶ Found by the TASK-141 parser audit: the only bound on an adopted
    /// snapshot lived in `src/lib/room/relay.ts`, while both of its siblings —
    /// an operation and a take — are bounded in the page **and** again in Rust.
    /// ⚠ A strike, like every other refusal of a peer's bytes.
    #[error(
        "that project is larger than Wavelyne will take in from a room ({found} bytes, limit {max})"
    )]
    SnapshotTooLarge {
        /// How big it was.
        found: usize,
        /// The bound it passed.
        max: usize,
    },
    /// ⛔⛔ **A PEER'S TAKE WAS REFUSED** — TASK-106D.
    ///
    /// ⚠ **A variant rather than a `String`, for the reason [`Self::Sync`] is
    /// one.** The caller has to decide *strike or no strike*, and a match arm is
    /// a decision the compiler asks for while a string comparison is one
    /// somebody remembers. ▶ Most [`TakeError`]s are the peer being wrong — bytes
    /// that are not the take they said, a size nothing records, a sample this
    /// project never held — and those are strikes. ⛔ The ones that are this
    /// machine's own state are not — see [`TakeError::is_local`] (CRS1).
    #[error(transparent)]
    Take(#[from] TakeError),
    /// ⛔⛔ **THIS PRODUCER'S OWN CLIP GESTURE LANDS IN SOMEBODY ELSE'S KUMITE
    /// BARS** — CRB5.
    ///
    /// ▶ The battle is project state every machine holds, and every other
    /// machine refuses this operation in `Sync::admit`. ⚠ Committed here it
    /// would stand on this machine alone and the room would disagree about the
    /// arrangement for good — so it is refused before it is minted, the way the
    /// owner lock refuses a handed-over track.
    #[error("those bars belong to somebody else's turn in the battle")]
    NotYourBars,
    /// ⛔ A clip edit whose window the battle cannot decide — refused, as every
    /// other machine would refuse it.
    #[error("that clip edit cannot be placed inside the battle's turns")]
    Unplaceable,
    /// ⛔ **A battle that could not start**, with the reason in the producer's
    /// words.
    #[error("{0}")]
    Battle(String),
    /// ⛔⛔ **MORE IN ONE STEP THAN A ROOM CARRIES** — R6A-5, M3's closeout
    /// round six.
    ///
    /// ▶ `Sync::publish` refuses an operation of more than `MAX_EDITS` edits
    /// (a peer's `admit` counts one a strike), and `share` cannot say so: in a
    /// room, 1,100 selected notes transposed at once applied here, reached
    /// nobody, and the room split with no word. ⚠ Refused before anything
    /// commits, and in a room only — alone, a step of any size applies.
    #[error(
        "that is {edits} changes in one step, and a room carries at most {limit} at a time — \
         while the room is open, do it in smaller parts"
    )]
    TooManyEdits {
        /// How many the step makes.
        edits: usize,
        /// What a room carries.
        limit: usize,
    },
}

/// ⛔⛔ **WHY A TAKE FROM A PEER WAS NOT WRITTEN** — TASK-106D.
///
/// ⚠ **Every variant is a refusal and none is a best effort.** These bytes came
/// off a data channel from somebody running their own client; a receiver that
/// salvaged what it could would turn a hostile or corrupt transfer into a `.wav`
/// on a producer's disk that their arrangement then plays and renders.
///
/// ⚠ **Each one has its own sentence**, the rule [`SyncError`] already keeps: a
/// producer reading *"that take is not the recording this project names"* knows
/// something a generic failure does not tell them.
#[derive(Debug, thiserror::Error)]
pub enum TakeError {
    /// ⛔ Larger than [`crate::takewire::MAX_TAKE_BYTES`], and **named**, so a
    /// producer can send it another way rather than watch a room stall.
    #[error("that take is {got} bytes and a room carries at most {limit}")]
    TooLarge {
        /// How big it turned out to be.
        got: usize,
        /// The bound it broke.
        limit: usize,
    },
    /// ⛔ There is no such sample in the open project — or there is one and it is
    /// not a take this machine may send.
    #[error("this project has no sample by that id, so there is nothing that take belongs to")]
    NoSuchSource,
    /// ⛔⛔ **The sample already has a file on this machine**, so nothing may
    /// overwrite it. ⚠ This is also the flood bound: a peer gets one take per
    /// sample, and a sample closes the moment its bytes land.
    #[error("that sample already has a file on this machine")]
    AlreadyHere,
    /// ⛔ This machine has nowhere to put a take.
    #[error("this machine has no writable takes folder")]
    NoTakesFolder,
    /// ⛔ The read or the write itself failed, carrying the reason.
    #[error("that take could not be written: {0}")]
    NotWritten(String),
    /// ⛔⛔ **THE BYTES ARE NOT THE TAKE THE PROJECT RECORDS.**
    ///
    /// ⚠ **Content-addressed, which is what makes this checkable at all.** The
    /// project carries the SHA of the take's audio data; the file that just
    /// landed is hashed the same way and must agree, or a peer has substituted
    /// their own audio for a clip in somebody else's arrangement.
    #[error("that take is not the recording this project names — its audio does not match")]
    NotThatTake,
}

impl TakeError {
    /// ⛔⛔ **THIS MACHINE SAYING NO, WHICH IS NOBODY'S STRIKE** — CRS1, RC
    /// review of 2026-09-24.
    ///
    /// ▶ `room_take_in` answered every one of these as *refused*, and a refusal
    /// is a strike against the sender. ⚠ A guest who rejoined already held the
    /// host's takes, so every one came back `AlreadyHere` — and with three or
    /// more takes the host was struck out of their own room on the guest's
    /// screen, for sending exactly what an honest host sends.
    ///
    /// ⚠ **Exhaustive, with no `_` arm**, for the reason `SessionError::
    /// is_hostile` gives: a new variant must be decided, not defaulted.
    #[must_use]
    pub const fn is_local(&self) -> bool {
        match self {
            // ✅ The sample already has its file here (a rejoin), this machine
            // has nowhere to put one, or its own disk said no.
            Self::AlreadyHere | Self::NoTakesFolder | Self::NotWritten(_) => true,
            // ⛔ Bytes that break the bound, name no sample the project holds, or
            // are not the recording the project names — the sender's doing.
            Self::TooLarge { .. } | Self::NoSuchSource | Self::NotThatTake => false,
        }
    }
}

/// ⛔⛔ **WHERE A PEER'S TAKE WILL GO, AND WHAT IT MUST HASH TO** — CRT5.
///
/// ▶ Decided under the session lock, which is cheap; the write and the hash —
/// up to 32 MiB — happen with the lock given back. See [`Session::take_plan`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakePlan {
    /// Which sample it is.
    pub id: AudioSourceId,
    /// ⛔ The file it will be, inside this machine's takes folder, named from
    /// the parsed id — never from anything the peer sent.
    pub path: PathBuf,
    /// What the audio that lands must hash to.
    pub sha256: [u8; 32],
}

/// What writing a take to disk came to. See [`write_take`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Landed {
    /// ✅ The bytes were written and hash to the recording.
    Written,
    /// ✅ **The file was already here and IS the recording** — a rejoin, or a
    /// transfer that finished after a crash. Relinked rather than refused.
    AlreadyThere,
}

/// ⛔ **The most operations that may wait to go out to a room.**
///
/// ⚠ **A bound rather than a growing queue.** A data channel that has stalled —
/// a peer whose laptop shut its lid — must not turn into a buffer holding a
/// producer's whole session. ▶ Two hundred is several seconds of the fastest
/// gesture this application produces (a knob drag, coalesced), and dropping the
/// oldest is safe because last-writer-wins settles the state on the next write
/// to the same target.
const MAX_OUTBOX: usize = 200;

/// ⛔⛔ **WHAT CAME OF A PEER'S OPERATION, INCLUDING WORK THE CALLER MUST STILL
/// DO** — TASK-116A.
///
/// ▶ [`Session::admit`] returned `Option<Operation>` and did the sample search
/// itself, **inside the caller's `with_session` lock**. That lock is the one the
/// playback worker takes every 20 ms, and the search walks up to 200,000
/// directory entries and hashes whole files — on a schedule a peer controls.
///
/// ⚠ So the search comes back as [`Self::relink`] instead, to be run with **no
/// lock held** and written back with [`Session::apply_relink`]. ⛔ `Relinkable`
/// is `#[must_use]`, so a caller that drops it fails the build rather than
/// quietly leaving a collaborator's sample unmatched.
#[derive(Debug, Default)]
pub struct Admission {
    /// The operation, once it was applied. ⚠ `None` means **superseded**, which
    /// is ordinary room traffic and not a failure.
    pub operation: Option<Operation>,
    /// ⛔ The disk work this admission created. Empty unless the operation
    /// carried an `AudioSource`.
    pub relink: Relinkable,
}

impl Admission {
    /// Something newer had already written to every target. Nothing to search.
    #[must_use]
    pub fn superseded() -> Self {
        Self::default()
    }
}

/// ⛔ **What [`Session::clip_revision`] read, and where in the log it stopped.**
struct RevisionMemo {
    /// The session's [`Session::generation`] then: a project replaced since is
    /// read again from the start.
    generation: u64,
    /// The project's id then.
    project: wavelyne_project::id::ProjectId,
    /// How many operations the log held.
    read: usize,
    /// The newest of them, by id — ⚠ a later frame merged into it keeps the id.
    newest: Option<wavelyne_project::id::OpId>,
    /// The revision they named.
    revision: String,
}

/// Everything about the open project that the application owns.
pub struct Session {
    author: AuthorId,
    project: Project,
    /// ⛔⛔ **WHAT THIS MACHINE HAS HANDED TO WHOM** — TASK-112, FR-C10.
    ///
    /// ⚠ **Here rather than in `Sync`** because a grant is a decision this
    /// producer made, not something learned from traffic — and because
    /// `set_sharing` has to clear it in the same place it clears `sync` and
    /// `outbox`, or a stale grant locks the owner out of their own project after
    /// everybody has left.
    grants: Grants,
    // ⛔⛔ **NO `battle` FIELD ANY MORE** — CRB5, RC review of 2026-09-24. ▶ A
    // battle kept here existed only on the machine that pressed Start: peers'
    // clips landed everywhere else, and every machine built its own turn order.
    // It is project state now — `wavelyne_project::kumite::Arena`, written by
    // an operation — so it reaches every machine the way a fader move does.
    history: History,
    journal: Option<Journal>,
    path: Option<PathBuf>,
    /// ⛔ Keys from the file this build did not understand — FR-010. They are
    /// carried through every save.
    unknown_keys: serde_json::Map<String, serde_json::Value>,
    /// ⛔ **Every chunk of the file besides the manifest, byte for byte** —
    /// CRPA20. ⚠ A chunk a newer Wavelyne wrote used to be gone after one save
    /// here; FR-010 is about chunks as much as keys. Empty for a peer's
    /// snapshot, which carries none.
    chunks: Vec<KeptChunk>,
    /// Where the log stood when the project was last written to disk, if it
    /// ever was.
    ///
    /// ⚠ **Dirtiness is derived rather than flagged.** A boolean somebody has to
    /// remember to set is a boolean that is wrong after the one code path that
    /// forgot; the log's own mark cannot disagree with the log.
    ///
    /// ⛔⛔ **A MARK, NOT A LENGTH** — CRPA15. ▶ A drag coalesces into the last
    /// operation IN PLACE, so the length does not move: a fader dragged after a
    /// save left no unsaved marker, and quitting lost it. `LogMark` moves on a
    /// merge too.
    ///
    /// ⚠ **`None` means "no file on disk corresponds to this log"** — a recovered
    /// session, before it is saved.
    saved_mark: Option<LogMark>,
    read_only: bool,
    /// ⛔⛔ **WHAT THIS MACHINE HAS SEEN PER TARGET** — TASK-106's
    /// last-writer-wins table. ⚠ Fed by local commits as well as by peers; see
    /// `Sync::wrote` for why a table of only inbound writes gets it wrong.
    sync: Sync,
    /// ⛔ **Operations waiting to go out to the room.**
    ///
    /// ⚠ **Only filled while [`Self::sharing`] is set.** A producer working
    /// alone commits thousands of operations in a session and none of them has
    /// anywhere to go; a queue that filled regardless would be a slow leak for
    /// the overwhelming majority of use. ▶ It is also bounded — see
    /// [`MAX_OUTBOX`].
    outbox: Vec<String>,
    /// ⛔ **How many of the oldest queued operations the bound may not drop** —
    /// #6, sync/session review of 2026-09-25. See [`Self::undo_to`].
    outbox_pinned: usize,
    /// ⛔ What the last adopted project needed, and what was found on this
    /// machine — TASK-106B. See [`Self::needed`].
    needed: std::collections::BTreeMap<AudioSourceId, crate::relink::Found>,
    /// ⛔ **Where this machine may look for a sample** — TASK-106B.
    ///
    /// ⚠ **Held rather than read**, so the search uses the same live library the
    /// browser does (including the folders Wavelyne ships) instead of its own fresh
    /// read of the stored document, which knew nothing about them.
    library: Vec<PathBuf>,
    /// Whether a room is open. See [`Self::outbox`].
    sharing: bool,
    recent: RecentProjects,
    journal_dir: Option<PathBuf>,
    /// The path the producer most recently chose, through a picker or a recent
    /// row — whether or not opening it worked.
    ///
    /// ⛔ **This is what makes a path from the webview trustworthy.** A page can
    /// hand any string to a command; it cannot make the producer pick a file.
    /// A path is accepted only if it is this one, the open project's, or a row
    /// in the recent list. ⚠ It survives a **failed** open on purpose: a file
    /// from a newer Wavelyne is refused, and *Open read-only* is the follow-up on
    /// exactly that path.
    offered: Option<PathBuf>,
    /// ⛔⛔ **WHICH ANSWER THE SEAM IS GIVING** — IT1, RC review of 2026-09-24.
    ///
    /// ▶ `SeamState.serial` was a counter bumped by `main.rs`'s `commit` and by
    /// nothing else — so the answer to an undo, a redo, an open, a save, a
    /// recovery, a peer's edit or an adopted project carried the SAME serial the
    /// window already held, and `seam.ts`'s ordering guard threw it away. Undo
    /// changed the project and the screen stayed where it was.
    ///
    /// ⛔ **So it lives here, and moves wherever the session changes** — every
    /// mutating method below calls [`Self::moved`]. ⚠ It survives *New Project*
    /// ([`Self::start_over`]), because a window's guard compares against the
    /// last serial it took, and a count that fell back to zero would drop every
    /// answer after it.
    serial: u64,
    /// ⛔⛔ **HOW MANY TIMES THIS SESSION'S PROJECT HAS BEEN REPLACED** — final
    /// review of 2026-09-25 (B #13, for F3). See [`Self::generation`].
    generation: u64,
    /// ⛔ **The clip revision as last read off the log** — see
    /// [`Self::clip_revision`]. ⚠ Behind a lock because it is read through
    /// `&self`, by the seam, for every answer.
    clip_revision: std::sync::Mutex<Option<RevisionMemo>>,
    /// ⛔⛔ **HOW MANY TIMES A SAMPLE HAS BEEN POINTED AT A FILE ON THIS
    /// MACHINE** — `/code-review`, Phase M2 (A2-5). See [`Self::relinked`].
    ///
    /// ⚠ The one change to what a clip draws that the log never sees, so
    /// [`Self::clip_revision`] carries it beside the log's answer. ⚠ Never
    /// reset, as the serial is not: a count that fell back could name a
    /// revision a window already holds.
    relinks: u64,
    /// ⛔ **The recovery on offer and not yet answered** — CRPA1. See
    /// [`ProjectSummary::recovery`]. ⚠ While it stands, a save must not throw
    /// this project's journal away: it holds the work being offered.
    offer: Option<RecoveryOffer>,
    /// ⛔ What the last open repaired, as one sentence — CRPA14.
    repaired: Option<String>,
    /// ⛔⛔ **THE JOURNAL OF A PROJECT THAT ARRIVED FROM A ROOM** — #5,
    /// sync/session review of 2026-09-25.
    ///
    /// ▶ A journal is named for the project id, and collaborators share one
    /// `.wavelyne` — so a guest's copy of the host's project carried the id of
    /// a project this producer may have crashed in, and adopting it deleted that
    /// crash's journal (`Journal::begin`) before anybody had been asked.
    /// ⛔ A room's copy journals under a name of its own, new for every
    /// adoption, so it never opens, appends to or deletes a journal that belongs
    /// to a file. ⚠ It starts with a snapshot — see [`Self::journal_append`] —
    /// so a crash in the room is offered back the way an unsaved session's is.
    room_journal: Option<PathBuf>,
    /// ⛔ **The journals this launch chose to leave behind** — #17. See
    /// [`Self::start_over`].
    passed_over: Vec<PathBuf>,
    /// ⛔ **This is a lesson's scratch project** — see [`Self::scratch`].
    lesson: Option<LessonOpen>,
    /// ⛔ **A lesson's scratch: the file of the project it parked**, which it
    /// is never saved over ([`Self::save_as`]). `None` for every other session.
    parked_file: Option<PathBuf>,
}

impl SessionError {
    /// ⛔⛔ **DOES THIS COST THE PEER A STRIKE?**
    ///
    /// ▶ Only a malformed or forged message does — see
    /// [`wavelyne_project::sync::SyncError::is_hostile`]. ⚠ Everything else is this
    /// machine saying no, and three of those must not disconnect somebody who is
    /// behaving perfectly.
    /// ⚠ **Exhaustive, with no `_` arm.** ▶ It had one, and the comment at the
    /// call site claimed otherwise — so the next variant added here would have
    /// defaulted to *no strike* silently, which is the failure this function
    /// exists to make impossible.
    #[must_use]
    pub const fn is_hostile(&self) -> bool {
        match self {
            Self::Sync(error) => error.is_hostile(),
            // ⛔ **A snapshot is a strike.** ▶ It is the largest thing a peer can
            // put in front of this machine's parser, and only the peer who minted
            // the room code sends one at all.
            Self::Snapshot(_) => true,
            // ⛔ **And so is one that is simply too big.** ⚠ A peer cannot reach
            // this by accident: `relay.ts` refuses the same size before it spends
            // the bandwidth, so bytes arriving here past the bound came from
            // something that is not this build's page.
            Self::SnapshotTooLarge { .. } => true,
            // ⛔ **A take is a strike**: it carries audio and asserts *"I recorded
            // this"*. ⚠ Except the ones that are **this machine's own state
            // saying no**, which are nobody's fault — see [`TakeError::is_local`].
            Self::Take(error) => !error.is_local(),
            // ✅ This machine's own model, its own state, or its own permission —
            // never the sender's doing.
            Self::Apply(_)
            | Self::ReadOnly
            | Self::HandedOver { .. }
            | Self::NotYourBars
            | Self::Unplaceable
            | Self::Battle(_)
            | Self::TooManyEdits { .. } => false,
        }
    }
}

impl Session {
    /// A new, unsaved session opened from a template.
    #[must_use]
    pub fn new(
        author: AuthorId,
        template: &Template,
        now: i64,
        journal_dir: Option<PathBuf>,
    ) -> Self {
        let mut session = Self::unoffered(author, template, now, journal_dir, Vec::new());
        // ⛔ An unsaved session that crashed is offered to a launch that has
        // not started work of its own — see [`Self::pending_orphan`].
        session.offer = session.compute_offer();
        session
    }

    /// ⚠ A new session whose recovery offer has not been measured yet — what
    /// [`Self::new`] and [`Self::start_over`] both build, each measuring it once.
    fn unoffered(
        author: AuthorId,
        template: &Template,
        now: i64,
        journal_dir: Option<PathBuf>,
        passed_over: Vec<PathBuf>,
    ) -> Self {
        let project = template.open(author, now);
        let history = History::from_log(project.log().operations());
        let saved_mark = project.log().mark();
        let mut session = Self {
            author,
            project,
            history,
            journal: None,
            path: None,
            unknown_keys: serde_json::Map::new(),
            chunks: Vec::new(),
            // ⚠ A brand-new project is NOT dirty. The tracks a template opened
            // are not work the producer would be upset to lose, and prompting
            // to save an untouched *New Project* on quit is the behaviour every
            // DAW gets complaints about.
            saved_mark: Some(saved_mark),
            read_only: false,
            sync: Sync::new(),
            grants: Grants::default(),
            outbox: Vec::new(),
            outbox_pinned: 0,
            needed: std::collections::BTreeMap::new(),
            library: Vec::new(),
            sharing: false,
            recent: RecentProjects::new(),
            journal_dir,
            offered: None,
            serial: 0,
            generation: 0,
            clip_revision: std::sync::Mutex::new(None),
            relinks: 0,
            offer: None,
            repaired: None,
            room_journal: None,
            passed_over,
            lesson: None,
            parked_file: None,
        };
        session.attach_journal();
        session
    }

    /// ⛔⛔ **A LESSON'S SCRATCH PROJECT, BESIDE THIS ONE** — TASK-401 (FR-112,
    /// owner 2026-11-04: *the producer's project is parked, and swapped
    /// back*).
    ///
    /// An empty project of the lesson's own, to be put where this one is while
    /// this one is parked, untouched (`score::lessons`). ⛔ **No journal and no
    /// path**: nothing a lesson does is journalled, offered back after a crash,
    /// or saved over the producer's file. ⚠ It carries what belongs to the
    /// machine (the recent list, the sample library) and the seam's counters,
    /// moved on, so every window takes it as the project that is open.
    #[must_use]
    pub fn scratch(&self, now: i64, lesson: LessonOpen) -> Self {
        let template = Template {
            name: "Lesson".to_owned(),
            tracks: Vec::new(),
            ..Template::factory()
        };
        let mut scratch = Self::unoffered(self.author, &template, now, None, Vec::new());
        scratch.recent = self.recent.clone();
        scratch.library = self.library.clone();
        scratch.serial = self.serial;
        scratch.generation = self.generation;
        scratch.relinks = self.relinks;
        scratch.lesson = Some(lesson);
        // ⛔ 425.2: the file the parked project lives in, which the lesson's is
        // never saved over (`save_as`).
        scratch.parked_file.clone_from(&self.path);
        scratch.moved();
        scratch.replaced();
        scratch
    }

    /// ⛔ **Back in the window after `other`** (a lesson's scratch): the seam's
    /// counters moved on past `other`'s, so every window re-reads this project
    /// — and ⚠ nothing else touched: its project, its undo history, its unsaved
    /// changes and its journal are as they were parked.
    ///
    /// ⛔⛔ **But the recent list comes back with it** — 425.2's `/code-review`.
    /// ▶ It is the machine's, not the project's: [`Self::scratch`] carried it in,
    /// and the window's recent-list commands (a row removed, the list cleared,
    /// a lesson saved somewhere) changed the scratch's copy — then the parked
    /// copy came back over it, and the next save wrote it to disk again.
    pub fn carry_on_from(&mut self, other: &Self) {
        self.serial = self.serial.max(other.serial);
        self.generation = self.generation.max(other.generation);
        self.relinks = self.relinks.max(other.relinks);
        self.recent.clone_from(&other.recent);
        self.moved();
        self.replaced();
    }

    /// ⛔ **Whether a room is open** — a lesson waits while one is.
    #[must_use]
    pub const fn sharing(&self) -> bool {
        self.sharing
    }

    /// ⛔ **This is a lesson's scratch project**: what it parked.
    #[must_use]
    pub const fn lesson(&self) -> Option<&LessonOpen> {
        self.lesson.as_ref()
    }

    /// ⛔⛔ **FILE ▸ NEW, WITHOUT LOSING THE SEAM'S PLACE IN LINE** — IT1.
    ///
    /// ▶ `project_new` used to assign a whole fresh [`Session`] over this one,
    /// which put [`Self::serial`] back to zero — below what every window had
    /// already taken, so every answer after a New Project was dropped as stale.
    /// ⚠ The same fresh session, carrying the three things that belong to the
    /// machine rather than to the song: the recent list, the sample library and
    /// the serial (moved on, because the project changed).
    ///
    /// ⛔⛔ **AND NOT AN OFFER OF THE SESSION JUST LEFT** — #17, sync/session
    /// review of 2026-09-25. ▶ A never-saved session's journal carries its own
    /// snapshot, which is exactly what makes it an orphan — so the fresh session
    /// found it at once and offered to "recover" the work the producer had just
    /// chosen to leave. ⚠ It is passed over for the rest of this launch, never
    /// deleted: a later launch finds it where a quit without saving leaves it.
    pub fn start_over(&mut self, template: &Template, now: i64) {
        let mut passed_over = std::mem::take(&mut self.passed_over);
        // ⚠ The handle goes first — its buffer reaches the disk as it drops,
        // and on Windows an open handle keeps the file from `sweep_empty`.
        if let Some(left) = self.journal.take() {
            passed_over.push(left.path().to_path_buf());
        }
        let mut fresh = Self::unoffered(
            self.author,
            template,
            now,
            self.journal_dir.clone(),
            passed_over,
        );
        fresh.offer = fresh.compute_offer();
        fresh.recent = std::mem::take(&mut self.recent);
        fresh.library = std::mem::take(&mut self.library);
        fresh.serial = self.serial;
        fresh.generation = self.generation;
        // ⚠ Never reset, as the serial is not — see the field's note.
        fresh.relinks = self.relinks;
        *self = fresh;
        self.moved();
        self.replaced();
    }

    /// ⛔ **The seam's serial** — see [`Self::serial`]'s field note.
    #[must_use]
    pub const fn serial(&self) -> u64 {
        self.serial
    }

    /// ⛔⛔ **HOW MANY TIMES THIS SESSION'S PROJECT HAS BEEN REPLACED** — New,
    /// Open, Open read-only, a room's snapshot adopted, a recovery accepted.
    ///
    /// ⚠ An edit never moves it, a peer's edit included — that is what
    /// [`Self::serial`] counts. ▶ The project's id alone cannot say "this is
    /// still the project that was open": a room's snapshot of the same file,
    /// and a recovery, both keep it.
    #[must_use]
    pub const fn generation(&self) -> u64 {
        self.generation
    }

    /// ⛔ The project was replaced wholesale — see [`Self::generation`].
    fn replaced(&mut self) {
        self.generation = self.generation.wrapping_add(1);
    }

    /// ⛔ **Something every window draws has changed.** The one line every
    /// mutating method ends with — see the field note on `serial`.
    fn moved(&mut self) {
        self.serial = self.serial.wrapping_add(1);
    }

    /// ⛔ **A sample was pointed at a file on this machine** — A2-5, the
    /// relink [`Self::clip_revision`] cannot read off the log. ⚠ Called by the
    /// two doors that call `relink_audio`, [`Self::apply_relink`] and
    /// [`Self::take_landed`], and by nothing else.
    fn relinked(&mut self) {
        self.relinks = self.relinks.wrapping_add(1);
    }

    /// The person at this machine.
    #[must_use]
    pub const fn author(&self) -> AuthorId {
        self.author
    }

    /// The project, for reading.
    #[must_use]
    pub const fn project(&self) -> &Project {
        &self.project
    }

    /// ⛔⛔ **THE CLIP REVISION, WITHOUT WALKING THE LOG FOR EVERY ANSWER** —
    /// M2's `/simplify`, 2026-10-30. See [`crate::arrangement::clip_revision`].
    ///
    /// ▶ The seam builds the arrangement's view for every answer — a fader
    /// drag's every frame — and the revision walked the log back from the
    /// newest operation to the last one that touched a clip: after a long
    /// mixdown, twenty thousand operations per frame. ⛔ **The last answer is
    /// kept, and only what came after it is read**: the log only ever grows at
    /// its end, and changes in place only its newest operation (a later frame
    /// of a drag, merged — the same id, a newer stamp). So the operations
    /// before the one that was newest are as they were, and the walk starts
    /// from that one.
    ///
    /// ⚠ **Not a counter some door bumps** — the shape `clip_revision`'s own
    /// note refuses. It is a cache of the log's answer, checked against the log
    /// every time: a project replaced wholesale moves [`Self::generation`] and
    /// its id, and an operation that is not where the kept one was found reads
    /// the whole log again. `the_clip_revision_follows_the_clips` holds it to
    /// the walk at every door.
    ///
    /// ⛔⛔ **And the relinks, which the log never sees** — `/code-review`,
    /// Phase M2 (A2-5). ▶ A peer's sample is found on this machine AFTER the
    /// operation that brought it is admitted (`sync_admit` searches with the
    /// lock given back, then [`Self::apply_relink`] writes the answer under a
    /// second one), and `relink_audio` is no operation. So the revision a
    /// window took between the two locks was the one it would be shown again,
    /// and the clip stayed drawn as missing. ⚠ The count is the one part of
    /// the answer that IS bumped by a door — there are exactly two, both in
    /// this file ([`Self::relinked`]) — and it is added beside the log's
    /// answer, never into the cache, so the walk stays the walk.
    #[must_use]
    pub fn clip_revision(&self) -> String {
        let operations = self.project.log().operations();
        // ⚠ A poisoned lock is only a cache that is gone: read it again.
        let mut kept = self
            .clip_revision
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let from = kept.as_ref().and_then(|memo| {
            let current = memo.generation == self.generation
                && memo.project == self.project.id()
                && memo.read <= operations.len();
            if !current {
                return None;
            }
            match memo.read.checked_sub(1) {
                // ⚠ Nothing had been read: everything is new.
                None => Some((0, memo.revision.clone())),
                Some(last) => (operations.get(last).map(|operation| operation.id) == memo.newest)
                    .then(|| (last, memo.revision.clone())),
            }
        });
        let revision = match from {
            Some((start, held)) => {
                crate::arrangement::newest_clip_edit(&operations[start..]).unwrap_or(held)
            }
            None => crate::arrangement::clip_revision(&self.project),
        };
        *kept = Some(RevisionMemo {
            generation: self.generation,
            project: self.project.id(),
            read: operations.len(),
            newest: operations.last().map(|operation| operation.id),
            revision: revision.clone(),
        });
        // ⚠ Unchanged until a sample is first relinked, so the answer is the
        // log's own for a session that never relinks.
        if self.relinks == 0 {
            revision
        } else {
            format!("{revision}+{}", self.relinks)
        }
    }

    /// ⛔ **The arrangement's view, with [`Self::clip_revision`]** — what the
    /// seam answers every command with.
    #[must_use]
    pub fn arrangement_view(&self) -> crate::arrangement::ArrangementView {
        crate::arrangement::view_at(&self.project, self.clip_revision())
    }

    /// Where it is saved, if it is.
    #[must_use]
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Whether there are changes the file on disk does not have.
    #[must_use]
    pub fn dirty(&self) -> bool {
        self.saved_mark != Some(self.project.log().mark())
    }

    /// ⛔ **The one place that decides whether this session may be changed.**
    ///
    /// ⚠ It used to be a hand-written `if self.read_only { … }` at each mutating
    /// entry point — and one of them, `accept_recovery`, had been added without
    /// it. `project.rs`'s own header argues that "every mutation is an
    /// `Operation`" had to be *structural, not remembered*; the same argument
    /// applies one layer up.
    fn editable(&mut self) -> Result<&mut Project, SessionError> {
        if self.read_only {
            return Err(SessionError::ReadOnly);
        }
        Ok(&mut self.project)
    }

    /// Whether this session may be changed at all.
    #[must_use]
    pub const fn may_edit(&self) -> bool {
        !self.read_only
    }

    /// The recent-projects list.
    #[must_use]
    pub const fn recent(&self) -> &RecentProjects {
        &self.recent
    }

    /// Replaces the recent-projects list — after it has been read from disk.
    pub fn set_recent(&mut self, recent: RecentProjects) {
        self.recent = recent;
    }

    /// Records that the producer chose this path — from a picker, or a row.
    ///
    /// ⛔ See [`Self::offered`]. This is the only thing that makes a later path
    /// from the webview acceptable.
    pub fn remember_offer(&mut self, path: &Path) {
        self.offered = Some(path.to_path_buf());
    }

    /// ⛔ **Whether Wavelyne already has a record of this path.**
    ///
    /// The open project's, the one the producer just chose, or a row in the
    /// recent list. ⚠ Anything else has to come through the native picker —
    /// a page can pass any string, but it cannot pick a file for somebody.
    #[must_use]
    pub fn knows(&self, path: &Path) -> bool {
        if self.path.as_deref() == Some(path) || self.offered.as_deref() == Some(path) {
            return true;
        }
        let text = path.to_string_lossy();
        self.recent.entries.iter().any(|entry| entry.path == text)
    }

    /// What the front end is told.
    #[must_use]
    pub fn summary(&self) -> ProjectSummary {
        ProjectSummary {
            name: self.project.name().to_owned(),
            path: self.path.as_ref().map(|p| p.to_string_lossy().into_owned()),
            dirty: self.dirty(),
            read_only: self.read_only,
            track_count: self.project.track_count() as u32,
            clip_count: self.project.clip_count() as u32,
            pattern_count: self.project.midi_sources().count() as u32,
            // ⛔ **`may_edit` as well as the stack**, or the File menu enables
            // Undo on a read-only project and the press does nothing at all.
            can_undo: self.may_edit() && self.history.can_undo(self.author),
            can_redo: self.may_edit() && self.history.can_redo(self.author),
            undo_label_key: self
                .history
                .peek_undo(self.author)
                .map(|op| op.kind.label_key().to_owned()),
            redo_label_key: self
                .history
                .peek_redo(self.author)
                .map(|op| op.kind.label_key().to_owned()),
            operations: self.project.log().len() as u32,
            flush_interval_ms: journal::FLUSH_INTERVAL_MS,
            recovery: self.offer.clone(),
            repaired: self.repaired.clone(),
            lesson: self.lesson.clone(),
        }
    }

    /// ⛔ **The one way an edit reaches the project from the application.**
    ///
    /// Commits the gesture, records it in the history index, and appends it to
    /// the journal — in that order, because the journal must never hold an
    /// operation the project refused.
    pub fn commit(
        &mut self,
        gesture: (OpKind, Vec<Edit>),
        now: i64,
    ) -> Result<Option<Operation>, SessionError> {
        self.commit_landing(gesture, now, None)
    }

    /// ⛔⛔ **A TAKE LANDING AT STOP** — R2, the M4 code review (398.2,
    /// 2026-11-02): [`Self::commit`], with `track` — where the take lands —
    /// passed its lock when it is `pressed_on`, the track Record was pressed
    /// on.
    ///
    /// ▶ Record is refused at the press on a locked track
    /// (`mixer::record_refusal`), so a take that began on `pressed_on` began
    /// unlocked. ⚠ A lock that arrived mid-take — the track's header, its
    /// strip, the sheet tray's chip, or a peer's — refused the whole take at
    /// Stop: the performance reached the disk and never the arrangement. ✅ It
    /// lands (`Project::commit_take`), and the lock holds from then on. ⚠
    /// Every other track's lock is still asked, and a take whose armed track
    /// at Stop is not the one Record was pressed on is asked that track's
    /// lock like any edit.
    pub fn commit_take(
        &mut self,
        gesture: (OpKind, Vec<Edit>),
        now: i64,
        track: TrackId,
        pressed_on: Option<TrackId>,
    ) -> Result<Option<Operation>, SessionError> {
        self.commit_landing(gesture, now, (pressed_on == Some(track)).then_some(track))
    }

    /// The body of [`Self::commit`] and [`Self::commit_take`]. ⚠ `take_on`
    /// is the track a take lands on past its lock, if one does (R2).
    fn commit_landing(
        &mut self,
        gesture: (OpKind, Vec<Edit>),
        now: i64,
        take_on: Option<TrackId>,
    ) -> Result<Option<Operation>, SessionError> {
        // ⛔⛔ **§ F-02's HARDEST SENTENCE, AND IT IS ENFORCED HERE.**
        //
        // ▶ *"While held, they are the **only** writer for that scope"* —
        // **including the owner, who sees their own edits refused.** ⚠ A grant
        // that bound everybody except the person who gave it would not be a
        // handover; it would be a suggestion.
        //
        // ⚠ **Before `editable()?.commit`**, so nothing reaches the log, the
        // journal or the outbox — a refusal after the fact would have to be
        // undone, and undo is the thing this feature is most careful about.
        self.refuse_if_handed_over(&gesture.1)?;
        // ⛔ And a battle's bars, for the same reason — CRB5.
        self.refuse_if_not_my_bars(&gesture.1)?;
        // ⛔ **And a gesture the room could never be sent** — final review of
        // F1, 2026-09-25. ▶ `Sync::publish` refuses an operation that writes
        // one place twice (a peer's `admit` counts it as a strike), and `share`
        // cannot report that — so it applied here and reached nobody, and the
        // room split in silence. The bulk MIDI-to-audio bounce did exactly that
        // for two clips one pattern plays. ⚠ Refused only in a room: alone, the
        // edits apply in order and nothing else needs to hear them.
        if self.sharing && wavelyne_project::sync::writes_a_place_twice(&gesture.1) {
            return Err(SessionError::Sync(SyncError::DuplicateTarget));
        }
        // ⛔ R6A-5: and one of more edits than `Sync::publish` sends.
        //
        // ⛔ R7-3, the closeout's seventh review round: **unless it changes
        // nothing**, which `commit_sending` records nowhere and sends to
        // nobody — 1,100 notes set to the velocity they had were refused with
        // "do it in smaller parts". ⚠ Asked by the project's own rule for that
        // `Ok(None)` (`Project::would_change_nothing`), so the two cannot
        // disagree, and answered by `commit_sending` itself. ⚠ Only past the
        // bound in a room: it reads every value the step names.
        let too_big = self.sharing && gesture.1.len() > MAX_EDITS;
        if !(too_big && self.project.would_change_nothing(&gesture.1)) {
            self.refuse_if_too_big_for_the_room(gesture.1.len())?;
        }
        // ⛔⛔ F1, final review of 2026-09-25: the history and the journal take
        // what the log recorded — for a drag, the whole drag — and the room
        // only what this frame changed. See `wavelyne_project::project::Committed`.
        let project = self.editable()?;
        let committed = match take_on {
            Some(track) => project.commit_take(gesture, now, track)?,
            None => project.commit_sending(gesture, now)?,
        };
        if let Some(committed) = &committed {
            self.landed(committed.recorded(), Some(committed.sent()));
        }
        Ok(committed.map(Committed::into_recorded))
    }

    /// ⛔⛔ **COMMIT SOMETHING NOBODY DID** — IT3, a hosted plugin's state
    /// captured at save.
    ///
    /// ▶ The capture is scaffolding the application writes on the producer's
    /// behalf — the same kind of thing a template's tracks are, which
    /// `Template::open` commits as [`AuthorId::nil`]. Committed as the producer,
    /// every Save left an *Undo* they never made: pressing it put the plugin's
    /// old state back into the project while the plugin kept the new one, and
    /// the capture cleared their redo stack on its way in.
    ///
    /// ⚠ **In the log and the journal**, so Session Rewind sees it and a
    /// recovery replays it; **in nobody's undo stack**, because undo is per
    /// author and nil is nobody; and ⛔ **never broadcast** — a plugin's state
    /// belongs to THIS machine's instance of it, and a peer has its own or none.
    ///
    /// ⛔ The same two refusals as [`Self::commit`], and for the same reasons:
    /// a read-only session, and a track handed to a peer.
    ///
    /// ⛔⛔ **A PLUGIN'S STATE NO LONGER COMES THROUGH HERE** — H1, review item
    /// 3: as an operation it was a whole-track copy in the log per save. See
    /// [`Self::keep_plugin_states`].
    pub fn commit_unattributed(
        &mut self,
        gesture: (OpKind, Vec<Edit>),
        now: i64,
    ) -> Result<Option<Operation>, SessionError> {
        self.refuse_if_handed_over(&gesture.1)?;
        let applied = self.editable()?.commit_as(AuthorId::nil(), gesture, now)?;
        if let Some(operation) = &applied {
            // ⚠ Two of `landed`'s three lines — see there. `share` is the one
            // left out, on purpose.
            self.history.observe(operation);
            self.journal_append(operation);
            self.moved();
        }
        Ok(applied)
    }

    /// ⛔⛔ **WHAT THE LOADED PLUGINS REPORTED AS THEIR STATE — KEPT IN THE
    /// PROJECT, AND NOWHERE ELSE** — H1, review item 3 (2026-09-25).
    ///
    /// ▶ Each capture used to be a commit: a WHOLE-TRACK copy, before and after,
    /// every device's state in both as a JSON array of numbers, in the log for
    /// good, in RAM twice (the log and the history) and in the journal under
    /// this lock. Three 5 MB plugins cost about 320 MB per save, and the file
    /// eventually passed `MAX_FILE_BYTES` and could not be opened again.
    ///
    /// ⛔ **Now it is the snapshot's alone** — `Project::keep_device_state`. Not
    /// in the log (nothing to rewind, nothing to replay), not in the history
    /// (nobody's undo step), not in the outbox (a plugin's state belongs to THIS
    /// machine's instance of it), not in the journal (Save writes the file and
    /// then starts the journal again). ⚠ And it does not make the project
    /// dirty: it is a report from the plugins, not an edit.
    ///
    /// ⚠ **Not refused for a read-only session or a handed-over track**, unlike
    /// a commit: no operation is made, so there is nothing to protect — a
    /// read-only project is never written, and a track a peer is editing still
    /// runs THIS machine's plugins.
    ///
    /// ⛔ F3-3: each state names the plugin it was captured from, and lands
    /// only on a device of that plugin (`Project::keep_device_state`).
    ///
    /// Answers how many states changed.
    pub fn keep_plugin_states(
        &mut self,
        captured: Vec<(
            wavelyne_project::TrackId,
            wavelyne_project::id::DeviceId,
            wavelyne_project::track::DeviceKind,
            Vec<u8>,
        )>,
    ) -> usize {
        let mut kept = 0;
        for (track, device, from, state) in captured {
            match self.project.keep_device_state(track, device, &from, state) {
                Ok(true) => kept += 1,
                Ok(false) => {}
                Err(error) => eprintln!("[host] {device}: its state was not kept: {error}"),
            }
        }
        kept
    }

    /// ⛔⛔ **THE DELAY A LOADED PLUGIN REPORTED — KEPT IN THE PROJECT, AND
    /// NOWHERE ELSE** — H1, review item 5.
    ///
    /// ▶ The write-back was a producer-owned, broadcast, whole-track commit on
    /// every load: dirty the moment a project opened, an undo step nobody made,
    /// and in a room a whole-track op that wiped everybody's stored states on
    /// that track. ⚠ And refused on a read-only project or a handed-over track —
    /// which cut the load short, so the plugin never reached the plan.
    ///
    /// ⚠ Moves the seam's serial when it changes, because the compensation the
    /// mixer shows moves with it. Answers whether it changed.
    pub fn keep_device_latency(
        &mut self,
        track: wavelyne_project::TrackId,
        device: wavelyne_project::id::DeviceId,
        samples: u32,
    ) -> bool {
        let changed = self.project.keep_device_latency(track, device, samples);
        if changed {
            self.moved();
        }
        changed
    }

    /// ⛔ **Refuses a local gesture that reaches into a track this machine has
    /// handed away.**
    ///
    /// ⚠ Built as a bare `Operation` rather than reusing `Grants::verdict`'s
    /// caller shape, because at this point there is no operation yet — the
    /// gesture has not been minted, and minting one to ask permission would put
    /// a Lamport stamp on something that may never happen.
    fn refuse_if_handed_over(&self, edits: &[Edit]) -> Result<(), SessionError> {
        for edit in edits {
            // ⛔⛔ **EVERY TRACK THE EDIT TOUCHES, NOT ONLY THE ONE IT LEAVES** —
            // CRPA7, RC review of 2026-09-24. ▶ `track_of_edit` takes a target,
            // so a clip dragged INTO a track this producer had handed away was
            // scoped by the track it came from and landed in the holder's scope.
            for track in self.grants.tracks_of_edit(edit, &self.project) {
                // ⛔⛔ **ANY live grant on this track locks this machine out**, and
                // there is no holder comparison to make: a grant's holder is a
                // `PeerId`, this producer is not a peer of their own room, and
                // the panel only ever offers somebody else. ▶ § F-02's *"the
                // only writer for that scope, including the owner, who sees
                // their own edits refused."*
                if self.grants.holder_of(track).is_some() {
                    return Err(SessionError::HandedOver { track });
                }
            }
        }
        Ok(())
    }

    /// ⛔⛔ **REFUSES A LOCAL CLIP GESTURE IN SOMEBODY ELSE'S BARS** — CRB5.
    ///
    /// ▶ Asked of the synced [`Arena`] with this producer's own author — the
    /// question every other machine's `Sync::admit` asks of the operation this
    /// would become. ⚠ Only while a room is open: a battle means nothing without
    /// the room whose producers it seats, and an arena left in a project after
    /// everybody went home must not lock its owner out of their own bars.
    fn refuse_if_not_my_bars(&self, edits: &[Edit]) -> Result<(), SessionError> {
        if !self.sharing {
            return Ok(());
        }
        let Some(arena) = self.project.battle() else {
            return Ok(());
        };
        match arena.verdict_for(self.author, edits, &self.project) {
            TurnVerdict::Free | TurnVerdict::Yours => Ok(()),
            TurnVerdict::NotYourBars => Err(SessionError::NotYourBars),
            TurnVerdict::Unplaceable => Err(SessionError::Unplaceable),
        }
    }

    /// ⛔⛔ **REFUSES, IN A ROOM, A STEP OF MORE EDITS THAN THE ROOM IS SENT** —
    /// R6A-5, M3's closeout round six. See [`SessionError::TooManyEdits`]. ⚠
    /// Asked before anything commits — a gesture, or what an undo or a redo
    /// would publish — so the log, the journal, the history and the outbox are
    /// left as they were.
    fn refuse_if_too_big_for_the_room(&self, edits: usize) -> Result<(), SessionError> {
        if self.sharing && edits > MAX_EDITS {
            return Err(SessionError::TooManyEdits {
                edits,
                limit: MAX_EDITS,
            });
        }
        Ok(())
    }

    /// ⛔ **Hand a track to a peer.** ⚠ Only this machine's own grants bind it —
    /// see `wavelyne_project::takeover`.
    ///
    /// ⛔ **The holder is a channel.** ▶ It needs no binding and no prior
    /// operation from them, so a peer who has joined and not yet written can be
    /// handed a track — which is the ordinary case, not an edge one.
    pub fn grant(&mut self, track: TrackId, holder: PeerId) {
        self.grants.give(track, holder);
    }

    /// ⛔⛔ **BEGIN A BATTLE — AS AN OPERATION THE WHOLE ROOM RECEIVES** —
    /// TASK-114, § F-01, rebuilt for CRB5 (RC review of 2026-09-24).
    ///
    /// ▶ This used to start a `Battle` held on THIS machine only: a peer's clip
    /// in somebody else's bars was refused here and landed everywhere else, and
    /// every machine that did build a turn order built it from its own roster.
    /// ⛔ Now it commits `ops::open_battle(Arena)` like any other edit, so the
    /// turn order every machine enforces is the one this operation carries.
    ///
    /// ⚠ **`order` is channels, in turn order**, because that is what the room
    /// holds; each is resolved to the author it is bound to — `me` is this
    /// machine's own channel, and a peer's comes from its introduction or its
    /// first operation (`Sync::introduce`). ⛔ A channel nobody can vouch for is
    /// a refusal naming it, never a guess.
    ///
    /// ⚠ `bars_per_turn` is resolved to ticks **here**, once, against the metre
    /// in force at `origin` — see `wavelyne_project::kumite`'s header for why
    /// that conversion must never happen inside the predicate.
    ///
    /// # Errors
    /// [`SessionError::Battle`] when a channel has no author, or the arena
    /// could not work — no producers, no bars, no rounds, too many turns, or a
    /// producer named twice. The commit's own refusals otherwise, including
    /// `ApplyError::NotTheHost` when somebody else's battle is running.
    pub fn open_battle(
        &mut self,
        order: &[PeerId],
        me: &PeerId,
        origin: u64,
        bars_per_turn: u32,
        rounds: u32,
        now: i64,
    ) -> Result<Vec<Seat>, SessionError> {
        let channels = self.sync.channels();
        let mut authors = Vec::with_capacity(order.len());
        for peer in order {
            let author = if peer == me {
                Some(self.author)
            } else {
                channels
                    .iter()
                    .find(|(_, channel)| channel == peer)
                    .map(|(author, _)| *author)
            };
            let Some(author) = author else {
                return Err(SessionError::Battle(format!(
                    "{} has not said who they are yet, so they cannot be given a turn —                      ask them to reconnect, or start without them",
                    peer.as_str()
                )));
            };
            authors.push(author);
        }
        let ticks_per_turn = u64::from(bars_per_turn).saturating_mul(self.ticks_per_bar(origin));
        let arena = Arena {
            host: self.author,
            order: authors,
            origin,
            ticks_per_turn,
            rounds,
        };
        if !arena.is_valid() {
            return Err(SessionError::Battle(
                "a battle needs at least one producer, one bar and one round, each producer once"
                    .to_owned(),
            ));
        }
        self.commit(wavelyne_project::ops::open_battle(arena), now)?;
        Ok(self.schedule())
    }

    /// ⛔ **Over — for everybody.** ⚠ Everything written during it stays
    /// written; a battle is a permission, not a container. ⚠ Anybody may close
    /// one (S1), and the close is nobody's undo step (F1, B #2 — see
    /// `History::observe`), so it never blocks `Ctrl+Z`.
    pub fn close_battle(&mut self, now: i64) -> Result<Vec<Seat>, SessionError> {
        if self.project.battle().is_some() {
            self.commit(wavelyne_project::ops::close_battle(), now)?;
        }
        Ok(self.schedule())
    }

    /// Every window of the battle the project holds, for the ruler and the panel.
    #[must_use]
    pub fn schedule(&self) -> Vec<Seat> {
        self.project
            .battle()
            .map(Arena::schedule)
            .unwrap_or_default()
    }

    /// ⛔⛔ **A PEER SAYS WHICH AUTHOR THEY ARE** — CRB5.
    ///
    /// ▶ What lets a battle seat somebody who has joined and not yet edited.
    /// Exactly the trust of a first operation — see `Sync::introduce`.
    ///
    /// # Errors
    /// [`SessionError::Sync`], and every refusal is a strike.
    pub fn introduce(&mut self, from: &PeerId, author: AuthorId) -> Result<(), SessionError> {
        self.sync.introduce(from, author, self.author)?;
        Ok(())
    }

    /// ⛔ **How long a bar is at this point on the timeline.**
    ///
    /// ⚠ **Read once, at the start of a battle, and then frozen into the
    /// windows.** The metre can change anywhere — so this is a fact about a
    /// moment, not a constant.
    ///
    /// ⛔⛔ **THE MODEL'S OWN ANSWER, NOT A THIRD COPY** — P8, RC review of
    /// 2026-09-24. ▶ This kept its own `rfind` over the map, which read an
    /// unsorted map wrongly and answered 4/4 before the first mark while the
    /// ruler (`src/lib/bars.ts`) answered the first mark's metre — so a battle's
    /// windows were sized in a metre the ruler was not drawing.
    /// `timeline::signature_at` is the one rule, and `ticks_per_bar` its bar.
    fn ticks_per_bar(&self, at: u64) -> u64 {
        use wavelyne_project::timeline;
        timeline::ticks_per_bar(
            timeline::signature_at(at, self.project.time_sig_map()),
            self.project.ppq(),
        )
    }

    /// ⛔ **Take it back, at the current Lamport stamp.**
    ///
    /// ⚠ The stamp is what lets an operation the holder minted before they could
    /// have known about this still land — § F-02's *"in-flight operations from
    /// the holder AFTER the revoke Lamport stamp are rejected"*.
    pub fn revoke(&mut self, track: TrackId) {
        let at = self.project.log().lamport();
        self.grants.revoke(track, at);
    }

    /// ⛔⛔ **A PEER WHO HAS GONE HOLDS NOTHING** — § F-02.
    ///
    /// ⛔⛔ **KEYED ON THE CHANNEL, NOT ON AN `AuthorId`, AND THAT IS THE ONLY
    /// SHAPE THAT WORKS.** ▶ A departure is a `PeerId`: `bye`, a dead channel
    /// and three strikes all arrive with the id the transport knows, and the
    /// page has never held an `AuthorId` for anybody. ⚠ Asking the caller for
    /// one would mean inventing a second, page-side peer-to-author table beside
    /// the one `Sync` already keeps — two tables that can disagree about who
    /// holds a grant.
    ///
    /// ⛔ **Both halves, in one call, because the one that gets forgotten is
    /// always the second.** The grants go and so does the binding: peer ids are
    /// minted per session, so a kept row would let a later stranger inherit this
    /// channel's author — see `wavelyne_project::peer::Binding::forget`.
    ///
    /// ⚠ **Not conditional on the binding.** A peer can be handed a track and
    /// leave without ever writing, so there is nothing bound to look up — and
    /// that is exactly the case where a grant left live would lock this producer
    /// out of their own track for the rest of the session.
    ///
    /// ⛔⛔ **AND A PRODUCER BOUND IN THEIR PLACE GETS THEIR EDITS IN** — F1,
    /// final review of 2026-09-25 (B #4). ▶ A rejoining producer's edits were
    /// refused while their old link held their author, and never seen again:
    /// this machine kept a project the rest of the room did not. ⚠ They were
    /// kept (`Sync::forget`) and land now, in the order they were sent, through
    /// the same door as any peer's. A sample one of them names is matched at
    /// the next search, not here: this runs under the session lock.
    ///
    /// ⚠ **Answers the ones that landed** — final review of F1, 2026-09-25 —
    /// so the caller does what it does for any peer's edit that lands: finish
    /// the relink off the lock, and host a plugin one of them added.
    pub fn release_peer(&mut self, peer: &PeerId) -> Vec<Admission> {
        self.grants.release_holder(peer);
        let mut landed = Vec::new();
        if let Some((next, parked)) = self.sync.forget(peer) {
            for raw in parked {
                // ⚠ Each is judged as it would have been on arrival; a refusal
                // here is the same refusal, and there is no strike to count.
                if let Ok(admission) = self.admit(&next, &raw) {
                    if admission.operation.is_some() {
                        landed.push(admission);
                    }
                }
            }
        }
        landed
    }

    /// ⚠ Which channel each author speaks on — for the Split Sheet's labels
    /// only. See `Sync::channels`.
    #[must_use]
    pub fn channels(&self) -> Vec<(AuthorId, PeerId)> {
        self.sync.channels()
    }

    /// What is live, for the panel and the rails.
    #[must_use]
    pub fn grants(&self) -> Vec<Grant> {
        self.grants.live()
    }

    /// ⛔⛔ **AN OPERATION LANDED. THE ONE FUNNEL.**
    ///
    /// ⚠ **`commit` and `admit` put their operations in the log through here**,
    /// so history, the journal and the room are one fact rather than three
    /// lines each of them has to remember.
    ///
    /// ⚠ **`undo` and `redo` do not.** `History::undo` and `History::redo`
    /// record the new operation in the history themselves, so those two journal
    /// it and share it directly — the other two lines of this funnel, always
    /// sending the operation itself (an undo never merges).
    ///
    /// ⛔ **It was three lines each, and that is the shape this project keeps
    /// getting wrong.** `share` had to be remembered in `commit`, `undo` and
    /// `redo`, and deliberately NOT in `admit`; `commit`'s own docstring still
    /// claimed to be *"the one way an edit reaches the project"* after `admit`
    /// existed. ▶ A fourth path now has to hand its operation to this rather
    /// than remember what to call.
    ///
    /// `sent` is `None` for a peer's operation: it goes in the history and the
    /// journal like any other, and it must **not** be broadcast back. For this
    /// producer's own it is what the room is told — ⛔ F1, final review of
    /// 2026-09-25: for a later frame of a drag, that frame alone, never the
    /// merged drag `operation` is (see `wavelyne_project::project::Committed`).
    fn landed(&mut self, operation: &Operation, sent: Option<&Operation>) {
        self.history.observe(operation);
        self.journal_append(operation);
        // ⛔ IT1: every window has to hear it — see the `serial` field note.
        self.moved();
        // ⚠ **The table is fed for a peer's operation too**, and by
        // `Sync::admit` — see there. What must not happen is the echo.
        if let Some(sent) = sent {
            self.share(sent);
        }
        // ⛔⛔ **THE SEARCH FOR A PEER'S SAMPLE USED TO HAPPEN HERE, AND IT WAS A
        // REMOTE DENIAL OF SERVICE ON THE AUDIO THREAD** — TASK-116A.
        //
        // ▶ This funnel runs inside `with_session`, which holds the mutex the
        // playback worker takes every 20 ms. `relink_missing` walked up to
        // 200,000 directory entries and hashed up to 64 whole files under that
        // lock, on input a peer chose. ⚠ It has moved to [`Self::admit`], which is
        // the only path that ever reached it — the branch was guarded on a
        // peer's operation and `admit` is the one caller that sends nothing —
        // and which can hand the work back to a caller that runs it with **no
        // lock held**.
        //
        // ⛔ **The condition moved with it rather than being duplicated.** See
        // [`crate::relink::Relinkable`].
    }

    /// ⛔ **Record a local write and queue it for the room** — TASK-106.
    ///
    /// ⚠ **The table is fed even when nobody is sharing.** `Sync::wrote` is what
    /// stops a peer's older edit overwriting something this producer has already
    /// done, and a table that only started filling when a room opened would let
    /// the first inbound operation undo everything done before it.
    fn share(&mut self, operation: &Operation) {
        // ⚠ **Only while a room is open.** The table is exactly derivable from
        // the log, and `set_sharing` rebuilds it — so a producer working alone
        // pays neither the hashing nor the unbounded growth for a feature they
        // never use. ▶ See `set_sharing` for why that is still complete.
        if !self.sharing {
            return;
        }
        self.sync.wrote(operation);
        // ⚠ **A gesture too large to publish is still applied locally.** The
        // alternative — refusing a producer's own edit because a peer could not
        // be told about it — is worse than a room that has to re-sync.
        // ⛔ R6A-5: except one of more edits than a room carries, which is
        // refused before it commits (`refuse_if_too_big_for_the_room`); what
        // is left here is a step past the byte bound alone.
        if let Ok(text) = Sync::publish(operation) {
            // ⚠ **Bounded.** A room whose channel has stalled must not turn
            // into a growing buffer of a producer's whole session; the oldest
            // goes, because the newest is what a peer needs to catch up to and
            // an operation nobody sent is not a correctness problem —
            // last-writer-wins settles it on the next write.
            //
            // ⛔⛔ **EXCEPT AN UNDO, WHICH NOTHING SETTLES** — #6, sync/session
            // review of 2026-09-25. ▶ A peer that never hears an undo keeps the
            // change for good, and *Undo to here* queues hundreds in one command
            // — so the oldest `outbox_pinned` entries are never the ones to go.
            // See [`Self::undo_to`].
            let pinned = self.outbox_pinned.min(self.outbox.len());
            if self.outbox.len() - pinned >= MAX_OUTBOX {
                self.outbox.remove(pinned);
            }
            self.outbox.push(text);
        }
    }

    /// ⛔ **Whether this session is in a room.** See [`Self::outbox`].
    ///
    /// ⛔⛔ **OPENING A ROOM REBUILDS THE LAST-WRITER-WINS TABLE FROM THE LOG.**
    ///
    /// ⚠ **It used to be maintained eagerly, on every commit, sharing or not.**
    /// That was correct and it was paid for by everybody: `Target::Note` is
    /// per-note, so create-and-delete churn in the piano roll left a permanent
    /// entry for every object that ever existed, in every session, for a feature
    /// most producers never open.
    ///
    /// ▶ **The table is a pure function of the log**, which is kept anyway — so
    /// building it here is the same answer for no standing cost, and it is still
    /// complete for everything committed before the room opened, which is the
    /// property that stops a peer's older edit overwriting this producer's work.
    pub fn set_sharing(&mut self, sharing: bool) {
        let already = self.sharing;
        self.sharing = sharing;
        if sharing {
            // ⚠ A second "sharing" from the same room keeps who each channel
            // is — see [`Self::fresh_sync`]; a room newly opened starts from
            // nobody. ⛔ Either way every stamp is relearned from the log.
            self.sync = if already {
                self.fresh_sync()
            } else {
                Sync::new().rebuilt(self.project.log().operations())
            };
        } else {
            // ⚠ Dropped with the room: nothing reads it, and the log can rebuild
            // it the moment another one opens.
            self.sync = Sync::new();
            self.clear_outbox();
            // ⛔⛔ **AND THE GRANTS, IN THE SAME PLACE** — TASK-112, § F-02.
            //
            // ▶ A grant only means anything while the holder is in the room. ⚠
            // Keeping one past the close would lock this producer out of their
            // own track for the rest of the session, by somebody who is no
            // longer there and cannot give it back — which is the exact shape
            // `release_holder` exists to prevent on a disconnect, arriving by a
            // different door.
            self.grants.clear();
            // ⚠ **The battle is not stopped here any more** — CRB5. It is project
            // state, written by an operation — and since S1 anybody may close
            // it; outside a room nothing enforces it — see
            // [`Self::refuse_if_not_my_bars`] and `Sync::admit`, which only a
            // room reaches.
        }
    }

    /// ⛔⛔ **A NEW LAST-WRITER-WINS TABLE THAT STILL KNOWS WHO EACH CHANNEL IS**
    /// — CRB5.
    ///
    /// ▶ The table describes a PROJECT and goes when the project is replaced;
    /// the binding describes the PEOPLE in the room, who have not changed. ⚠ A
    /// guest adopts the host's snapshot seconds after the links come up, often
    /// after other members have already introduced themselves — throwing the
    /// binding away with the table left those members unseatable in a battle
    /// until they happened to edit something.
    ///
    /// ⛔⛔ **AND IT KNOWS WHAT THE PROJECT'S OWN LOG ALREADY DECIDED** — S1,
    /// review of 2026-09-25 (item 11). ▶ It used to start EMPTY: after an open
    /// or an adopt inside a room, a peer's edit stamped below something the new
    /// log already held overwrote it on this machine and nowhere else, and
    /// every channel's spent stamps were forgotten. ⚠ Rebuilt from the log only
    /// while sharing — outside a room the table is not kept, and
    /// [`Self::set_sharing`] builds it when one opens. See `Sync::rebuilt`.
    ///
    /// ⚠ **KNOWN COST — final review of 2026-09-25 (B #15).** Every rebuild
    /// walks the whole log, under the session lock: once per room opened, per
    /// snapshot adopted, per file opened or recovery accepted in a room, and
    /// per repeated "sharing" as links come up. Linear in the log and a few
    /// milliseconds at ten thousand operations; a table kept alongside the log
    /// would cost every producer who never opens a room — see `set_sharing`.
    fn fresh_sync(&self) -> Sync {
        let log: &[Operation] = if self.sharing {
            self.project.log().operations()
        } else {
            &[]
        };
        self.sync.rebuilt(log)
    }

    /// ⛔ **Everything waiting to go out**, and the queue is emptied.
    ///
    /// ⚠ Drained rather than read, because the page broadcasts what it is given
    /// and a second call must not send it all again.
    pub fn drain_outbox(&mut self) -> Vec<String> {
        // ⚠ Whatever was pinned is on its way now — #6.
        self.outbox_pinned = 0;
        std::mem::take(&mut self.outbox)
    }

    /// ⚠ The queue goes with a project or a room, and so does what was pinned
    /// in it — #6.
    fn clear_outbox(&mut self) {
        self.outbox.clear();
        self.outbox_pinned = 0;
    }

    /// ⛔⛔ **A PEER'S OPERATION** — TASK-106, and the most untrusted thing that
    /// ever reaches the project model.
    ///
    /// ▶ Validated and ordered by [`Sync::admit`]; applied only if nothing newer
    /// has written to any of its targets. ⚠ **The author is the peer's own**, so
    /// `History` keeps it on their undo stack and `Ctrl+Z` here never reaches it
    /// — which is the whole of TASK-106's promise and costs no code at all.
    ///
    /// Returns the operation if it was applied, or `None` if it was superseded.
    ///
    /// # Errors
    /// [`SessionError::Sync`] when the peer sent something that is not an
    /// operation — ⚠ **a strike**, which the caller counts. [`SessionError::Apply`]
    /// when it is well formed and this project cannot take it, and
    /// [`SessionError::ReadOnly`] on a project that may not be edited.
    pub fn admit(&mut self, from: &PeerId, raw: &str) -> Result<Admission, SessionError> {
        if self.read_only {
            return Err(SessionError::ReadOnly);
        }
        let author = self.author;
        // ⚠ **This machine's clock**, so a stamp impossibly far ahead of the
        // room is refused before it can poison it — see `MAX_LAMPORT_LEAP`.
        let clock = self.project.log().lamport();
        // ⛔⛔ **`from` IS THE CHANNEL, AND IT IS WHAT MAKES EVERY PERMISSION
        // BELOW WORTH CHECKING** — TASK-112A. See `wavelyne_project::peer`.
        //
        // ⚠ **Disjoint field borrows**: `sync` is taken mutably while `project`
        // and `grants` are read. That is legal in one function and is why the
        // lookup is a trait rather than a method on `Session`.
        // ⚠ No per-machine battle: the synced one rides `clips` — see
        // `ClipSpans::arena` — and `Battle::default()` is *no battle*, which
        // allocates nothing.
        let no_local_battle = Battle::default();
        let permissions = Permissions {
            grants: &self.grants,
            tracks: &self.project,
            battle: &no_local_battle,
            clips: &self.project,
        };
        // ⚠ S1: `Sync` now asks this project before it records anything, so a
        // refusal from the project arrives as `SyncError::Refused` — handed on
        // as the `Apply` refusal it is, exactly as when `accept` said it.
        let verdict = match self.sync.admit(raw, from, author, clock, permissions) {
            Ok(verdict) => verdict,
            Err(SyncError::Refused(error)) => {
                // ⛔⛔ F1, final review of 2026-09-25 (B #9): **A REFUSED
                // OPERATION STILL MOVES THE CLOCK.** ▶ Since S1 asks the project
                // inside `Sync::admit`, a refusal came back before the observe
                // below, so this machine's next stamp could be one the peer had
                // already spent — and last-writer-wins then ranked this
                // producer's newer edit below the peer's older one. ⚠ The stamp
                // `admit` recorded as spent is the refused operation's own.
                if let Some(stamp) = self.sync.spent(from) {
                    self.project.observe(stamp);
                }
                return Err(SessionError::Apply(error));
            }
            Err(other) => return Err(SessionError::Sync(other)),
        };

        // ⛔⛔ **THE CLOCK MOVES ON EVERY WELL-FORMED ARRIVAL, ABOVE THE MATCH.**
        // ⚠ A dropped operation is still evidence of how far the room has got,
        // and ignoring its stamp would mint a local one a peer has already
        // spent. ▶ Here rather than in an arm, so there is no arm to forget —
        // see `Verdict::operation`.
        self.project.observe(verdict.operation().lamport);

        let Verdict::Apply(operation) = verdict else {
            return Ok(Admission::superseded());
        };

        // ⛔ **Applied and logged by `accept`, then recorded here.** The same
        // order `commit` uses and for the same reason: the journal must never
        // hold an operation the project refused.
        let applied = self.project.accept(&operation)?;
        // ⛔ Nothing sent — it goes in the history and the journal like any
        // other operation, and it must never be broadcast back to the room it
        // came from.
        self.landed(&applied, None);

        // ⛔⛔ **A PEER'S SAMPLE IS LOOKED FOR THE MOMENT IT LANDS — BUT NOT FROM
        // INSIDE THE LOCK** — TASK-106B, corrected by TASK-116A.
        //
        // ▶ A sample dragged in mid-session is stripped on the way out by
        // `Sync::publish`, so it arrives with no path and has to be matched
        // against this producer's own library or the clip is silent with no
        // explanation. ⛔ Doing that here would walk a disk under the playback
        // mutex on a schedule a peer controls — so the *work* is handed back, and
        // `Relinkable` is `#[must_use]`, which makes forgetting it a build error
        // rather than a silent regression.
        //
        // ⚠ Cheap in the ordinary case: no `AudioSource` in the operation means
        // an empty `Relinkable`, which searches nothing.
        let relink = if applied
            .edits
            .iter()
            .any(|edit| matches!(edit.after, Value::AudioSource(_)))
        {
            self.relinkable()
        } else {
            Relinkable::default()
        };
        Ok(Admission {
            operation: Some(applied),
            relink,
        })
    }

    /// Undoes this author's last operation.
    pub fn undo(&mut self, now: i64) -> Result<Option<Step>, SessionError> {
        if self.read_only {
            return Err(SessionError::ReadOnly);
        }
        // ⛔⛔ **AN UNDO IS A WRITE, AND IT REACHED PAST THE GRANT GUARD.**
        //
        // ⚠ `refuse_if_handed_over` was called from `commit` alone — and undo
        // does not go through `commit`. ▶ So `Ctrl+Z` renamed, moved or deleted
        // on a track this producer had handed away, put it in the journal **and
        // broadcast it to the holder**, who cannot refuse it: a grant binds only
        // the machine that issued it. Every destination `commit`'s own comment
        // names — the log, the journal, the outbox — was reached.
        //
        // ⚠ **Peeked before the call**, because `History::undo` mutates the
        // stacks: a check afterwards could not be unwound.
        if let Some(next) = self.history.peek_undo(self.author) {
            self.refuse_if_handed_over(&next.edits)?;
            // ⛔ An undo writes the clip back where it was, which may be in
            // somebody else's bars now — CRB5.
            self.refuse_if_not_my_bars(&next.edits)?;
            // ⛔ R6A-5: and its inverse, edit for edit, is what the room would
            // be sent — a step made alone, past the bound, before the room
            // opened.
            self.refuse_if_too_big_for_the_room(next.target_count())?;
        }
        let step = self.history.undo(&mut self.project, self.author, now)?;
        if let Some(step) = &step {
            self.moved();
            // ⛔⛔ **AN UNDO IS AN OPERATION AND THE ROOM HAS TO HEAR IT.**
            // ⚠ Easy to miss because it does not go through `commit`: an undo is
            // a *new* operation whose `undoes` names what it reversed, so a peer
            // that never received it keeps showing the change that was taken
            // back. ▶ `History::undo` has already told the history about it.
            self.journal_append(&step.operation);
            self.share(&step.operation);
        }
        Ok(step)
    }

    /// Redoes this author's last undo.
    pub fn redo(&mut self, now: i64) -> Result<Option<Step>, SessionError> {
        if self.read_only {
            return Err(SessionError::ReadOnly);
        }
        // ⛔⛔ **AND A REDO IS A WRITE LIKE ANY OTHER** — see `undo`.
        if let Some(next) = self.history.peek_redo(self.author) {
            self.refuse_if_handed_over(&next.edits)?;
            self.refuse_if_not_my_bars(&next.edits)?;
            self.refuse_if_too_big_for_the_room(next.target_count())?;
        }
        let step = self.history.redo(&mut self.project, self.author, now)?;
        if let Some(step) = &step {
            self.moved();
            // ⚠ The same as undo, and for the same reason — a redo is another
            // operation, not the removal of one.
            self.journal_append(&step.operation);
            self.share(&step.operation);
        }
        Ok(step)
    }

    /// ⛔⛔ **UNDO TO HERE** — CRB10, RC review of 2026-09-24; § F-10's *"Undo
    /// to here (a normal undo, redoable)"*.
    ///
    /// ▶ Session Rewind's button ran ONE ordinary undo whichever moment the
    /// handle was on, so *Undo to here* from twenty moments back took back only
    /// the last edit — and the page disabled it. ⚠ This undoes THIS producer's
    /// operations newer than `lamport`, newest first, each an ordinary undo:
    /// every one is on the redo stack, and a peer's work in between stays where
    /// it is — undo is per author, and reaching into somebody else's edits
    /// would be the one thing undo must never do in a room.
    ///
    /// Answers how many were undone. ⚠ Bounded by the undo stack, so it
    /// terminates however the log is shaped.
    ///
    /// # Errors
    /// The first refusal, as [`Self::undo`] would give it — ⚠ the undos before
    /// it stand, and each is redoable on its own.
    pub fn undo_to(&mut self, lamport: u64, now: i64) -> Result<usize, SessionError> {
        if self.read_only {
            return Err(SessionError::ReadOnly);
        }
        // ⛔⛔ **EVERY ONE OF THEM REACHES THE ROOM** — #6, sync/session review
        // of 2026-09-25. ▶ The queue keeps at most `MAX_OUTBOX` and drops the
        // oldest, and the page drains it once per command — so undoing three
        // hundred edits sent peers the last two hundred, and they kept the
        // first hundred changes for good. ⚠ Nothing queued here is dropped
        // until the page has taken it (`drain_outbox`): the queue can hold one
        // command's undos past the bound, which the undo stack bounds in turn.
        self.outbox_pinned = usize::MAX;
        let undone = self.undo_each_to(lamport, now);
        self.outbox_pinned = self.outbox.len();
        undone
    }

    /// ⚠ The walk [`Self::undo_to`] pins the queue around.
    fn undo_each_to(&mut self, lamport: u64, now: i64) -> Result<usize, SessionError> {
        let mut undone = 0;
        let most = self.history.undo_depth(self.author);
        while undone < most {
            let Some(next) = self.history.peek_undo(self.author) else {
                break;
            };
            // ⛔ S1, review of 2026-09-25 (item 10): when it last began to
            // STAND — for one undone and redone, the redo's stamp. ▶ A redo
            // puts the original back with its original, older stamp, so a
            // change redone after the moment read as older than it and stayed.
            let stood = self.history.stood_since(next.id).unwrap_or(next.lamport);
            if stood <= lamport {
                break;
            }
            if self.undo(now)?.is_none() {
                break;
            }
            undone += 1;
        }
        Ok(undone)
    }

    /// Writes the project to `path`.
    ///
    /// ⛔ **The journal is flushed and then thrown away**, in that order: the
    /// `.wavelyne` now holds everything the journal did, so keeping it would offer
    /// a recovery that recovers nothing.
    pub fn save_as(&mut self, path: &Path, now: i64) -> Result<(), project_io::IoError> {
        // ⛔ **A read-only project must never be saved over its OWN file** — a
        // save would write this build's schema and drop everything it did not
        // understand. ⚠ The check used to live in `save` alone, so picking the
        // same path in the *Save As* dialog did exactly what the comment above
        // it forbade. Writing a **copy elsewhere** stays the producer's call.
        if self.read_only && self.path.as_deref() == Some(path) {
            return Ok(());
        }
        // ⛔⛔ **A LESSON'S PROJECT IS NEVER SAVED OVER THE ONE IT PARKED** —
        // 425.2's `/code-review`. ▶ Ctrl+S in a lesson asks where to save the
        // LESSON's project (it has no file); picked there, the producer's own
        // file held the lesson while the parked project — back after the lesson —
        // still believed it was saved in it, so nothing marked it unsaved and it
        // was lost at the next quit. Refused, saying why; anywhere else it saves.
        if let Some(parked) = self.parked_file.as_deref() {
            if same_file(parked, path) {
                return Err(project_io::IoError::Disk {
                    path: path.to_path_buf(),
                    source: std::io::Error::new(
                        std::io::ErrorKind::PermissionDenied,
                        "the project put aside while this lesson is open is kept in this \
                         file — close the lesson first, then save it there",
                    ),
                });
            }
        }
        // ⛔ TASK-466: Wavelyne Grain Layers' layers marked to travel, written as chunks of the
        // file (and one no longer marked, left out).
        self.chunks = crate::grain_layers::chunks_for_save(&self.project, &self.chunks, |device| {
            crate::samples::decoded_slots(&self.project, device)
        });
        // ⛔ CRPA20: with every chunk the file held when it was opened — a
        // chunk a newer Wavelyne wrote survives a save here, as its keys do.
        project_io::save_keeping(&self.project, path, &self.unknown_keys, &self.chunks)?;

        self.path = Some(path.to_path_buf());
        self.saved_mark = Some(self.project.log().mark());
        self.recent.touch(path, self.project.name(), now);
        // ⚠ What was repaired on the way in is in the file now.
        self.repaired = None;

        if let Some(journal) = &mut self.journal {
            let _ = journal.flush(FlushReason::ProjectSaved);
        }
        // ⛔⛔ **NOT WHILE ITS OWN RECOVERY IS UNANSWERED** — CRPA1, RC review of
        // 2026-09-24. ▶ This journal holds a crashed session's work; the save
        // wrote THIS session's, and deleting the journal here destroyed the
        // other before the producer had been asked. It is kept.
        //
        // ⛔⛔ **AND THE OFFER IS NOT RE-MEASURED HERE** — #18, sync/session
        // review of 2026-09-25. ▶ It was: a whole-project clone and a replay of
        // the crashed journal, on every save, under the lock the playback worker
        // takes every 20 ms. ⚠ Nothing a save does changes what the journal
        // would give back — this session's own operations are in the project
        // AND the journal, so a replay skips them — and `accept_recovery` and
        // `discard_recovery` measure it again when it is answered. The offer
        // only learns where the project now lives.
        if self
            .offer
            .as_ref()
            .is_some_and(|offer| !offer.from_unsaved_session)
        {
            if let Some(offer) = &mut self.offer {
                offer.path = Some(path.to_string_lossy().into_owned());
            }
        } else {
            self.reset_journal();
        }
        self.moved();
        Ok(())
    }

    /// Writes the project back where it came from.
    ///
    /// ⚠ Returns `Ok(false)` when there is nowhere to write it — the caller
    /// shows a file dialog and calls [`Self::save_as`].
    pub fn save(&mut self, now: i64) -> Result<bool, project_io::IoError> {
        let Some(path) = self.path.clone() else {
            return Ok(false);
        };
        if self.read_only {
            return Ok(false);
        }
        self.save_as(&path, now)?;
        Ok(true)
    }

    /// Opens a project from disk.
    pub fn open(&mut self, path: &Path, now: i64) -> Result<(), project_io::IoError> {
        // ⚠ Recorded **before** the read, so a file that is refused for being
        // from a newer Wavelyne is still a path *Open read-only* may follow up on.
        self.remember_offer(path);
        let opened = project_io::open(path)?;
        self.adopt(opened, path, now, false);
        Ok(())
    }

    /// Opens a project a newer Wavelyne wrote, read-only.
    ///
    /// ⚠ Only after [`Self::open`] has refused it and the producer has been told
    /// why.
    pub fn open_read_only(&mut self, path: &Path, now: i64) -> Result<(), project_io::IoError> {
        let opened = project_io::open_read_only(path)?;
        self.adopt(opened, path, now, true);
        Ok(())
    }

    /// ⛔⛔ **THIS PROJECT, AS BYTES A JOINER CAN BE HANDED** — TASK-106A.
    ///
    /// ⚠ **The manifest, not the container.** `file::to_bytes` wraps the
    /// manifest in the binary chunk envelope a `.wavelyne` needs on disk; a data
    /// channel needs none of that, and the manifest is already UTF-8 JSON. ▶ So
    /// a snapshot travels as text and needs no base64 — which would have cost a
    /// third of the size of every project ever sent.
    ///
    /// ⚠ **`unknown_keys` goes too.** FR-010: a field this build does not
    /// understand must survive, and a joiner who dropped them would hand them
    /// back missing the next time they saved.
    #[must_use]
    pub fn snapshot(&self) -> Vec<u8> {
        // ⛔⛔ **`shared()`, NEVER the project itself** — TASK-106B, owner's
        // rule of 2026-09-07: *this is not a sample pack trading app*. That call
        // is the licence boundary. It takes the absolute paths off (a path names
        // a user and their disk, and would not resolve over there anyway) and
        // marks every source as carrying no audio, because no chunk travels —
        // only this JSON does. What survives is `sha256`, which is how a guest
        // who OWNS the same pack resolves it to their own copy, and a `Need`,
        // which is how a guest who does not is told what to go and buy.
        wavelyne_project::file::manifest::write_shared(&self.project)
    }

    /// ⛔⛔ **TAKE A PROJECT FROM A PEER** — TASK-106A, and it is what makes the
    /// room mean anything.
    ///
    /// ▶ Until this existed, two producers who each pressed *New Project* were
    /// editing two arrangements that merely looked alike: a template mints fresh
    /// ids per open, so an operation naming a track id from one meant nothing in
    /// the other, and **every** operation from a joiner failed `NoSuchTarget`.
    ///
    /// ⛔ **The bytes are a stranger's, and they go through the SAME reader a
    /// `.wavelyne` does** — `manifest::read`, which refuses a newer schema by name
    /// and keeps every key it does not understand. There is no second parser.
    ///
    /// ⚠ **It is NOT [`Self::adopt`].** A received project has no path on this
    /// machine and has never been saved here, so it takes no `path`, touches no
    /// recent list, and is **dirty from the first moment** — a producer who
    /// closes the window must be asked, because there is no file to fall back
    /// on.
    ///
    /// # Errors
    /// [`SessionError::Snapshot`] when the bytes are not a project this build
    /// can read. ⚠ A **strike** against the peer that sent them.
    pub fn adopt_snapshot(&mut self, bytes: &[u8]) -> Result<Relinkable, SessionError> {
        // ⛔⛔ **BOUNDED HERE TOO, NOT ONLY ON THE PAGE.**
        //
        // ▶ Found by the TASK-141 parser audit. The only length check on an
        // adopted project was `MAX_SNAPSHOT_CHARS` in `src/lib/room/relay.ts` —
        // and `manifest::parse` has none of its own, because for a *file* the
        // ceiling comes from `io::read_bounded`, which this path does not go
        // through.
        //
        // ⚠ **Its two siblings both check twice and this one did not.** An
        // operation is bounded in the page AND at `sync::MAX_MESSAGE_BYTES`; a
        // take is bounded in the page AND at `Session::take_in`. The snapshot was
        // the one with a single point of enforcement — and it is the one that
        // replaces the producer's whole project.
        if bytes.len() > MAX_SNAPSHOT_BYTES {
            return Err(SessionError::SnapshotTooLarge {
                found: bytes.len(),
                max: MAX_SNAPSHOT_BYTES,
            });
        }
        let opened = wavelyne_project::file::manifest::read(bytes)?;

        // ⛔⛔ **STRIPPED ON THE WAY IN TOO, AND THAT WAS MISSING** — found by the
        // security review. The boundary was enforced outbound only, so the
        // comment below claiming *"the project that just arrived carries no paths
        // at all"* was an assumption about an honest sender.
        //
        // ⛔⛔ **A peer chose which of YOUR files your machine opens.** Nothing
        // strips `path` in `manifest::read`, so a hostile snapshot could name
        // `…/Music/unreleased.wav`: `missing_audio` skips a source that has a
        // path, so `relink` never looks at it and `room_needs` never mentions it,
        // and the moment the arrangement draws, `arrangement_peaks` reads that
        // file and playback renders it into the producer's own bounce.
        //
        // ⚠ `shared()` is exactly the right transform in both directions — it
        // clears `path`, `embedded` and `peaks_chunk`, derives the `Need`, and
        // drops a stranger's opaque plugin blobs. ▶ It makes `relink` the ONLY
        // thing that can put a path on an adopted project.
        //
        // ⚠ `into_shared`, by value — the project was just parsed and nothing
        // else holds it, so `shared()`'s clone was a third whole copy of a
        // stranger's project for nothing (RF-2b follow-up).
        let repairs = opened.repairs;
        self.project = opened.project.into_shared();
        // ⛔⛔ A peer on an older build sent its lanes at the ranges it had — read across like a
        // file (`crate::widened`).
        let _ = crate::widened::read_across(&mut self.project);
        // ⛔⛔ **A PEER'S UNKNOWN KEYS ARE DROPPED, NOT KEPT** — TASK-106B, found
        // by review. Keeping them would write a stranger's unrecognised JSON into
        // this producer's `.wavelyne` on the next save and re-send it to everybody
        // else in the room. ⚠ FR-010's round-trip promise is about a FILE the
        // producer chose to open, not about relaying bytes nobody can read.
        self.unknown_keys = serde_json::Map::new();
        // ⚠ And no chunks: a snapshot carries none, and whatever the previous
        // file held belongs to a project that is no longer open.
        self.chunks = Vec::new();
        // ⛔ **The person at this machine is the person at this machine** — the
        // same rule `adopt` carries, and for the same reason: the snapshot
        // arrives authored by the peer who sent it, and without this every
        // operation committed here afterwards would be attributed to them and
        // `Ctrl+Z` would find nothing.
        self.project.reauthor(self.author);
        self.history = History::from_log(self.project.log().operations());
        // ⚠ Everything derived from whatever was open before goes with it —
        // except who each channel is, which is about the room, not the song.
        self.sync = self.fresh_sync();
        self.clear_outbox();
        // ⛔⛔ **AND THE SEARCH'S ANSWERS** — found by the code review of
        // 2026-09-10. ▶ `adopt` clears this and its own comment records that
        // forgetting it *there* was itself a review finding: *"this function
        // patches derived state field by field and every new field has to be
        // remembered here."* ⚠ `adopt_snapshot` replaces the whole project and
        // was not clearing it, so `needed` accumulated entries describing a
        // project that no longer exists — harmless today only because
        // `AudioSourceId` is a UUID and nothing matches, which is luck rather
        // than design.
        self.needed.clear();
        // ⚠ The table was rebuilt from the log that just arrived, above — see
        // [`Self::fresh_sync`] (S1, item 11) — so a peer's older edit cannot
        // overwrite something already in it.
        // ⛔⛔ **POINT EVERY SAMPLE AT THIS MACHINE'S OWN COPY** — TASK-106B, and
        // it is the half of the owner's rule that makes the other half livable.
        //
        // ▶ The project that just arrived carries **no paths at all** — a room
        // sends the reference to a sound and never the sound, so every audio
        // source in it reads as missing. A producer who owns the same packs
        // should not have to find anything: this matches each one against their
        // own library by content hash and links it to *their* file, wherever
        // they keep it and whatever they renamed the folder to.
        //
        // ⛔⛔ **THE SEARCH IS HANDED BACK, NOT RUN HERE** — TASK-116A.
        //
        // ▶ It used to run on this line, under a comment that said *"the command
        // is `async`, so the walk is not on the thread the interface waits on"*.
        // ⚠ **That is true of the IPC thread and false of the mutex.** This whole
        // method runs inside `with_session`, which holds the lock the playback
        // worker takes every 20 ms — so a walk of 200,000 entries and up to 2,560
        // whole-file hashes, on a snapshot a peer chose, starved every ring and
        // the callback rendered silence.
        //
        // ⚠ **No caller can forget it**, which was the original reason it lived
        // here: `Relinkable` is `#[must_use]`, so dropping it is a build error.
        //
        // ⚠ What the search does not find stays missing **and named** — see
        // `Project::missing_audio` — which is what a producer reads to know
        // which pack to go and buy.
        let relink = self.relinkable();

        // ⛔ **No path, and never saved.** See the note above.
        self.path = None;
        self.saved_mark = None;
        self.read_only = matches!(opened.openness, wavelyne_project::file::Openness::ReadOnly);
        self.repaired = repaired_sentence(&repairs);
        // ⛔⛔ **A FRESH JOURNAL, NOT LAST SESSION'S** — CRPA18, RC review of
        // 2026-09-24. ▶ A journal is named for the project id, and a guest who
        // rejoins adopts the host's snapshot of the SAME id — so the append-mode
        // attach handed them last session's journal, this session's work went
        // on top, and a recovery replayed a project that never existed.
        //
        // ⛔⛔ **AND NOT THE FILE'S EITHER** — #5, sync/session review of
        // 2026-09-25. ▶ The fix was `Journal::begin`, which DELETES whatever the
        // id's journal held — and collaborators share one `.wavelyne`, so for a
        // producer who has that project on disk it held that project's
        // unanswered crash. ⚠ A room's copy journals under a name of its own,
        // new for every adoption (see [`Self::room_journal`]): nothing of last
        // session is appended to, and nothing of anybody's is deleted.
        self.journal = None;
        self.room_journal = self
            .journal_dir
            .as_deref()
            .map(|dir| room_journal_path(dir, &self.project));
        if let Some(path) = self.room_journal.clone() {
            self.journal = Journal::open(&path).ok();
        }
        // ⚠ Nothing of a crash is on offer for a project that just arrived.
        self.offer = None;
        self.moved();
        self.replaced();
        Ok(relink)
    }

    /// ⛔ **Tells this session where samples may be looked for.**
    ///
    /// ⚠ Called whenever the producer's library changes, so a folder added *after*
    /// joining a room still resolves what was missing.
    pub fn set_library(&mut self, library: Vec<PathBuf>) {
        self.library = library;
    }

    /// ⛔⛔ **WHAT WOULD HAVE TO BE LOOKED FOR, WITHOUT LOOKING** —
    /// TASK-106B, split off the disk by TASK-116A.
    ///
    /// ▶ **Found by review: this ran on ONE of the two ways a source arrives.** A
    /// snapshot went through it; a sample the host dragged in *while the room was
    /// open* did not. That one was stripped correctly on the way out and then sat
    /// on the far side with no path, never matched against a library that may
    /// well have held it, and never mentioned in the panel — a silent clip with
    /// no explanation, which is the one outcome this whole rule exists to
    /// prevent.
    ///
    /// ⚠ Called by `admit` for a peer's operation carrying an `AudioSource`, and
    /// by `adopt_snapshot` for the bulk case. ⛔ No `#[must_use]` here: the
    /// **returned type** already carries one, with a message that says what
    /// dropping it costs.
    pub fn relinkable(&self) -> Relinkable {
        // ⚠ **Both cheap checks BEFORE the roots are cloned.** A producer may
        // have 128 roots, and the ordinary case — an operation that resolved
        // fine — has nothing to look for at all. ▶ `Relinkable::of` would throw
        // the clone away a line later; not making it is the same answer for less.
        if self.library.is_empty() || self.project.missing_audio().is_empty() {
            return Relinkable::default();
        }
        Relinkable::of(&self.project, self.library.clone())
    }

    /// ⛔⛔ **WRITE BACK WHAT THE SEARCH FOUND** — TASK-116A, the second short
    /// lock.
    ///
    /// ⚠ Touches no disk: [`Relinkable::search`] has already done every read,
    /// off the lock. This is a handful of `relink_audio` calls and a map extend.
    pub fn apply_relink(&mut self, found: crate::relink::Search) {
        if found.is_empty() {
            return;
        }
        crate::relink::apply(&mut self.project, &found);
        // ⛔ A2-5: a clip that was drawn as missing has its file — every
        // window fetches its clips again.
        if found
            .values()
            .any(|outcome| matches!(outcome, crate::relink::Found::Same(_)))
        {
            self.relinked();
        }
        // ⛔ IT1: a clip that was silent can play — every window redraws it.
        self.moved();
        // ⚠ **Taken by value so this is a move, not a clone.** Every
        // `Found::Same` owns a `PathBuf`, so cloning was one heap allocation per
        // resolved source **inside the lock this whole change exists to
        // shorten**. Both callers drop it immediately afterwards.
        self.needed.extend(found);
    }

    /// ⛔⛔ **WHAT THIS PROJECT STILL WANTS, AS THE PANEL SHOWS IT** — TASK-106B.
    ///
    /// ⚠ **Only what is still a problem.** A sample that resolved to this
    /// machine's own copy is not news; it simply plays. What a producer needs
    /// is the short list of what does not, with enough to go and get it.
    ///
    /// ⚠ Read from the project rather than from the search's answers, so a
    /// sample that was missing for any other reason — a file moved since the
    /// project was saved — is in the list too. The search only explains the ones
    /// it looked at.
    ///
    /// ⛔⛔ **A SOURCE WITH NO `Need` IS NOT SOMETHING TO GO AND BUY** —
    /// TASK-106D. ⚠ `AudioSource::shared` gives every sample a `Need` on the way
    /// out **except** a recording, because telling a collaborator to obtain
    /// *"Takes / Take 3.wav"* is nonsense — it is a take, and its bytes are on
    /// their way. ▶ Without this filter the panel's own sentence (*"get these
    /// from whoever you are working with, or from wherever you bought the
    /// pack"*) sat over the host's vocal take for the seconds before it landed,
    /// which is the panel contradicting the feature.
    ///
    /// ⚠ **It costs nothing real.** A missing source has no `path` at all — see
    /// `Project::missing_audio` — so the only way to be missing *and* carry no
    /// `Need` is to have arrived from a peer as a recording. A take of this
    /// producer's own whose file was deleted still has its path and was never in
    /// this list.
    #[must_use]
    pub fn wanted(&self) -> Vec<crate::Wanted> {
        self.project
            .missing_audio()
            .into_iter()
            .filter(|source| source.need.is_some())
            .map(|source| crate::Wanted {
                name: source.name.clone(),
                pack: source.need.as_ref().and_then(|need| need.pack.clone()),
                file: source
                    .need
                    .as_ref()
                    .map_or_else(|| source.name.clone(), |need| need.file.clone()),
                nearby: match self.needed.get(&source.id) {
                    Some(crate::relink::Found::Different(path)) => {
                        Some(path.to_string_lossy().into_owned())
                    }
                    _ => None,
                },
            })
            .collect()
    }

    /// ⛔⛔ **THE TAKES THIS MACHINE MAY SEND A ROOM** — TASK-106D.
    ///
    /// ▶ **Owner, 2026-09-07:** *a room sends the REFERENCE, never the sample* —
    /// with one exception, and this function is the whole of it. A take the
    /// producer recorded here is the one thing they unambiguously own, so it
    /// travels; a pack they bought never does, and the download-on-hash-match
    /// idea was refused in writing because byte-identical is what piracy
    /// produces.
    ///
    /// ⛔⛔ **TWO CONDITIONS, AND THE SECOND IS THE ONE THAT MATTERS.**
    ///
    /// 1. `recorded` — set by construction in `place_recording`, at the moment
    ///    Wavelyne wrote the file. ⚠ Trustworthy only on the machine that set it,
    ///    which is why [`wavelyne_project::AudioSource::shared`] clears it in both
    ///    directions.
    /// 2. ⛔⛔ **The file is inside THIS machine's takes folder.** Without this,
    ///    `recorded: true` in an opened `.wavelyne` is a *read-any-file-and-
    ///    broadcast-it* primitive: a hand-edited project — or one a peer
    ///    emailed — could name `…/Documents/private.wav` and this machine would
    ///    put its bytes on the wire. ▶ Canonicalised on both sides, so
    ///    `Takes/../..` and a symlink out give the same answer as a plain path
    ///    outside.
    ///
    /// ⚠ **The honest limit, said again because it is easy to overclaim.** A
    /// modified client could mark a bought kick `recorded` and write it into its
    /// own takes folder. The rule this supports is exactly *two unmodified
    /// Oscillates only ever exchange takes they actually recorded*; it is not
    /// cryptographic and nothing here pretends it is.
    ///
    /// ⛔⛔ **AND NOTHING IS ASKED OF THE DISK ABOUT A PATH THAT IS NOT ON THIS
    /// MACHINE** — SEC-F1, security review of 2026-09-24. See [`sendable_take`].
    #[must_use]
    pub fn takes_to_send(&self, takes_dir: &Path) -> Vec<AudioSourceId> {
        sendable_takes(&self.recorded_takes(), takes_dir)
            .into_iter()
            .map(|(id, _)| id)
            .collect()
    }

    /// ⛔ **Every source marked `recorded` that names a file, as the project
    /// says it** — no disk touched, so this is the half that runs under the
    /// session lock. ⚠ Not yet a promise that any of them may travel: that is
    /// [`sendable_takes`], which runs with the lock given back.
    #[must_use]
    pub fn recorded_takes(&self) -> Vec<(AudioSourceId, String)> {
        self.project
            .audio_sources()
            .filter(|source| source.recorded)
            .filter_map(|source| source.path.clone().map(|path| (source.id, path)))
            .collect()
    }

    /// ⛔ **One take's bytes, ready to encode** — TASK-106D.
    ///
    /// ⚠ **It re-asks the listing rather than trusting its caller.** The id comes
    /// back through the page, and a page can hand a command any string; the
    /// containment check is the whole licence boundary, so it lives on the read
    /// and not only on the listing.
    ///
    /// ⛔ **And it reads the CANONICAL path the check approved** — SEC-F1. It
    /// used to check one spelling and read another, which is a window for the
    /// file to become somebody else's between the two.
    ///
    /// ⚠ This does disk I/O; `room_take_text` runs [`Self::recorded_takes`]
    /// under the lock and [`sendable_take`] + [`read_take`] outside it (CRT5).
    ///
    /// # Errors
    /// [`TakeError::NoSuchSource`] when the id is not one this machine may send,
    /// [`TakeError::TooLarge`] when the file grew past the bound, and
    /// [`TakeError::NotWritten`] carrying the reader's own sentence.
    pub fn take_bytes(&self, id: AudioSourceId, takes_dir: &Path) -> Result<Vec<u8>, SessionError> {
        let path = sendable_take(&self.recorded_takes(), id, takes_dir)?;
        Ok(read_take(&path)?)
    }

    /// ⛔⛔ **A TAKE ARRIVED FROM A PEER: WRITE IT, AND POINT THE CLIP AT IT** —
    /// TASK-106D.
    ///
    /// ⛔⛔ **THESE BYTES ARE A STRANGER'S AND THIS WRITES A FILE**, so it is the
    /// most dangerous thing in the room feature and every step is a refusal
    /// rather than a fix-up — see [`Self::take_plan`], [`write_take`] and
    /// [`Self::take_landed`], which are its three steps. ⚠ `room_take_in` runs
    /// them with the session lock given back around the middle one (CRT5): the
    /// write and the hash are up to 32 MiB, and the playback worker takes that
    /// lock every 20 ms.
    ///
    /// # Errors
    /// [`SessionError::Take`]. ⚠ Only the variants that are the peer's doing are
    /// strikes — see [`TakeError::is_local`].
    pub fn take_in(
        &mut self,
        id: AudioSourceId,
        bytes: &[u8],
        takes_dir: &Path,
    ) -> Result<(), SessionError> {
        let plan = self.take_plan(id, bytes.len(), takes_dir)?;
        let landed = write_take(&plan, bytes, takes_dir)?;
        self.take_landed(&plan, landed)
    }

    /// ⛔⛔ **THE FIRST STEP OF A PEER'S TAKE: MAY IT LAND, AND WHERE** — the
    /// half that runs under the session lock and touches no disk.
    ///
    /// - **The size is bounded** before anything else is looked at.
    /// - **The id was parsed before it got here**, into an [`AudioSourceId`] —
    ///   a UUID. ⛔ That is what makes path traversal *structurally* impossible
    ///   rather than sanitised: the filename is that id plus a scrubbed stem.
    ///   See [`crate::takewire::file_name`].
    /// - **It must name a source this project holds and is missing.** A source
    ///   that already has a file is refused ([`TakeError::AlreadyHere`] — this
    ///   machine's own state, not a strike), which is also the flood bound: one
    ///   take per source, and the source closes the moment its bytes land.
    ///
    /// # Errors
    /// [`TakeError::TooLarge`], [`TakeError::NoSuchSource`],
    /// [`TakeError::AlreadyHere`].
    pub fn take_plan(
        &self,
        id: AudioSourceId,
        size: usize,
        takes_dir: &Path,
    ) -> Result<TakePlan, SessionError> {
        if size > crate::takewire::MAX_TAKE_BYTES {
            return Err(TakeError::TooLarge {
                got: size,
                limit: crate::takewire::MAX_TAKE_BYTES,
            }
            .into());
        }
        let source = self
            .project
            .audio_source(id)
            .ok_or(TakeError::NoSuchSource)?;
        if source.path.is_some() || source.embedded {
            return Err(TakeError::AlreadyHere.into());
        }
        Ok(TakePlan {
            id,
            path: takes_dir.join(crate::takewire::file_name(&source.name, id)),
            sha256: source.sha256,
        })
    }

    /// ⛔ **The last step of a peer's take: the clip plays** — under the lock,
    /// no disk.
    ///
    /// ⚠ **`relink_audio`, not `relink`.** `relink` only ever looks at sources
    /// carrying a `Need`, and a take has none by construction — calling it here
    /// would be a silent no-op that looked wired.
    ///
    /// ⚠ **Re-asked, because the lock was given back for the write.** A project
    /// replaced in between, or the same take landing twice at once, finds the
    /// source gone or already linked; the file that was just written for it is
    /// removed rather than left for nothing to point at.
    ///
    /// # Errors
    /// [`TakeError::NoSuchSource`] or [`TakeError::AlreadyHere`] when the
    /// source changed while the file was being written.
    pub fn take_landed(&mut self, plan: &TakePlan, landed: Landed) -> Result<(), SessionError> {
        let written_to = plan.path.to_string_lossy().into_owned();
        let still_missing = self.project.audio_source(plan.id).map(|source| {
            source.path.is_none() && !source.embedded && source.sha256 == plan.sha256
        });
        // ⚠ The clip already points at this very file — another landing of the
        // same take got there first (#14).
        let linked_to_it = self
            .project
            .audio_source(plan.id)
            .is_some_and(|source| source.path.as_deref() == Some(written_to.as_str()));
        match still_missing {
            Some(true) => {
                self.project.relink_audio(plan.id, written_to);
                self.relinked();
                self.moved();
                Ok(())
            }
            other => {
                // ⚠ A file this call wrote is not left behind for nothing to
                // point at; one that was already there is not ours to delete,
                // and nor is one the clip already plays.
                if landed == Landed::Written && !linked_to_it {
                    let _ = std::fs::remove_file(&plan.path);
                }
                Err(match other {
                    Some(_) => TakeError::AlreadyHere,
                    None => TakeError::NoSuchSource,
                }
                .into())
            }
        }
    }

    fn adopt(
        &mut self,
        opened: wavelyne_project::file::Opened,
        path: &Path,
        now: i64,
        read_only: bool,
    ) {
        self.project = opened.project;
        // ⛔⛔ **AN OLD FILE'S LANES ON A WIDENED CONTROL, READ ACROSS** — the owner's answer of
        // 2026-11-14 (`crate::widened`), before anything reads the project. ⚠ Left clean: it is
        // what the file always meant, and it reads the same way next time if it is not saved.
        let _ = crate::widened::read_across(&mut self.project);
        self.unknown_keys = opened.unknown_keys;
        // ⛔ CRPA20: every chunk besides the manifest, carried to the next save.
        self.chunks = opened.chunks;
        // ⛔ TASK-466: Wavelyne Grain Layers' embedded layers, decoded into the cache before
        // anything asks the disk for their files.
        let _ = crate::grain_layers::prime(&self.project, &self.chunks, crate::samples::remember);
        // ⛔ CRPA14: `manifest::read` refused structural damage and brought
        // out-of-range values inside their range; each change is named, and the
        // producer is told rather than their mix quietly sounding different.
        self.repaired = repaired_sentence(&opened.repairs);
        // ⛔⛔ **THE PERSON AT THIS MACHINE IS THE PERSON AT THIS MACHINE.**
        //
        // ⚠ **A project carries the author id of whoever saved it**, and without
        // this line every operation committed after an open was attributed to
        // *them* — so `undo`, which asks for this session's author, found
        // nothing and `Ctrl+Z` did nothing at all. ▶ Found by TASK-106's
        // two-session gate; invisible before it, because a single producer never
        // noticed the id and every test built its session from a template.
        //
        // ⛔ **This re-authors the LOG, never the operations in it.** Each
        // operation keeps the author who performed it — that is what per-author
        // undo reads, and what makes a collaborator's edits stay theirs.
        self.project.reauthor(self.author);
        self.history = History::from_log(self.project.log().operations());
        // ⛔⛔ **EVERYTHING DERIVED FROM THE PREVIOUS PROJECT GOES WITH IT.**
        //
        // ⚠ **TASK-106 added two fields and this function did not know about
        // them.** The last-writer-wins table kept the *old* project's target
        // stamps — so a peer's edit to a track in the newly opened project could
        // be refused as "superseded" by a stamp belonging to a song that is no
        // longer open — and the outbox still held operations queued against the
        // project that was just closed, which would have been broadcast as
        // though they applied to this one.
        //
        // ▶ The shape is the problem, not the two fields: `adopt` patches
        // derived state field by field, so every future one has to be
        // remembered here. Recorded in the roadmap as the deeper change —
        // construct all of it with the project rather than after it.
        // ⚠ Who each channel is stays — see [`Self::fresh_sync`].
        self.sync = self.fresh_sync();
        self.clear_outbox();
        // ⚠ **And the search's answers**, which describe the project that was just
        // closed. ▶ Found by review — this function's own comment already records
        // that it patches derived state field by field and that every new field
        // has to be remembered here; `needed` was the third and was forgotten.
        self.needed.clear();
        self.saved_mark = Some(self.project.log().mark());
        self.path = Some(path.to_path_buf());
        self.read_only = read_only;
        self.recent.touch(path, self.project.name(), now);
        // ⛔ **ATTACH, never reset.** Resetting here discarded the journal of the
        // project that had just been opened — so opening a project after a crash
        // destroyed the very recovery it was about to be offered. ⚠ Found by
        // `a_crash_is_recovered_to_the_last_operation_and_only_when_accepted`,
        // and by nothing else: every piece worked, and the seam threw the
        // recovery away between them.
        // ⚠ A file's project journals under the file's name — #5.
        self.room_journal = None;
        self.attach_journal();
        // ⛔⛔ **AND THE OFFER IS MADE NOW, ON THE WAY IN** — CRPA1. ▶ It used to
        // be asked for only when the File menu mounted, so a project opened
        // later never showed its journal's work — and the next save deleted it.
        self.offer = self.compute_offer();
        self.moved();
        self.replaced();
    }

    /// Takes the recovery offer, if there is one for this project.
    ///
    /// ⛔ **Offered, never applied.** [`Self::accept_recovery`] is a separate,
    /// deliberate act — replaying a journal over somebody's saved file without
    /// asking is the version of this feature that destroys work.
    #[must_use]
    pub fn recovery_offer(&self) -> Option<RecoveryOffer> {
        self.offer.clone()
    }

    /// ⛔ **Measures the offer against the journal and the project as they are
    /// now.** ⚠ A journal read and a project clone, so it runs at the doors that
    /// replace the project and at a save — never per summary.
    fn compute_offer(&self) -> Option<RecoveryOffer> {
        // ⚠ A read-only session cannot take one — `accept_recovery` refuses —
        // and an offer with no way to accept it is a dialog that cannot close.
        if !self.may_edit() {
            return None;
        }
        let recovery = self.pending_recovery()?;
        Some(RecoveryOffer {
            name: recovery.recovered.name().to_owned(),
            path: self.path.as_ref().map(|p| p.to_string_lossy().into_owned()),
            replayed: recovery.replayed as u32,
            ended_mid_record: recovery.ended_mid_record,
            skipped: recovery.skipped as u32,
            // ⚠ An orphan's journal is not the one named for this project.
            from_unsaved_session: self
                .journal_dir
                .as_ref()
                .is_some_and(|dir| recovery.journal_path != self.journal_path(dir)),
        })
    }

    fn pending_recovery(&self) -> Option<Recovery> {
        #[cfg(test)]
        REPLAYS.with(|count| count.set(count.get() + 1));
        let dir = self.journal_dir.as_ref()?;
        let path = self.journal_path(dir);
        // ⚠ **The journal is measured before the project is cloned.**
        // `attach_journal` creates the file on every launch, so the ordinary
        // no-crash path — every launch — used to pay a whole-project deep copy to
        // be told `None`.
        //
        // ⚠ **Its LENGTH, not a parse.** A journal with no record in it is
        // either empty on disk — its header is still in the writer's buffer — or
        // the header and nothing else, and `journal::read` finds nothing to
        // recover in either. Anything longer goes to `recover`, which parses it
        // once and answers `None` for everything the old full-parse gate
        // turned away: a file that is not a journal, or one whose records are
        // all torn.
        let header =
            (journal::MAGIC.len() + std::mem::size_of_val(&journal::JOURNAL_VERSION)) as u64;
        if std::fs::metadata(&path).is_ok_and(|meta| meta.is_file() && meta.len() > header) {
            if let Some(recovery) = journal::recover(self.project.clone(), &path)
                .ok()
                .flatten()
                .filter(worth_offering)
            {
                return Some(recovery);
            }
        }
        // ⛔⛔ **AND ONLY THEN THE ORPHAN.** This project's own journal always
        // wins: a producer who opened the file they were working on must be
        // offered THAT work, never another session's.
        self.pending_orphan(dir)
    }

    /// The half of recovery that used to reach nobody — OWNER-C2.
    ///
    /// ⛔⛔ **A journal is named `<project id>.wavelynejournal`, and a session
    /// that was NEVER SAVED has no file to reopen** — so the next launch mints a
    /// brand-new project with a brand-new id and never looks for it. ▶ The work
    /// was on the disk the whole time and nothing offered it, and that is
    /// precisely the producer who has been working since lunch without saving.
    ///
    /// ⛔ **Only to a session that has not started work of its own.** The offer
    /// means *there is work here that is not yours*, and putting that in front of
    /// somebody halfway through a take would be an interruption rather than a
    /// rescue. ⚠ `is_fresh` is the test because it asks the FILE rather than a
    /// flag: nothing has been appended to this launch's journal yet.
    fn pending_orphan(&self, dir: &Path) -> Option<Recovery> {
        if self.path.is_some() {
            return None;
        }
        if !self
            .journal
            .as_ref()
            .is_some_and(wavelyne_project::journal::Journal::is_fresh)
        {
            return None;
        }
        let keep = self.journal_path(dir);
        let orphan = journal::newest_orphan(dir, &keep, SystemTime::now())?;
        // ⛔ Not the session File ▸ New just left — #17, see [`Self::start_over`].
        if self.passed_over.contains(&orphan) {
            return None;
        }
        journal::recover(self.project.clone(), &orphan)
            .ok()
            .flatten()
            .filter(worth_offering)
    }

    /// Accepts the recovery. ⚠ The `.wavelyne` on disk is untouched until a save.
    pub fn accept_recovery(&mut self) -> bool {
        // ⛔ The guard this method did not have. It replaces the project
        // wholesale, so a read-only session accepting a recovery would be the
        // largest edit in the product going through the one door with no lock.
        if !self.may_edit() {
            return false;
        }
        let Some(recovery) = self.pending_recovery() else {
            // ⚠ The offer no longer stands — say so rather than leave it up.
            self.offer = None;
            self.moved();
            return false;
        };
        self.project = recovery.recovered;
        // ⛔⛔ A journal an older build wrote holds a snapshot at the ranges it had — read across
        // like a file (`crate::widened`). ⚠ One this build wrote is already at its version.
        let _ = crate::widened::read_across(&mut self.project);
        // ⚠ An orphan's journal carries the author of the session that crashed.
        self.project.reauthor(self.author);
        self.history = History::from_log(self.project.log().operations());
        // ⛔⛔ **AND WHAT WAS DERIVED FROM THE PROJECT IT REPLACED** — F1, final
        // review of 2026-09-25 (B #11). ▶ The last-writer-wins table kept the
        // stamps of the project before the recovery, and the outbox kept edits
        // queued against it: accepted inside a room, a peer's edit older than
        // the recovered log overwrote it here only, and those queued edits were
        // sent as though they applied to this one. The same two lines `adopt`
        // and `adopt_snapshot` carry.
        self.sync = self.fresh_sync();
        self.clear_outbox();
        // ⛔ Dirty by construction: the recovered work is NOT in the file, and
        // saying otherwise would let a producer quit and lose it a second time.
        self.saved_mark = None;
        // ⚠ Answered.
        self.offer = None;
        self.moved();
        self.replaced();
        // ⚠ The handle first — see `reset_journal`.
        self.journal = None;
        let _ = journal::discard(&recovery.journal_path);
        self.attach_journal();

        // ⛔⛔ **THE WINDOW BETWEEN ACCEPTING AND THE NEXT EDIT, WHICH THIS
        // METHOD USED TO LEAVE WIDE OPEN.**
        //
        // ▶ Accepting adopts the recovered project, marks it dirty — it is in no
        // file — and **deletes the journal that was holding it**. The fresh
        // journal `attach_journal` opens is EMPTY, and nothing writes to it until
        // the producer's next edit. ⛔ A crash in that gap loses the work a
        // second time, having just destroyed the one copy that survived the
        // first crash.
        //
        // ⛔ **It is worst for an orphan** — OWNER-C2 — because a never-saved
        // session has no `.wavelyne` to fall back to at all: the loss is total
        // rather than a fall back to the last save. ⚠ And the producer has just
        // been told their work is safe, which is when they are least likely to
        // save immediately.
        //
        // ✅ So the recovered state is written down AT ONCE, and flushed: a
        // snapshot is exactly what makes a journal stand on its own, which is
        // the same property `newest_orphan` requires of one.
        if let Some(journal) = &mut self.journal {
            let _ = journal.snapshot(&self.project);
            // ⚠ Buffered is not written. `snapshot` goes through the same
            // `BufWriter` every append does, so without this the bytes sit in
            // memory — which is the exact thing this block exists to stop.
            let _ = journal.flush(FlushReason::DialogClosed);
        }
        true
    }

    /// Throws the recovery away. ⛔ Discard means discard.
    pub fn discard_recovery(&mut self) -> bool {
        // ⛔⛔ **THE PATH THAT WAS OFFERED, NOT THE ONE NAMED FOR THIS PROJECT.**
        // ▶ An orphan's journal belongs to a different project id, so recomputing
        // the path here deletes the WRONG file: the orphan survives and is
        // offered again on the next launch, while this launch's own empty journal
        // goes instead. ⚠ Discard is the gesture a producer uses to make an offer
        // stop coming back, so getting this wrong makes it come back for ever.
        let Some(recovery) = self.pending_recovery() else {
            // ⚠ Nothing left to discard is still an answer: the offer goes.
            self.offer = None;
            self.moved();
            return false;
        };
        // ⚠ The handle first — see `reset_journal`.
        self.journal = None;
        let gone = journal::discard(&recovery.journal_path).is_ok();
        self.attach_journal();
        self.offer = None;
        self.moved();
        gone
    }

    /// Flushes the journal. ⚠ Called at the boundaries [`FlushReason`] names.
    pub fn flush(&mut self, reason: FlushReason) {
        if let Some(journal) = &mut self.journal {
            let _ = journal.flush(reason);
        }
    }

    /// Saves the current project as the default session.
    ///
    /// ⛔ Never clips and never audio — see [`Template::from_project`].
    #[must_use]
    pub fn as_default_template(&self) -> Template {
        Template::from_project(&self.project)
    }

    /// ⛔ **Where THIS session journals** — the name of the project's id for a
    /// project opened from a file or made here, and a name of its own for a
    /// copy that arrived from a room (#5, see [`Self::room_journal`]).
    fn journal_path(&self, dir: &Path) -> PathBuf {
        self.room_journal
            .clone()
            .unwrap_or_else(|| journal::journal_path_in(dir, &self.project))
    }

    /// Opens this project's journal **without touching what is in it**.
    ///
    /// ⚠ The journal is opened in append mode, so an existing one — which
    /// belongs to a session that did not close cleanly — is preserved for the
    /// recovery offer.
    fn attach_journal(&mut self) {
        // ⚠ Dropped first. On Windows an open handle keeps the file, so a
        // handle left over from the previous project would leak.
        self.journal = None;
        let Some(dir) = self.journal_dir.clone() else {
            return;
        };
        let path = self.journal_path(dir.as_path());
        self.journal = Journal::open(&path).ok();
        // ⚠ Every launch creates one of these, and a session closed without
        // saving leaves it behind. ⛔ Only provably-empty ones go, and never
        // this one — see `journal::sweep_empty`.
        let _ = journal::sweep_empty(dir.as_path(), &path);
    }

    /// Throws this project's journal away and starts a new one.
    ///
    /// ⛔ **Only where the `.wavelyne` on disk now holds everything the journal
    /// did** — after a save, or after the producer accepted or discarded a
    /// recovery. Anywhere else this destroys work.
    ///
    /// ⚠ The handle is dropped **before** the file is removed. On Windows a file
    /// with an open handle cannot be deleted, so the order is load-bearing
    /// rather than tidy.
    fn reset_journal(&mut self) {
        self.journal = None;
        if let Some(dir) = self.journal_dir.clone() {
            let path = self.journal_path(dir.as_path());
            let _ = journal::discard(&path);
        }
        self.attach_journal();
    }

    fn journal_append(&mut self, operation: &Operation) {
        // ⛔ **An orphan is offered only to a session that has not started work
        // of its own** — see [`Self::pending_orphan`]. ▶ The offer is held now
        // (CRPA1) rather than re-asked, so the first piece of this session's own
        // work withdraws it: putting *somebody else's* session in front of a
        // producer halfway through a take is an interruption, not a rescue. ⚠ An
        // offer of THIS project's own crashed work stays until it is answered.
        if self
            .offer
            .as_ref()
            .is_some_and(|offer| offer.from_unsaved_session)
        {
            self.offer = None;
        }
        // ⛔⛔ **A SNAPSHOT FIRST, FOR A PROJECT THAT HAS NEVER BEEN SAVED.**
        // ▶ `journal::newest_orphan` only offers a journal carrying its own
        // snapshot, because an orphan has no saved file to replay onto. This is
        // what puts one there — once, on the first edit of an unsaved session,
        // while the project is still a bare template and a snapshot costs almost
        // nothing.
        //
        // ⚠ **Not at attach time**, deliberately: a launch nobody edits must
        // leave a zero-length journal so `journal::sweep_empty` can clear it.
        // Snapshotting on attach would leave one un-sweepable file per launch,
        // for ever — the exact litter that function exists to stop.
        //
        // ⛔ **And for a room's copy, saved or not** — #5. Its journal is named
        // for nothing on disk, so it is only ever recovered as an orphan, and an
        // orphan must carry its own snapshot.
        if (self.path.is_none() || self.room_journal.is_some())
            && self
                .journal
                .as_ref()
                .is_some_and(wavelyne_project::journal::Journal::is_fresh)
        {
            if let Some(journal) = &mut self.journal {
                let _ = journal.snapshot(&self.project);
            }
        }
        let due = match &mut self.journal {
            Some(journal) => journal.append(operation).unwrap_or(false),
            None => false,
        };
        if due {
            // ⚠ **No clone.** `journal` and `project` are disjoint fields, so
            // this borrow-checks — and the clone it replaces deep-copied every
            // track, clip, note and logged operation, twice a minute during a
            // drag, purely to dodge a borrow that was never a conflict.
            if let Some(journal) = &mut self.journal {
                let _ = journal.snapshot(&self.project);
            }
        }
    }
}

/// ⛔⛔ **ONE TAKE'S PATH, IF THIS MACHINE MAY SEND IT** — SEC-F1, security
/// review of 2026-09-24.
///
/// ⛔⛔ **`is_local_file` BEFORE `canonicalize`, AND THAT ORDER IS THE FIX.**
/// ▶ `AudioSource.path` comes out of a `.wavelyne` or a peer's operation, so it
/// can name `\\host\share\take.wav`. On Windows the first `canonicalize`,
/// `metadata` or open of one is a network request the SMB redirector
/// authenticates on its own — and hosting a room with such a project put this
/// producer's NetNTLMv2 hash on the wire to whoever named the share. ⚠ Asked of
/// the path's SHAPE, which touches nothing; a UNC, a device path and a relative
/// path never reach the disk at all.
///
/// Then the old rule: canonicalised, it must sit inside this machine's takes
/// folder, so `Takes/../..` and a symlink out answer like any path outside.
/// Answers the CANONICAL path — the one that was checked is the one to read.
fn contained_take(
    path: &str,
    root: &Path,
    canonical: impl Fn(&Path) -> Option<PathBuf>,
) -> Option<PathBuf> {
    let path = Path::new(path);
    if !wavelyne_explorer::peaks::is_local_file(path) {
        return None;
    }
    canonical(path).filter(|found| found.starts_with(root))
}

/// ⛔ **The takes that may travel, each with the canonical path that was
/// checked** — TASK-106D, SEC-F1. ⚠ Disk I/O (a `canonicalize` per take), so a
/// caller holding the session lock hands in [`Session::recorded_takes`] and
/// calls this after giving it back.
///
/// ⚠ Sorted by id, so the order two machines send in is the order a gate can
/// assert rather than whatever a map happened to iterate in.
#[must_use]
pub fn sendable_takes(
    recorded: &[(AudioSourceId, String)],
    takes_dir: &Path,
) -> Vec<(AudioSourceId, PathBuf)> {
    let Ok(root) = takes_dir.canonicalize() else {
        return Vec::new();
    };
    let mut found: Vec<(AudioSourceId, PathBuf)> = recorded
        .iter()
        .filter_map(|(id, path)| {
            contained_take(path, &root, |candidate| candidate.canonicalize().ok())
                .map(|checked| (*id, checked))
        })
        .collect();
    found.sort_by_key(|(id, _)| *id);
    found
}

/// ⛔ **The canonical path of ONE take this machine may send.**
///
/// # Errors
/// [`TakeError::NoSuchSource`] when the id is not one of them.
pub fn sendable_take(
    recorded: &[(AudioSourceId, String)],
    id: AudioSourceId,
    takes_dir: &Path,
) -> Result<PathBuf, TakeError> {
    let one: Vec<(AudioSourceId, String)> = recorded
        .iter()
        .filter(|(each, _)| *each == id)
        .cloned()
        .collect();
    sendable_takes(&one, takes_dir)
        .into_iter()
        .next()
        .map(|(_, path)| path)
        .ok_or(TakeError::NoSuchSource)
}

/// ⛔ **A take's bytes, bounded before they are read.**
///
/// ⛔ **The size is asked before the bytes are read**, not after: reading a
/// file to find out it was too big is how a bound becomes an allocation
/// somebody else chose. ▶ `metadata` is one syscall. ⚠ Disk I/O — never under
/// the session lock (CRT5).
///
/// # Errors
/// [`TakeError::TooLarge`], or [`TakeError::NotWritten`] carrying the reader's
/// own sentence.
pub fn read_take(path: &Path) -> Result<Vec<u8>, TakeError> {
    let size = std::fs::metadata(path)
        .map_err(|error| TakeError::NotWritten(error.to_string()))?
        .len();
    if size > crate::takewire::MAX_TAKE_BYTES as u64 {
        return Err(TakeError::TooLarge {
            got: usize::try_from(size).unwrap_or(usize::MAX),
            limit: crate::takewire::MAX_TAKE_BYTES,
        });
    }
    std::fs::read(path).map_err(|error| TakeError::NotWritten(error.to_string()))
}

/// ⛔⛔ **THE MIDDLE STEP OF A PEER'S TAKE: THE DISK** — TASK-106D, CRT5, CRS1,
/// and #14 (sync/session review of 2026-09-25).
///
/// - ⛔⛔ **Written under a name of its own first, and only then given the
///   take's** — #14. ▶ The bytes went straight to the final name, so a crash
///   half way left half a take there, and every later attempt found "a
///   different file" under that name and refused, for good. ⚠ The partial is
///   written (`create_new`), synced and hashed; only a verified recording is
///   ever placed under the take's name.
/// - **Placed with a hard link, which never replaces anything** — not a
///   peer's second attempt, not two peers, not a collision. ⚠ A file system
///   with no hard links (FAT, exFAT) renames, after asking whether the name is
///   free.
/// - ⛔⛔ **The audio is hashed and must match what the project records.**
///   `AudioSource::sha256` is over the sample **data**, so this is
///   `data_sha256` and not a hash of the file. ▶ Without it a peer substitutes
///   their own audio for a clip in somebody else's arrangement.
/// - **A file that fails any of it is removed** (CRS1). A refusal leaves the
///   takes folder exactly as it was.
/// - ⛔ **A file already there that IS the recording is kept and linked**
///   (CRS1) — a guest rejoining holds every take from last time, and refusing
///   those struck the host out of the room.
/// - ⛔ **Only this recording's own unfinished beginning is ever replaced** —
///   what the writer before #14 left when it was cut short. ⚠ Any other file
///   under the name is refused as before: a project saved from an earlier room
///   may still play it, and replacing it would put other audio in that song.
///
/// ⚠ Runs with the session lock given back: up to 32 MiB written and hashed.
///
/// # Errors
/// [`TakeError::NoTakesFolder`] and [`TakeError::NotWritten`] (this machine's
/// own disk), or [`TakeError::NotThatTake`] (the peer's bytes).
pub fn write_take(plan: &TakePlan, bytes: &[u8], takes_dir: &Path) -> Result<Landed, TakeError> {
    std::fs::create_dir_all(takes_dir).map_err(|_| TakeError::NoTakesFolder)?;
    // ⚠ Hashed, never trusted by name: the name is ours, the bytes in it may
    // be anything. ▶ A rejoin holds the take already, and writes nothing.
    if is_the_take(&plan.path, plan.sha256) {
        return Ok(Landed::AlreadyThere);
    }
    sweep_stale_partials(&plan.path, takes_dir);

    let partial = partial_path(&plan.path);
    if let Err(error) = write_partial(&partial, bytes) {
        let _ = std::fs::remove_file(&partial);
        return Err(TakeError::NotWritten(error.to_string()));
    }
    // ⛔⛔ **HASHED FROM THE FILE THAT LANDED, NOT FROM THE BUFFER.** ⚠ It is
    // the same read the arrangement will make, through the same decoder, so
    // bytes this build cannot open as audio are refused here rather than
    // drawing as a clip that plays nothing.
    if !is_the_take(&partial, plan.sha256) {
        // ⚠ A refusal leaves nothing behind: a peer must not be able to fill a
        // producer's disk with files their project never points at.
        let _ = std::fs::remove_file(&partial);
        return Err(TakeError::NotThatTake);
    }
    let landed = settle_take(&partial, plan, bytes);
    let _ = std::fs::remove_file(&partial);
    landed
}

/// ⚠ How old a partial must be before it is taken for a crash's leftovers
/// rather than a write still in flight. A 32 MiB take lands in seconds.
const STALE_PARTIAL: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// Whether the audio in `path` is the recording `sha256` names.
fn is_the_take(path: &Path, sha256: [u8; 32]) -> bool {
    wavelyne_explorer::peaks::data_sha256(path).ok().flatten() == Some(sha256)
}

/// ⚠ A partial's name: the take's own, then this process and a count, so two
/// landings of the same take at once never write into each other's file.
fn partial_path(target: &Path) -> PathBuf {
    static WRITES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let count = WRITES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut name = target
        .file_name()
        .map(std::ffi::OsStr::to_os_string)
        .unwrap_or_default();
    name.push(format!(".{}-{count}.partial", std::process::id()));
    target.with_file_name(name)
}

/// The bytes, in a file nothing else has, on the platter before it is named.
fn write_partial(partial: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(partial)?;
    file.write_all(bytes)?;
    // ⚠ Synced BEFORE it is given the take's name: a power cut must not leave
    // that name on a file whose bytes never reached the disk.
    file.sync_all()
}

/// ⛔ **Gives a verified partial the take's name**, never replacing a file that
/// is not this recording's own unfinished beginning. ⚠ Twice at most: a name
/// that frees up and is taken again in between was taken by another landing.
fn settle_take(partial: &Path, plan: &TakePlan, bytes: &[u8]) -> Result<Landed, TakeError> {
    for _ in 0..2 {
        match place_take(partial, &plan.path) {
            Ok(()) => return Ok(Landed::Written),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                if is_the_take(&plan.path, plan.sha256) {
                    return Ok(Landed::AlreadyThere);
                }
                if !is_cut_short(&plan.path, bytes) {
                    return Err(TakeError::NotWritten(
                        "a different file already has this take's name in the takes folder"
                            .to_owned(),
                    ));
                }
                // ⛔ This recording's own beginning, cut short — the one file
                // under the take's name that may go.
                let _ = std::fs::remove_file(&plan.path);
            }
            Err(error) => return Err(TakeError::NotWritten(error.to_string())),
        }
    }
    Err(TakeError::NotWritten(
        "the take's name would not come free in the takes folder".to_owned(),
    ))
}

/// ⚠ A hard link fails on an existing name rather than replacing it. Without
/// hard links, a rename — after asking whether the name is free.
fn place_take(partial: &Path, target: &Path) -> std::io::Result<()> {
    match std::fs::hard_link(partial, target) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Err(error),
        Err(_) if target.exists() => Err(std::io::ErrorKind::AlreadyExists.into()),
        Err(_) => std::fs::rename(partial, target),
    }
}

/// ⛔ **Whether `path` holds the first bytes of this very recording and no
/// more** — what a write cut short by a crash leaves. ⚠ Byte for byte, so
/// nothing that is anybody else's audio can pass for it.
fn is_cut_short(path: &Path, bytes: &[u8]) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return false;
    };
    if !meta.is_file() || meta.len() >= bytes.len() as u64 {
        return false;
    }
    std::fs::read(path).is_ok_and(|there| bytes.starts_with(&there))
}

/// ⚠ **The partials of THIS take that a crash left behind**, older than any
/// write still in flight. Never anything but this take's own partials.
fn sweep_stale_partials(target: &Path, takes_dir: &Path) {
    let Some(stem) = target.file_name().and_then(std::ffi::OsStr::to_str) else {
        return;
    };
    let prefix = format!("{stem}.");
    let Ok(entries) = std::fs::read_dir(takes_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !(name.starts_with(&prefix) && name.ends_with(".partial")) {
            continue;
        }
        let stale = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .is_ok_and(|at| {
                SystemTime::now()
                    .duration_since(at)
                    .is_ok_and(|age| age > STALE_PARTIAL)
            });
        if stale {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
thread_local! {
    /// ⚠ Tests only: how many times this thread measured a recovery offer
    /// against a journal — a replay onto a whole-project copy (#18).
    static REPLAYS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// ⛔ **What a repaired open says to the producer**, or `None` when nothing
/// was repaired — CRPA14.
fn repaired_sentence(repairs: &[String]) -> Option<String> {
    if repairs.is_empty() {
        return None;
    }
    Some(format!(
        "Wavelyne repaired this project as it opened: {}.",
        repairs.join("; ")
    ))
}

/// Reads the recent-projects list from Wavelyne's data directory.
#[must_use]
pub fn read_recent() -> RecentProjects {
    store::read_document(RECENT_FILE)
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Writes the recent-projects list.
pub fn write_recent(recent: &RecentProjects) {
    if let Ok(text) = serde_json::to_string_pretty(recent) {
        let _ = store::write_document(RECENT_FILE, &text);
    }
}

/// ⛔⛔ **THIS PRODUCER'S STABLE AUTHOR ID**, minted on first use.
///
/// ⚠ **Written back the first time**, so every later launch is the same author —
/// see [`AUTHOR_FILE`] for the three things that were broken without it.
///
/// ⚠ A damaged or unreadable file mints a fresh one rather than refusing to
/// start. The cost is one lost undo stack; the alternative is a DAW that will
/// not open.
#[must_use]
pub fn read_author() -> AuthorId {
    if let Some(author) = store::read_document(AUTHOR_FILE)
        .and_then(|text| serde_json::from_str::<AuthorId>(&text).ok())
    {
        return author;
    }
    let author = AuthorId::new();
    if let Ok(text) = serde_json::to_string(&author) {
        let _ = store::write_document(AUTHOR_FILE, &text);
    }
    author
}

/// The producer's own default session, or Wavelyne's factory one.
///
/// ⚠ A default that fails to parse falls back to the factory rather than
/// refusing to start. A DAW that will not open because a template file was
/// damaged is the failure TASK-041A names.
#[must_use]
pub fn read_template() -> Template {
    store::read_document(TEMPLATE_FILE)
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(Template::factory)
}

/// Saves a template as the default session.
pub fn write_template(template: &Template) -> bool {
    serde_json::to_string_pretty(template)
        .ok()
        .and_then(|text| store::write_document(TEMPLATE_FILE, &text).ok())
        .is_some()
}

/// ⛔ *Reset to the factory default* — deletes the producer's own.
pub fn reset_template() -> bool {
    store::data_dir()
        .map(|dir| {
            let path = dir.join(TEMPLATE_FILE);
            if path.is_file() {
                std::fs::remove_file(&path).is_ok()
            } else {
                true
            }
        })
        .unwrap_or(false)
}

/// Where journals live. ⚠ In Wavelyne's data directory, not beside the project —
/// see [`journal::journal_path_in`].
#[must_use]
pub fn journal_dir() -> Option<PathBuf> {
    store::sub_dir("Journals")
}

/// ⛔ **A journal name no file's project uses, for one adoption of a room's
/// project** — #5. See [`Session::room_journal`].
///
/// ⚠ The project's id stays at the front so a person looking in the folder can
/// tell whose it is; the journal's own extension stays so the sweep and
/// the orphan scan still see it. ⚠ Unique per adoption — the clock and a
/// process-wide count — so a rejoin never reopens, appends to or deletes last
/// session's.
fn room_journal_path(dir: &Path, project: &Project) -> PathBuf {
    static ADOPTIONS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let count = ADOPTIONS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos());
    dir.join(format!(
        "{}.room-{nanos:x}-{count}.{}",
        project.id(),
        wavelyne_project::journal::EXTENSION
    ))
}

/// ⛔⛔ **WHAT THE SEAM COURIER CARRIES, AND IT NEVER GOES BACKWARDS** — #12,
/// sync/session review of 2026-09-25.
///
/// ▶ `main.rs`'s `with_session` publishes a body's serial after giving the
/// session lock back, so two bodies finishing out of order put the OLDER serial
/// on the meter snapshot last — and a window that had already absorbed the newer
/// one read the courier as nothing new, and never re-read the change it missed.
/// ⚠ The larger of what is there and what this body moved to. Four bytes,
/// saturating: a session that made four billion changes has other problems.
#[must_use]
pub fn publishable(published: u32, serial: u64) -> u32 {
    published.max(u32::try_from(serial).unwrap_or(u32::MAX))
}

/// ⛔⛔ **WHAT BECAME OF A PEER'S INTRODUCTION** — CRB5, #16 (sync/session
/// review of 2026-09-25).
///
/// ▶ `sync_introduce` answered with `Admitted`, which carries no author, so the
/// page keyed the pair by the text the peer sent. ⚠ Rust takes a braced, `urn:`
/// or upper-case UUID and binds the canonical one — and every lookup by the id
/// the log carries (the Split Sheet's names, a battle's seats) then missed that
/// peer. ⛔ The author comes back as THIS machine spells it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Introduced {
    /// ⛔ The author the channel is now bound to, canonical — when it was taken.
    pub author: Option<String>,
    /// ⛔ **A sentence, and the peer is to blame for it.** ⚠ A strike.
    pub refused: Option<String>,
    /// ⚠ **A sentence, and the peer is NOT to blame.** Never a strike.
    pub failed: Option<String>,
}

impl Introduced {
    /// ✅ Taken: the channel speaks for `author`.
    #[must_use]
    pub fn taken(author: AuthorId) -> Self {
        Self {
            author: Some(author.to_string()),
            ..Self::default()
        }
    }

    /// ⛔ The peer lied or sent nonsense — a strike.
    #[must_use]
    pub fn refused(why: String) -> Self {
        Self {
            refused: Some(why),
            ..Self::default()
        }
    }

    /// ⚠ This machine could not take it. Not the peer's doing.
    #[must_use]
    pub fn failed(why: String) -> Self {
        Self {
            failed: Some(why),
            ..Self::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_project::ops;
    use wavelyne_project::track::{Track, TrackKind};

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join("wavelyne-session-tests")
            .join(name);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    fn fresh_session(dir: &Path) -> Session {
        Session::new(
            AuthorId::new(),
            &Template::factory(),
            0,
            Some(dir.join("journals")),
        )
    }

    /// ⛔ **The relink count survives File ▸ New** — A2-5's follow-up. ▶ Its
    /// note says it is never reset, as the serial is not, and `start_over`
    /// built a fresh session and carried the serial but not the count.
    #[test]
    fn the_relink_count_survives_file_new() {
        let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
        let source = wavelyne_project::AudioSource {
            id: AudioSourceId::new(),
            name: "kick".to_owned(),
            path: None,
            embedded: false,
            channels: 1,
            sample_rate: 44_100,
            frames: 3,
            peaks_chunk: None,
            sha256: [7; 32],
            need: Some(wavelyne_project::Need {
                pack: Some("House Pack".to_owned()),
                file: "kick.wav".to_owned(),
            }),
            recorded: false,
        };
        let id = source.id;
        session
            .commit(ops::add_audio_source(source), 1)
            .expect("the source is valid")
            .expect("and it changed something");
        session.apply_relink(crate::relink::Search::from([(
            id,
            crate::relink::Found::Same(PathBuf::from("kick.wav")),
        )]));
        assert_eq!(session.relinks, 1, "the fixture's relink was not counted");

        session.start_over(&Template::factory(), 2);
        assert_eq!(
            session.relinks, 1,
            "⛔ File ▸ New reset the relink count, which its note says never happens"
        );
    }

    #[test]
    fn a_new_session_opens_the_template_and_is_not_dirty() {
        // ⚠ Prompting to save an untouched *New Project* on quit is the
        // behaviour every DAW gets complaints about.
        let dir = scratch("fresh");
        let session = fresh_session(&dir);
        assert_eq!(session.project().track_count(), 4);
        assert!(!session.dirty());
        assert!(!session.summary().can_undo);
    }

    #[test]
    fn one_edit_makes_it_dirty_and_a_save_makes_it_clean() {
        let dir = scratch("dirty");
        let mut session = fresh_session(&dir);
        let path = dir.join("song.wavelyne");

        session
            .commit(ops::add_track(Track::new(TrackKind::Audio, "Vocal")), 1)
            .unwrap();
        assert!(session.dirty());

        session.save_as(&path, 2).unwrap();
        assert!(!session.dirty());
        assert_eq!(session.summary().path.as_deref(), path.to_str());
    }

    /// The hosted plugin [`a_track_with_a_plugin`] carries.
    fn the_reverb() -> wavelyne_project::track::DeviceKind {
        wavelyne_project::track::DeviceKind::Clap {
            identity: wavelyne_project::track::PluginIdentity {
                uid: "com.example.reverb".to_owned(),
                name: "Reverb".to_owned(),
                vendor: "Example".to_owned(),
                version: "1".to_owned(),
            },
        }
    }

    /// A track carrying one hosted plugin, and that plugin's id.
    fn a_track_with_a_plugin() -> (Track, wavelyne_project::id::DeviceId) {
        use wavelyne_project::track::{Device, Domain};
        let mut track = Track::new(TrackKind::Audio, "Vocal");
        let device = Device {
            id: wavelyne_project::id::DeviceId::new(),
            kind: the_reverb(),
            domain: Domain::Audio,
            enabled: true,
            state: b"as it was saved".to_vec(),
            params: Vec::new(),
            samples: Vec::new(),
            group: None,
            preset_name: None,
            latency_samples: 0,
        };
        let id = device.id;
        track.chain.devices.push(device);
        (track, id)
    }

    /// ⛔⛔ **IT3 — A PLUGIN'S STATE CAPTURED AT SAVE IS NOBODY'S UNDO STEP.**
    ///
    /// ▶ Committed as the producer, every Save would leave a *"Undo: change
    /// track"* the producer never made, and pressing it would put the plugin's
    /// old state back into the project while the plugin kept the new one.
    ///
    /// ⚠ **Changed by H1 (review item 3), and said so**: this drove
    /// `commit_unattributed`, which kept the capture off the undo stack and out
    /// of the room — and put a whole-track copy in the log per save. The
    /// capture is `keep_plugin_states` now, and the same three promises hold
    /// with nothing in the log at all.
    #[test]
    fn a_plugin_state_captured_at_save_is_nobodys_undo_step() {
        let dir = scratch("unattributed");
        let mut session = fresh_session(&dir);
        let (track, device) = a_track_with_a_plugin();
        let track_id = track.id;
        session.commit(ops::add_track(track), 1).unwrap();
        let depth = session.history.undo_depth(session.author());
        let logged = session.project().log().operations().len();
        // ⚠ In a room, so a broadcast would have somewhere to go.
        session.set_sharing(true);
        let _ = session.drain_outbox();

        let kept = session.keep_plugin_states(vec![(
            track_id,
            device,
            the_reverb(),
            b"what the plugin holds now".to_vec(),
        )]);

        assert_eq!(kept, 1);
        let stored = &session.project().track(track_id).unwrap().chain.devices[0].state;
        assert_eq!(stored.as_slice(), b"what the plugin holds now");
        assert_eq!(
            session.history.undo_depth(session.author()),
            depth,
            "the captured state landed on the producer's undo stack"
        );
        assert_eq!(
            session.project().log().operations().len(),
            logged,
            "the captured state went into the operation log"
        );
        assert!(
            session.drain_outbox().is_empty(),
            "one machine's plugin state was broadcast to the room"
        );
    }

    /// ⛔⛔ **IT3 — CAPTURED BEFORE THE SAVE, SO A SAVE LEAVES IT CLEAN.**
    ///
    /// ⚠ The order is the whole of it: a capture committed AFTER the save
    /// records its baseline is a change the file does not have, and the title
    /// bar would show unsaved work the instant Save returned.
    #[test]
    fn a_state_captured_before_saving_leaves_the_project_clean() {
        let dir = scratch("captured-clean");
        let mut session = fresh_session(&dir);
        let path = dir.join("song.wavelyne");
        let (track, device) = a_track_with_a_plugin();
        let track_id = track.id;
        session.commit(ops::add_track(track), 1).unwrap();
        session.save_as(&path, 2).unwrap();
        assert!(!session.dirty());

        // What `project_save` does: capture, THEN save.
        // ⚠ H1, review item 3: a capture is a report from the plugin, not an
        // edit — it no longer makes the project dirty on its own (it used to,
        // through `commit_unattributed`, until the save that followed it).
        session.keep_plugin_states(vec![(
            track_id,
            device,
            the_reverb(),
            b"turned a knob in the plugin's window".to_vec(),
        )]);
        assert!(session.save(4).unwrap());
        assert!(
            !session.dirty(),
            "a Save that captured the plugins' state still shows unsaved work"
        );
        let mut reopened = fresh_session(&dir);
        reopened.open(&path, 5).unwrap();
        assert_eq!(
            reopened.project().track(track_id).unwrap().chain.devices[0].state,
            b"turned a knob in the plugin's window",
            "the captured state did not reach the file"
        );
    }

    /// ⚠ **What `capture_states_of` in `main.rs` does with what a plugin
    /// answered** — so the gate below drives the same door the application does.
    ///
    /// ⚠ H1's red run drove the door it replaced — `chain::set_state` committed
    /// through `commit_unattributed` — and the file grew from 1,582,567 to
    /// 9,455,342 bytes over five saves of a 256 KB state.
    fn capture(
        session: &mut Session,
        track: wavelyne_project::TrackId,
        device: wavelyne_project::id::DeviceId,
        state: Vec<u8>,
    ) {
        session.keep_plugin_states(vec![(track, device, the_reverb(), state)]);
    }

    /// ⛔⛔ **A PLUGIN'S STATE, SAVED AGAIN AND AGAIN, DOES NOT GROW THE FILE** —
    /// H1, review item 3.
    ///
    /// ▶ Every capture wrote a WHOLE-TRACK copy into the operation log — the
    /// track before and after, every device's state in both as a JSON array of
    /// numbers. It stayed in the `.wavelyne` for good, and in RAM twice (the
    /// log and `History::by_id`), and went to the journal under the session
    /// lock: three 5 MB plugins cost about 320 MB per save, and the file
    /// eventually passed `MAX_FILE_BYTES` and could not be opened again.
    ///
    /// ⛔ The rules this holds: nothing enters the log or the undo stack, nothing
    /// reaches the room, and a save grows the file by no more than the state
    /// itself — while the state still round-trips through the file.
    #[test]
    fn saving_a_plugins_state_again_and_again_does_not_grow_the_file() {
        let dir = scratch("state-growth");
        let mut session = fresh_session(&dir);
        let path = dir.join("song.wavelyne");
        let (track, device) = a_track_with_a_plugin();
        let track_id = track.id;
        session.commit(ops::add_track(track), 1).unwrap();
        session.set_sharing(true);
        let _ = session.drain_outbox();
        let depth = session.history.undo_depth(session.author());
        let logged = session.project().log().operations().len();
        const STATE: usize = 256 * 1024;

        capture(&mut session, track_id, device, vec![0x42; STATE]);
        session.save_as(&path, 2).unwrap();
        let first = std::fs::metadata(&path).unwrap().len();

        // The same state, saved five more times.
        for n in 0..5 {
            capture(&mut session, track_id, device, vec![0x42; STATE]);
            assert!(session.save(3 + n).unwrap());
        }
        assert_eq!(
            std::fs::metadata(&path).unwrap().len(),
            first,
            "saving an unchanged plugin state grew the file"
        );

        // A state the producer keeps changing, saved five times.
        for n in 0..5_u8 {
            capture(&mut session, track_id, device, vec![0x40 + n; STATE]);
            assert!(session.save(10 + i64::from(n)).unwrap());
        }
        let last = std::fs::metadata(&path).unwrap().len();
        assert!(
            last.abs_diff(first) <= (STATE * 4) as u64,
            "five saves of a changed {STATE}-byte state moved the file from {first} to {last} \
             bytes — more than one copy of the state"
        );
        assert_eq!(
            session.project().log().operations().len(),
            logged,
            "a plugin's state went into the operation log"
        );
        assert_eq!(
            session.history.undo_depth(session.author()),
            depth,
            "a plugin's state landed on the producer's undo stack"
        );
        assert!(
            session.drain_outbox().is_empty(),
            "one machine's plugin state was broadcast to the room"
        );
        assert!(!session.dirty(), "a Save still shows unsaved work");

        // ⚠ And it is still in the file: the whole point of capturing it.
        let mut reopened = fresh_session(&dir);
        reopened.open(&path, 20).unwrap();
        let held = &reopened.project().track(track_id).unwrap().chain.devices[0];
        assert_eq!(
            held.state,
            vec![0x44; STATE],
            "the last state did not reach the file"
        );
    }

    /// ⛔⛔ **H1, REVIEW ITEM 5 — THE DELAY A PLUGIN REPORTED IS KEPT, SAVED AND
    /// REOPENED, AND IT IS NOBODY'S EDIT.**
    ///
    /// ▶ The write-back was a broadcast, producer-owned whole-track commit on
    /// every load: dirty on open, an undo step nobody made. ⚠ The file must
    /// still carry it — a machine without the plugin compensates by it, and a
    /// reopened project is aligned before the plugin has reloaded.
    #[test]
    fn a_reported_latency_is_kept_saved_and_reopened_as_nobodys_edit() {
        let dir = scratch("latency-kept");
        let mut session = fresh_session(&dir);
        let path = dir.join("song.wavelyne");
        let (track, device) = a_track_with_a_plugin();
        let track_id = track.id;
        session.commit(ops::add_track(track), 1).unwrap();
        session.save_as(&path, 2).unwrap();
        session.set_sharing(true);
        let _ = session.drain_outbox();
        let depth = session.history.undo_depth(session.author());
        let logged = session.project().log().operations().len();

        assert!(session.keep_device_latency(track_id, device, 1_536));
        assert!(
            !session.keep_device_latency(track_id, device, 1_536),
            "an unchanged figure counted as a change"
        );
        assert!(
            !session.dirty(),
            "a reported latency made the project dirty"
        );
        assert_eq!(session.project().log().operations().len(), logged);
        assert_eq!(session.history.undo_depth(session.author()), depth);
        assert!(
            session.drain_outbox().is_empty(),
            "a latency report went to the room"
        );

        assert!(session.save(3).unwrap());
        let mut reopened = fresh_session(&dir);
        reopened.open(&path, 4).unwrap();
        assert_eq!(
            reopened.project().track(track_id).unwrap().chain.devices[0].latency_samples,
            1_536,
            "the file forgot the delay, so a reopened project is misaligned until the plugin loads"
        );
    }

    #[test]
    fn saving_puts_the_project_in_the_recent_list() {
        let dir = scratch("recent");
        let mut session = fresh_session(&dir);
        let path = dir.join("song.wavelyne");
        session.save_as(&path, 5).unwrap();

        assert_eq!(session.recent().entries.len(), 1);
        assert_eq!(session.recent().entries[0].last_opened, 5);
    }

    #[test]
    fn a_session_saves_opens_and_comes_back_the_same() {
        // ⛔ Phase 3's demoable outcome through the seam rather than through the
        // model: make changes, save, quit, reopen, everything where it was.
        let dir = scratch("round-trip");
        let mut session = fresh_session(&dir);
        let path = dir.join("song.wavelyne");

        let track = Track::new(TrackKind::Midi, "Bass");
        let track_id = track.id;
        session.commit(ops::add_track(track), 1).unwrap();
        session
            .commit(ops::rename_track(track_id, "Sub bass"), 2)
            .unwrap();
        session.save_as(&path, 3).unwrap();
        let before = session.project().clone();

        // ⚠ A second session over the same journal directory, which is what a
        // relaunch is. `session` is shadowed by the binding above, so this
        // names the helper explicitly.
        let mut reopened = fresh_session(&dir);
        reopened.open(&path, 4).unwrap();

        // ⛔⛔ **EVERYTHING BUT WHO IS SITTING AT THE MACHINE.**
        //
        // ⚠ This used to be a whole-struct `assert_eq!`, and TASK-106 made it
        // fail — correctly. `Session::adopt` now re-authors the log to the person
        // at *this* machine, because a project carries the id of whoever SAVED
        // it and inheriting that made `Ctrl+Z` do nothing after any open.
        // ▶ So the two logs deliberately differ in exactly one field, and it is
        // the one field that is a fact about the computer rather than about the
        // song. Everything else must still come back byte for byte.
        let mut expected = before.clone();
        expected.reauthor(reopened.project().author());
        assert_eq!(reopened.project(), &expected);
        assert_eq!(
            reopened.project().author(),
            reopened.author(),
            "the reopened project is authored by the person who opened it"
        );
        assert_ne!(
            reopened.project().author(),
            before.author(),
            "the saver's identity was inherited instead of replaced"
        );
        assert_eq!(reopened.project().track(track_id).unwrap().name, "Sub bass");
    }

    #[test]
    fn undo_and_redo_reach_the_project_through_the_seam() {
        let dir = scratch("undo");
        let mut session = fresh_session(&dir);

        let track = Track::new(TrackKind::Audio, "Vocal");
        let track_id = track.id;
        session.commit(ops::add_track(track), 1).unwrap();
        assert_eq!(session.project().track_count(), 5);
        assert!(session.summary().can_undo);
        assert_eq!(
            session.summary().undo_label_key.as_deref(),
            Some("op.addTrack")
        );

        session.undo(2).unwrap().unwrap();
        assert_eq!(session.project().track_count(), 4);
        assert!(session.project().track(track_id).is_none());
        assert!(session.summary().can_redo);

        session.redo(3).unwrap().unwrap();
        assert_eq!(session.project().track_count(), 5);
    }

    #[test]
    fn the_summary_states_how_much_a_power_cut_could_cost() {
        // ⚠ "Your work is always saved" is a promise, and this is the size of
        // the asterisk on it — read from the constant so the two cannot drift.
        let dir = scratch("asterisk");
        let session = fresh_session(&dir);
        assert_eq!(
            session.summary().flush_interval_ms,
            journal::FLUSH_INTERVAL_MS
        );
    }

    #[test]
    fn a_crash_is_recovered_to_the_last_operation_and_only_when_accepted() {
        // ⛔ The owner's requirement, through the seam. And ⛔ the file on disk
        // must be untouched until the producer says so.
        let dir = scratch("crash");
        let path = dir.join("song.wavelyne");

        let journal_dir = dir.join("journals");
        let author = AuthorId::new();
        let mut session = Session::new(author, &Template::factory(), 0, Some(journal_dir.clone()));

        let track = Track::new(TrackKind::Midi, "Keys");
        let track_id = track.id;
        session.commit(ops::add_track(track), 1).unwrap();
        session.save_as(&path, 2).unwrap();

        // Work after the save, journalled as it happens.
        for n in 0..8_i64 {
            session
                .commit(ops::rename_track(track_id, format!("Keys {n}")), 10 + n)
                .unwrap();
        }
        session.flush(FlushReason::Interval);
        let project_id = session.project().id();
        drop(session); // ⚠ Stands in for the process dying.

        // The saved file still holds only what was saved.
        let on_disk = project_io::open(&path).unwrap().project;
        assert_eq!(on_disk.track(track_id).unwrap().name, "Keys");

        // Reopen and take the offer.
        let mut next = Session::new(author, &Template::factory(), 0, Some(journal_dir.clone()));
        next.open(&path, 20).unwrap();
        assert_eq!(next.project().id(), project_id, "the same project");

        let offer = next.recovery_offer().expect("a crash left something");
        assert_eq!(offer.replayed, 8);

        assert!(next.accept_recovery());
        assert_eq!(next.project().track(track_id).unwrap().name, "Keys 7");
        // ⛔ Dirty: the recovered work is not in the file yet.
        assert!(next.dirty());

        // ⛔ And the producer's own file has still not been written.
        let untouched = project_io::open(&path).unwrap().project;
        assert_eq!(untouched.track(track_id).unwrap().name, "Keys");
    }

    #[test]
    fn discarding_a_recovery_does_not_offer_it_again() {
        let dir = scratch("discard");
        let path = dir.join("song.wavelyne");
        let journal_dir = dir.join("journals");
        let author = AuthorId::new();

        let mut session = Session::new(author, &Template::factory(), 0, Some(journal_dir.clone()));
        let track = Track::new(TrackKind::Audio, "T");
        let track_id = track.id;
        session.commit(ops::add_track(track), 1).unwrap();
        session.save_as(&path, 2).unwrap();
        session
            .commit(ops::rename_track(track_id, "Changed"), 3)
            .unwrap();
        session.flush(FlushReason::Interval);
        drop(session);

        let mut next = Session::new(author, &Template::factory(), 0, Some(journal_dir.clone()));
        next.open(&path, 4).unwrap();
        assert!(next.recovery_offer().is_some());

        assert!(next.discard_recovery());
        assert!(next.recovery_offer().is_none());
        // ⛔ And the saved file has not moved.
        assert_eq!(
            project_io::open(&path)
                .unwrap()
                .project
                .track(track_id)
                .unwrap()
                .name,
            "T"
        );
    }

    #[test]
    fn a_read_only_project_refuses_every_edit() {
        // ⛔ A save from a read-only project would write this build's schema and
        // drop everything it did not understand — so it must not even be
        // editable.
        let dir = scratch("read-only");
        let path = dir.join("newer.wavelyne");

        let mut source = fresh_session(&dir);
        source
            .commit(ops::add_track(Track::new(TrackKind::Audio, "T")), 1)
            .unwrap();
        source.save_as(&path, 2).unwrap();

        // Bump the schema in the saved file.
        let bytes = std::fs::read(&path).unwrap();
        let directory = wavelyne_project::file::Directory::parse(&bytes).unwrap();
        let entry = *directory.manifest_entry().unwrap();
        let manifest = directory.payload(&bytes, &entry).unwrap();
        let mut value: serde_json::Value = serde_json::from_slice(manifest).unwrap();
        value["schemaVersion"] = serde_json::json!(wavelyne_project::SCHEMA_VERSION + 1);
        let mut writer = wavelyne_project::file::Writer::new();
        writer.push(
            wavelyne_project::file::ChunkKind::Manifest,
            0,
            serde_json::to_vec(&value).unwrap(),
        );
        std::fs::write(&path, writer.finish()).unwrap();

        let mut session = fresh_session(&dir);
        assert!(session.open(&path, 3).is_err(), "a newer file must refuse");

        session.open_read_only(&path, 4).unwrap();
        assert!(session.summary().read_only);

        let before = session.project().clone();

        // ⛔ **A refusal, not silence.** It used to be `Ok(None)` — the same
        // answer as "the gesture changed nothing" — so a producer pressed an
        // enabled *Undo* and got nothing back to explain it.
        assert!(matches!(
            session.commit(ops::add_track(Track::new(TrackKind::Audio, "Nope")), 5),
            Err(SessionError::ReadOnly)
        ));
        assert!(matches!(session.undo(5), Err(SessionError::ReadOnly)));
        assert!(matches!(session.redo(5), Err(SessionError::ReadOnly)));
        assert_eq!(session.project(), &before);

        // ⛔ And the menu must not offer what the session will refuse.
        assert!(!session.summary().can_undo);
        assert!(!session.summary().can_redo);
        assert!(!session.may_edit());

        // ⛔ The largest edit in the product goes through the same gate.
        assert!(!session.accept_recovery());
        assert_eq!(session.project(), &before);

        assert!(
            !session.save(6).unwrap(),
            "read-only must not save in place"
        );

        // ⛔ **And *Save As* onto its OWN path is the same act as Save.** This
        // is where the guard used to be missing: the comment on `save_as`
        // forbade it and the code did not check.
        session.save_as(&path, 7).unwrap();
        let on_disk = std::fs::read(&path).unwrap();
        assert!(
            String::from_utf8_lossy(&on_disk).contains(&format!(
                "\"schemaVersion\":{}",
                wavelyne_project::SCHEMA_VERSION + 1
            )),
            "the newer file was overwritten with this build's schema"
        );
    }

    #[test]
    fn a_path_the_producer_never_chose_is_not_one_wavelyne_knows() {
        // ⛔ **The rule the project commands enforce.** A page can hand any
        // string to a Tauri command; it cannot pick a file for somebody. So a
        // path is accepted only if Wavelyne already has a record of it.
        //
        // ⚠ Without this, `project_reveal`s check was circular: open any path,
        // and a successful open put it in the very list that check consults.
        let dir = scratch("knows");
        let mut session = fresh_session(&dir);

        assert!(!session.knows(Path::new("/etc/shadow")));
        assert!(!session.knows(&dir.join("never-chosen.wavelyne")));

        // The picker's result is the producer's own act.
        let chosen = dir.join("song.wavelyne");
        session.remember_offer(&chosen);
        assert!(session.knows(&chosen));

        // So is a row in the recent list.
        let mut recent = session.recent().clone();
        recent.touch(Path::new("/songs/old.wavelyne"), "Old", 1);
        session.set_recent(recent);
        assert!(session.knows(Path::new("/songs/old.wavelyne")));
        assert!(!session.knows(Path::new("/songs/other.wavelyne")));
    }

    #[test]
    fn a_refused_open_still_leaves_a_path_read_only_may_follow_up_on() {
        // ⚠ `open` records the path BEFORE it reads, precisely so that a file
        // refused for being from a newer Wavelyne is still known to
        // `project_open_read_only` — which is the whole point of that command.
        let dir = scratch("refused-but-known");
        let mut session = fresh_session(&dir);
        let path = dir.join("not-a-project.wavelyne");
        std::fs::write(&path, b"this is not a Wavelyne project").unwrap();

        assert!(session.open(&path, 1).is_err());
        assert!(session.knows(&path), "the refused path stays known");
    }

    #[test]
    fn saving_with_nowhere_to_save_says_so_rather_than_guessing() {
        let dir = scratch("no-path");
        let mut session = fresh_session(&dir);
        session
            .commit(ops::add_track(Track::new(TrackKind::Audio, "T")), 1)
            .unwrap();
        assert!(!session.save(2).unwrap(), "the caller must show a dialog");
    }

    #[test]
    fn a_default_session_saved_from_a_project_carries_no_music() {
        let dir = scratch("template");
        let mut session = fresh_session(&dir);

        let track = Track::new(TrackKind::Midi, "Drums");
        let track_id = track.id;
        session.commit(ops::add_track(track), 1).unwrap();
        let pattern = wavelyne_project::source::MidiSource::empty("Verse", 3840);
        let pattern_id = pattern.id;
        session.commit(ops::add_midi_source(pattern), 2).unwrap();
        session
            .commit(
                ops::place_pattern(track_id, pattern_id, 0, 3840, "Verse 1"),
                3,
            )
            .unwrap();
        assert_eq!(session.project().clip_count(), 1);

        let template = session.as_default_template();
        let fresh = template.open(AuthorId::new(), 0);
        assert_eq!(fresh.clip_count(), 0);
        assert_eq!(fresh.midi_sources().count(), 0);
        assert_eq!(fresh.track_count(), 5);
    }

    // ── C1, RC review of 2026-09-24 ─────────────────────────────────────────

    /// A saved project with one MIDI track, and that track's id.
    fn saved_with_a_track(dir: &Path, path: &Path) -> (Session, TrackId) {
        let mut session = fresh_session(dir);
        let track = Track::new(TrackKind::Midi, "Keys");
        let id = track.id;
        session.commit(ops::add_track(track), 1).unwrap();
        session.save_as(path, 2).unwrap();
        (session, id)
    }

    /// Rewrites one key of a saved file's manifest, the way a hand edit would.
    fn rewrite_manifest(path: &Path, change: impl FnOnce(&mut serde_json::Value)) {
        let bytes = std::fs::read(path).unwrap();
        let directory = wavelyne_project::file::Directory::parse(&bytes).unwrap();
        let entry = *directory.manifest_entry().unwrap();
        let manifest = directory.payload(&bytes, &entry).unwrap();
        let mut value: serde_json::Value = serde_json::from_slice(manifest).unwrap();
        change(&mut value);
        let mut writer = wavelyne_project::file::Writer::new();
        writer.push(
            wavelyne_project::file::ChunkKind::Manifest,
            0,
            serde_json::to_vec(&value).unwrap(),
        );
        std::fs::write(path, writer.finish()).unwrap();
    }

    /// ⛔⛔ **IT1 — EVERY CHANGE A WINDOW DRAWS MOVES THE SERIAL.**
    ///
    /// ▶ `seam.ts` drops any answer whose serial is not newer than the last it
    /// took. The serial moved only in `main.rs`'s `commit`, so the answer to an
    /// undo, a redo, a save, an open or a peer's edit carried the old one and
    /// was thrown away: Undo changed the project and the screen stayed put.
    #[test]
    fn the_serial_moves_for_every_change_a_window_draws() {
        let dir = scratch("serial");
        let path = dir.join("song.wavelyne");
        let mut host = fresh_session(&dir);
        // ⚠ Each change is measured on the session it happened to: a serial is
        // one session's count, and two sessions' counts say nothing together.
        let moved = |before: u64, session: &Session, what: &str| {
            assert!(
                session.serial() > before,
                "⛔ {what} changed the project and the serial stayed at {before}"
            );
        };

        let track = Track::new(TrackKind::Audio, "Vocal");
        let track_id = track.id;
        let before = host.serial();
        host.commit(ops::add_track(track), 1).unwrap();
        moved(before, &host, "a commit");
        let before = host.serial();
        host.undo(2).unwrap().unwrap();
        moved(before, &host, "an undo");
        let before = host.serial();
        host.redo(3).unwrap().unwrap();
        moved(before, &host, "a redo");
        let before = host.serial();
        host.save_as(&path, 4).unwrap();
        moved(before, &host, "a save");
        let before = host.serial();
        host.open(&path, 5).unwrap();
        moved(before, &host, "an open");

        // ⚠ A peer's operation, over a room.
        host.set_sharing(true);
        let mut guest = fresh_session(&dir.join("guest"));
        let before = guest.serial();
        let _search = guest.adopt_snapshot(&host.snapshot()).unwrap();
        moved(before, &guest, "adopting a snapshot");
        guest.set_sharing(true);
        guest
            .commit(ops::rename_track(track_id, "Lead"), 6)
            .unwrap();
        let outgoing = guest.drain_outbox();
        let raw = outgoing.first().expect("the guest's edit went out");
        let before = host.serial();
        let admitted = host.admit(&PeerId::new("00000000000000a1"), raw).unwrap();
        assert!(admitted.operation.is_some(), "the fixture's edit landed");
        moved(before, &host, "a peer's edit");

        let before = host.serial();
        host.start_over(&Template::factory(), 7);
        moved(before, &host, "File ▸ New");
    }

    /// ⛔⛔ **CRPA15 — A DRAG AFTER A SAVE IS UNSAVED WORK.** ▶ A fader drag
    /// coalesces into the last operation in place; dirtiness measured by the
    /// log's LENGTH did not move, so quitting lost the drag without a prompt.
    #[test]
    fn a_fader_dragged_after_a_save_is_unsaved_work() {
        let dir = scratch("drag-dirty");
        let path = dir.join("song.wavelyne");
        let (mut session, track) = saved_with_a_track(&dir, &path);
        session.commit(ops::set_track_gain(track, -3.0), 3).unwrap();
        session.save_as(&path, 4).unwrap();
        assert!(!session.dirty());

        // The drag goes on: the same fader, a new frame, merged in place.
        let before = session.project().log().len();
        session.commit(ops::set_track_gain(track, -9.0), 5).unwrap();
        assert_eq!(
            session.project().log().len(),
            before,
            "the fixture's second frame must coalesce, or this tests nothing"
        );
        assert!(
            session.dirty(),
            "⛔ a fader dragged after a save showed no unsaved work"
        );
    }

    /// ⛔⛔ **F1, final review of 2026-09-25 — A DRAG BACK TO WHERE IT STARTED
    /// REACHES THE ROOM.** ▶ Every later frame of a drag was sent as the whole
    /// merged drag. A fader taken down and back to where it began merged into an
    /// operation whose every `before` equalled its `after`, which a peer refuses
    /// as `Empty` — a STRIKE — keeping the drag's middle value for good. ⛔ The
    /// room is sent each frame alone (`Committed::sent`).
    #[test]
    fn a_fader_dragged_back_to_where_it_started_reaches_the_room() {
        let dir = scratch("drag-back");
        let mut host = fresh_session(&dir);
        let track = Track::new(TrackKind::Audio, "Vocal");
        let track_id = track.id;
        host.commit(ops::add_track(track), 1).unwrap();
        host.set_sharing(true);
        let mut guest = fresh_session(&dir.join("guest"));
        let _search = guest.adopt_snapshot(&host.snapshot()).unwrap();
        guest.set_sharing(true);
        let _ = host.drain_outbox();
        let from_host = PeerId::new("00000000000000a1");

        let start = host.project().track(track_id).unwrap().gain_db;
        let before = host.project().log().len();
        for (at, gain) in [(10, start - 6.0), (20, start)] {
            host.commit(ops::set_track_gain(track_id, gain), at)
                .unwrap();
            for raw in host.drain_outbox() {
                let admitted = guest.admit(&from_host, &raw);
                assert!(
                    admitted.is_ok(),
                    "⛔⛔ the peer refused a frame of the drag: {:?}",
                    admitted.err()
                );
            }
        }
        assert_eq!(
            host.project().log().len(),
            before + 1,
            "the fixture's frames must coalesce, or this tests nothing"
        );
        assert!(
            (guest.project().track(track_id).unwrap().gain_db - start).abs() < 1e-6,
            "⛔ the peer kept the drag's middle frame for good"
        );
    }

    /// Leaves a crashed session's journal beside a saved file: eight renames
    /// after the save, flushed, and the process gone.
    fn a_crash_after_saving(dir: &Path, path: &Path) -> (AuthorId, TrackId, PathBuf) {
        let journal_dir = dir.join("journals");
        let author = AuthorId::new();
        let mut session = Session::new(author, &Template::factory(), 0, Some(journal_dir.clone()));
        let track = Track::new(TrackKind::Midi, "Keys");
        let track_id = track.id;
        session.commit(ops::add_track(track), 1).unwrap();
        session.save_as(path, 2).unwrap();
        for n in 0..8_i64 {
            session
                .commit(ops::rename_track(track_id, format!("Keys {n}")), 10 + n)
                .unwrap();
        }
        session.flush(FlushReason::Interval);
        drop(session);
        (author, track_id, journal_dir)
    }

    /// ⛔⛔ **CRPA1 — OPENING A CRASHED PROJECT OFFERS ITS WORK, AND SAVING
    /// BEFORE ANSWERING DOES NOT DESTROY IT.**
    ///
    /// ▶ The offer was read only when the File menu mounted, so a project
    /// opened later never showed it — and the next Save's `reset_journal`
    /// deleted the journal holding it.
    #[test]
    fn a_crash_is_offered_on_open_and_survives_a_save_before_the_answer() {
        let dir = scratch("crpa1");
        let path = dir.join("song.wavelyne");
        let (author, track_id, journal_dir) = a_crash_after_saving(&dir, &path);

        let mut next = Session::new(author, &Template::factory(), 0, Some(journal_dir));
        next.open(&path, 20).unwrap();
        let offered = next
            .summary()
            .recovery
            .expect("⛔ the open answered with no offer — the page never hears of it");
        assert_eq!(offered.replayed, 8);

        // ⛔ The producer saves before answering.
        next.commit(ops::add_track(Track::new(TrackKind::Audio, "New")), 21)
            .unwrap();
        assert!(next.save(22).unwrap());
        assert!(
            next.recovery_offer().is_some(),
            "⛔ the save threw the crashed session's work away before anybody was asked"
        );
        assert!(next.accept_recovery());
        assert_eq!(next.project().track(track_id).unwrap().name, "Keys 7");
        assert!(
            next.summary().recovery.is_none(),
            "an answered offer stays up"
        );
    }

    /// ⛔ **CRPA5 — A JOURNAL THAT ENDS ON A SNAPSHOT IS STILL OFFERED.** ▶ A
    /// snapshot every `SNAPSHOT_EVERY` operations holds all of them, and a crash
    /// just after one replayed nothing beyond it — so five hundred operations of
    /// unsaved work were never offered.
    #[test]
    fn a_journal_that_ends_on_a_snapshot_is_offered() {
        let dir = scratch("crpa5");
        let path = dir.join("song.wavelyne");
        let journal_dir = dir.join("journals");
        let author = AuthorId::new();
        let mut session = Session::new(author, &Template::factory(), 0, Some(journal_dir.clone()));
        let track = Track::new(TrackKind::Midi, "Keys");
        let track_id = track.id;
        session.commit(ops::add_track(track), 1).unwrap();
        session.save_as(&path, 2).unwrap();
        let edits = journal::SNAPSHOT_EVERY as i64;
        for n in 0..edits {
            session
                .commit(ops::rename_track(track_id, format!("Keys {n}")), 10 + n)
                .unwrap();
        }
        session.flush(FlushReason::Interval);
        drop(session);

        let mut next = Session::new(author, &Template::factory(), 0, Some(journal_dir));
        next.open(&path, 9_000).unwrap();
        let offer = next
            .recovery_offer()
            .expect("⛔ a journal ending on its snapshot was not offered");
        assert_eq!(offer.replayed, journal::SNAPSHOT_EVERY as u32);
    }

    /// ⛔⛔ **CRPA18 — A GUEST WHO REJOINS STARTS A FRESH JOURNAL.** ▶ The journal
    /// is named for the project id, and a rejoin adopts the host's snapshot of
    /// the same id — so last session's journal was appended to, and a recovery
    /// replayed both sessions onto a project that never existed.
    #[test]
    fn a_rejoin_does_not_append_to_last_sessions_journal() {
        let dir = scratch("crpa18");
        let host = fresh_session(&dir.join("host"));
        let snapshot = host.snapshot();
        let journal_dir = dir.join("journals");
        let author = AuthorId::new();

        let mut first = Session::new(author, &Template::factory(), 0, Some(journal_dir.clone()));
        let _search = first.adopt_snapshot(&snapshot).unwrap();
        for n in 0..3 {
            first
                .commit(ops::add_track(Track::new(TrackKind::Audio, "Old")), n)
                .unwrap();
        }
        first.flush(FlushReason::Interval);
        // ⚠ Where the session really journals: since #5 a room's copy has a
        // journal of its own rather than the one named for the project id.
        let last_time = first.journal.as_ref().unwrap().path().to_path_buf();
        drop(first);

        let mut again = Session::new(author, &Template::factory(), 0, Some(journal_dir.clone()));
        let _search = again.adopt_snapshot(&snapshot).unwrap();
        again
            .commit(ops::add_track(Track::new(TrackKind::Audio, "New")), 10)
            .unwrap();
        again.flush(FlushReason::Interval);
        let this_time = again.journal.as_ref().unwrap().path().to_path_buf();
        let replay = journal::read(&this_time).unwrap();
        assert_eq!(
            replay.operations.len(),
            1,
            "⛔ the rejoin's journal still holds last session's operations"
        );
        // ⛔ #5: and last session's is not deleted to make room for it.
        assert_eq!(
            journal::read(&last_time).unwrap().operations.len(),
            3,
            "⛔ the rejoin deleted last session's journal"
        );
    }

    /// ⛔ **CRPA14 — WHAT AN OPEN REPAIRED, THE PRODUCER IS TOLD.**
    #[test]
    fn an_open_that_repaired_something_says_what() {
        let dir = scratch("crpa14");
        let path = dir.join("song.wavelyne");
        let (_, _) = saved_with_a_track(&dir, &path);
        rewrite_manifest(&path, |value| {
            value["masterGainDb"] = serde_json::json!(1000.0)
        });

        let mut session = fresh_session(&dir);
        session.open(&path, 3).unwrap();
        let said = session
            .summary()
            .repaired
            .expect("⛔ a master fader of +1000 dB was changed and nobody was told");
        assert!(said.contains("master fader"), "{said}");
        // ⚠ And the save writes the repaired project back, so it is not said again.
        assert!(session.save(4).unwrap());
        assert!(session.summary().repaired.is_none());
    }

    /// ⛔ **CRPA20 — A CHUNK A NEWER WAVELYNE WROTE SURVIVES A SAVE HERE.**
    #[test]
    fn a_chunk_this_build_does_not_know_survives_a_save() {
        let dir = scratch("crpa20");
        let path = dir.join("song.wavelyne");
        let (_, _) = saved_with_a_track(&dir, &path);
        // Add a chunk of a kind from the future beside the manifest.
        let bytes = std::fs::read(&path).unwrap();
        let directory = wavelyne_project::file::Directory::parse(&bytes).unwrap();
        let entry = *directory.manifest_entry().unwrap();
        let manifest = directory.payload(&bytes, &entry).unwrap().to_vec();
        let mut writer = wavelyne_project::file::Writer::new();
        writer.push(wavelyne_project::file::ChunkKind::Manifest, 0, manifest);
        writer.push(
            wavelyne_project::file::ChunkKind::Unknown(77),
            3,
            b"from the future".to_vec(),
        );
        std::fs::write(&path, writer.finish()).unwrap();

        let mut session = fresh_session(&dir);
        session.open(&path, 3).unwrap();
        session
            .commit(ops::add_track(Track::new(TrackKind::Audio, "More")), 4)
            .unwrap();
        assert!(session.save(5).unwrap());
        let after = std::fs::read(&path).unwrap();
        assert!(
            after.windows(15).any(|window| window == b"from the future"),
            "⛔ a chunk a newer Wavelyne wrote was dropped by one save here"
        );
    }

    /// ⛔⛔ **CRPA7 — THE OWNER LOCK LOOKS AT WHERE A CLIP LANDS, NOT ONLY WHERE
    /// IT LEFT.** ▶ Scoped by the source track, a clip dragged INTO a track this
    /// producer had handed away landed in the holder's scope.
    #[test]
    fn a_clip_moved_into_a_handed_over_track_is_refused() {
        let dir = scratch("crpa7");
        let mut session = fresh_session(&dir);
        let mine = Track::new(TrackKind::Audio, "Mine");
        let given = Track::new(TrackKind::Audio, "Given");
        let (mine_id, given_id) = (mine.id, given.id);
        session.commit(ops::add_track(mine), 1).unwrap();
        session.commit(ops::add_track(given), 2).unwrap();
        let clip = ops::blank_clip(mine_id, 0, 3840, "Take");
        let clip_id = clip.id;
        session.commit(ops::add_clip(clip), 3).unwrap();
        session.grant(given_id, PeerId::new("00000000000000a1"));

        let landing = ops::move_clips_to(session.project(), &[(clip_id, given_id, 0)]);
        assert!(
            matches!(
                session.commit(landing, 4),
                Err(SessionError::HandedOver { track }) if track == given_id
            ),
            "⛔ a clip was dragged into a track somebody else is holding"
        );
        assert_eq!(session.project().clip(clip_id).unwrap().track_id, mine_id);
    }

    /// ⛔⛔ **P8 — A BATTLE'S BAR IS THE BAR THE RULER DRAWS.** ▶ Before the
    /// first time-signature mark the session answered 4/4 while the ruler
    /// (`src/lib/bars.ts`) answered the first mark's metre — so one "bar" of a
    /// battle in a 6/8 song was 3840 ticks on the arena and 2880 on screen.
    #[test]
    fn a_battles_bar_is_the_metre_the_ruler_draws() {
        let dir = scratch("p8");
        let mut session = fresh_session(&dir);
        session
            .commit(
                ops::set_time_sig_map(vec![wavelyne_project::project::TimeSigMark {
                    tick: 3840,
                    numerator: 6,
                    denominator: 8,
                }]),
                1,
            )
            .unwrap();
        session.set_sharing(true);
        let me = PeerId::new("00000000000000ff");
        let seats = session
            .open_battle(std::slice::from_ref(&me), &me, 0, 1, 1, 2)
            .unwrap();
        assert_eq!(
            seats.first().map(|seat| seat.to_tick - seat.from_tick),
            Some(2880),
            "⛔ a bar before the first mark was not the first mark's metre"
        );
    }

    /// ⛔⛔ **CRB5 — A BATTLE IS AN OPERATION THE ROOM RECEIVES, SEATING THE
    /// PRODUCERS WHO SAID WHO THEY ARE.**
    #[test]
    fn a_battle_is_an_operation_and_seats_introduced_peers() {
        let dir = scratch("crb5");
        let mut host = fresh_session(&dir);
        let track = Track::new(TrackKind::Audio, "Beats");
        let track_id = track.id;
        host.commit(ops::add_track(track), 1).unwrap();
        host.set_sharing(true);
        let _ = host.drain_outbox();

        let me = PeerId::new("00000000000000ff");
        let ada = PeerId::new("00000000000000a1");
        let stranger = PeerId::new("00000000000000b2");
        // ⛔ Somebody nobody has vouched for cannot be seated.
        assert!(matches!(
            host.open_battle(&[me.clone(), stranger], &me, 0, 1, 1, 2),
            Err(SessionError::Battle(_))
        ));

        let ada_author = AuthorId::new();
        host.introduce(&ada, ada_author).unwrap();
        let seats = host
            .open_battle(&[me.clone(), ada], &me, 0, 1, 1, 3)
            .unwrap();
        assert_eq!(
            seats.iter().map(|seat| seat.holder).collect::<Vec<_>>(),
            vec![host.author(), ada_author]
        );
        assert!(
            host.project().battle().is_some(),
            "⛔ the battle is not project state"
        );
        assert_eq!(
            host.drain_outbox().len(),
            1,
            "⛔ the battle did not go out to the room"
        );

        // ⛔ This producer's own clip in Ada's bars is refused here, as every
        // other machine would refuse it.
        let bar = seats[0].to_tick - seats[0].from_tick;
        let in_adas = ops::add_clip(ops::blank_clip(track_id, bar, 10, "Take"));
        assert!(matches!(
            host.commit(in_adas, 4),
            Err(SessionError::NotYourBars)
        ));
        let in_mine = ops::add_clip(ops::blank_clip(track_id, 0, 10, "Take"));
        assert!(host.commit(in_mine, 5).unwrap().is_some());

        // ⛔ And stopping it is an operation too.
        assert!(host.close_battle(6).unwrap().is_empty());
        assert!(host.project().battle().is_none());
    }

    /// ⛔⛔ **F1, final review of 2026-09-25 (B #2) — ENDING SOMEBODY ELSE'S
    /// BATTLE DOES NOT JAM `Ctrl+Z`.** ▶ The close was a step on the closer's
    /// undo stack; its undo wrote the host's arena back under the closer's
    /// name, which the project refuses (`NotTheHost`) — so undo stopped there,
    /// and every earlier step of theirs was out of reach for good.
    #[test]
    fn ending_somebody_elses_battle_leaves_undo_working() {
        let dir = scratch("battle-undo");
        let mut host = fresh_session(&dir);
        let track = Track::new(TrackKind::Audio, "Beats");
        let track_id = track.id;
        host.commit(ops::add_track(track), 1).unwrap();
        host.set_sharing(true);
        let mut guest = fresh_session(&dir.join("guest"));
        let _search = guest.adopt_snapshot(&host.snapshot()).unwrap();
        guest.set_sharing(true);
        let _ = host.drain_outbox();
        let (me, guests) = (
            PeerId::new("00000000000000ff"),
            PeerId::new("00000000000000a1"),
        );
        let from_host = PeerId::new("00000000000000b2");

        // The guest's own edit, before the battle.
        guest
            .commit(ops::rename_track(track_id, "Mine"), 2)
            .unwrap();
        for raw in guest.drain_outbox() {
            host.admit(&guests, &raw).unwrap();
        }
        let _seats = host
            .open_battle(std::slice::from_ref(&me), &me, 0, 1, 1, 3)
            .unwrap();
        for raw in host.drain_outbox() {
            guest.admit(&from_host, &raw).unwrap();
        }
        assert!(
            guest.project().battle().is_some(),
            "the fixture's battle arrived"
        );

        // ⛔ The guest ends the host's battle, then presses Ctrl+Z.
        let _ = guest.close_battle(4).unwrap();
        assert!(guest.project().battle().is_none());
        let undone = guest.undo(5);
        assert!(
            matches!(undone, Ok(Some(_))),
            "⛔⛔ Ctrl+Z jammed on a battle this producer ended: {undone:?}"
        );
        assert_eq!(
            guest.project().track(track_id).unwrap().name,
            "Beats",
            "⛔ the undo did not reach the producer's own edit"
        );
        assert!(
            guest.project().battle().is_none(),
            "⛔ an undo reopened somebody else's battle"
        );
    }

    /// ⛔⛔ **F1, final review of 2026-09-25 (B #9) — A PEER'S REFUSED EDIT
    /// STILL MOVES THIS MACHINE'S CLOCK.** ▶ The refusal returned before the
    /// clock observed it, so the next local stamp could be one the peer had
    /// already spent.
    #[test]
    fn a_refused_peer_edit_still_moves_the_clock() {
        let dir = scratch("refused-clock");
        let mut session = fresh_session(&dir);
        session.set_sharing(true);
        let ahead = session.project().log().lamport() + 500;
        // ⚠ A rename of a track this project does not have: refused here.
        let (kind, edits) = ops::rename_track(TrackId::new(), "Nowhere");
        let refused = Operation::new(AuthorId::new(), ahead, kind, edits, 1);
        let said = session.admit(
            &PeerId::new("00000000000000c3"),
            &Sync::publish(&refused).unwrap(),
        );
        assert!(
            matches!(said, Err(SessionError::Apply(_))),
            "the fixture's edit must be refused by the project: {said:?}"
        );
        let track = Track::new(TrackKind::Audio, "After");
        let mine = session.commit(ops::add_track(track), 2).unwrap().unwrap();
        assert!(
            mine.lamport > ahead,
            "⛔⛔ this producer's next edit was stamped {} — at or below the refused {ahead}",
            mine.lamport
        );
    }

    /// ⛔ **An introduction is a strike when it lies** — `Sync::introduce` owns
    /// the rules; this holds that the session passes them on as `Sync`
    /// refusals, which `is_hostile` counts.
    #[test]
    fn an_introduction_as_this_producer_is_a_strike() {
        let dir = scratch("introduce");
        let mut session = fresh_session(&dir);
        let refused = session
            .introduce(&PeerId::new("00000000000000a1"), session.author())
            .unwrap_err();
        assert!(refused.is_hostile());
    }

    /// ⛔⛔ **CRB10 — UNDO TO HERE UNDOES THIS PRODUCER'S WORK BACK TO THE
    /// MOMENT, AND EACH STEP IS REDOABLE.**
    #[test]
    fn undo_to_here_goes_back_to_the_moment() {
        let dir = scratch("undo-to");
        let mut session = fresh_session(&dir);
        let track = Track::new(TrackKind::Midi, "Keys");
        let track_id = track.id;
        session.commit(ops::add_track(track), 1).unwrap();
        let here = session.project().log().lamport();
        for n in 0..4 {
            session
                .commit(ops::rename_track(track_id, format!("Keys {n}")), 2 + n)
                .unwrap();
        }
        assert_eq!(session.undo_to(here, 10).unwrap(), 4);
        assert_eq!(session.project().track(track_id).unwrap().name, "Keys");
        // ⚠ The moment itself stands.
        assert!(session.project().track(track_id).is_some());
        // ⚠ Each is an ordinary undo, so redo walks forward again.
        session.redo(11).unwrap().unwrap();
        assert_eq!(session.project().track(track_id).unwrap().name, "Keys 0");
    }

    /// ⛔⛔ **S1 #10 — UNDO TO HERE TAKES BACK A CHANGE THAT WAS REDONE AFTER
    /// THE MOMENT.** ▶ A redo puts the ORIGINAL operation back on the stack,
    /// with its original, older stamp — so `undo_to` read it as older than the
    /// moment and stopped, leaving a change made after the moment standing.
    #[test]
    fn undo_to_here_takes_back_what_was_redone_after_the_moment() {
        let dir = scratch("undo-to-redone");
        let mut session = fresh_session(&dir);
        let track = Track::new(TrackKind::Midi, "Keys");
        let track_id = track.id;
        session.commit(ops::add_track(track), 1).unwrap();
        session
            .commit(ops::rename_track(track_id, "Renamed"), 2)
            .unwrap();
        session.undo(3).unwrap().unwrap();
        let here = session.project().log().lamport();
        // ⚠ Redone AFTER the moment: at the moment, the name was "Keys".
        session.redo(4).unwrap().unwrap();
        assert_eq!(session.project().track(track_id).unwrap().name, "Renamed");

        assert_eq!(
            session.undo_to(here, 5).unwrap(),
            1,
            "⛔⛔ the change redone after the moment was skipped"
        );
        assert_eq!(session.project().track(track_id).unwrap().name, "Keys");
    }

    /// ⛔⛔ **S1 #11 — A PROJECT OPENED IN A ROOM KNOWS WHAT ITS LOG ALREADY
    /// DECIDED.** ▶ Opening (or adopting) replaced the last-writer-wins table
    /// with an EMPTY one, so a peer's edit stamped below something the opened
    /// log already held overwrote it on this machine and nowhere else.
    #[test]
    fn a_project_opened_in_a_room_refuses_an_edit_older_than_its_log() {
        let dir = scratch("open-in-room");
        let path = dir.join("song.wavelyne");
        let mut session = fresh_session(&dir);
        let track = Track::new(TrackKind::Midi, "Keys");
        let track_id = track.id;
        session.commit(ops::add_track(track), 1).unwrap();
        session
            .commit(ops::rename_track(track_id, "Newest"), 2)
            .unwrap();
        let newest = session.project().log().lamport();
        session.save_as(&path, 3).unwrap();
        session.set_sharing(true);
        session.open(&path, 4).unwrap();

        // ⚠ A peer's rename, built before "Newest" and arriving only now.
        let (kind, edits) = ops::rename_track(track_id, "Stale");
        let stale = Operation::new(AuthorId::new(), newest - 1, kind, edits, 5);
        let raw = Sync::publish(&stale).unwrap();
        let admitted = session
            .admit(&PeerId::new("00000000000000b2"), &raw)
            .unwrap();
        assert!(
            admitted.operation.is_none(),
            "⛔⛔ a stale peer edit overwrote what the opened project's log had decided"
        );
        assert_eq!(session.project().track(track_id).unwrap().name, "Newest");
    }

    /// ⛔⛔ **SEC-F1 — A TAKE PATH ON SOMEBODY ELSE'S MACHINE NEVER REACHES THE
    /// DISK.** ▶ On Windows the first `canonicalize` of `\\host\share\x.wav`
    /// authenticates to that host, and hosting a room with such a project sent
    /// this producer's NetNTLMv2 hash to whoever named it. ⚠ The probe stands in
    /// for the file system: it records every path it is asked about.
    #[test]
    fn a_take_path_on_another_machine_is_never_asked_about() {
        let root = std::env::temp_dir();
        for hostile in [
            r"\\attacker.example\share\take.wav",
            r"\\?\UNC\attacker.example\share\take.wav",
            r"\\.\PhysicalDrive0",
            "Takes/take.wav",
        ] {
            let asked = std::cell::RefCell::new(Vec::new());
            let found = contained_take(hostile, &root, |path| {
                asked.borrow_mut().push(path.to_path_buf());
                Some(path.to_path_buf())
            });
            assert_eq!(found, None, "{hostile} was offered as a take");
            assert!(
                asked.borrow().is_empty(),
                "⛔ {hostile} reached the file system: {:?}",
                asked.borrow()
            );
        }
        // ⚠ The negative control: a local path IS asked about, or the probe
        // proves nothing.
        let local = root.join("take.wav");
        let asked = std::cell::RefCell::new(0);
        let _ = contained_take(&local.to_string_lossy(), &root, |path| {
            *asked.borrow_mut() += 1;
            Some(path.to_path_buf())
        });
        assert_eq!(*asked.borrow(), 1);
    }

    // ── S2, sync/session review of 2026-09-25 ───────────────────────────────

    /// How many journals this thread has replayed to measure an offer.
    fn replays() -> usize {
        REPLAYS.with(std::cell::Cell::get)
    }

    /// ⛔⛔ **#5 — JOINING A ROOM ON A PROJECT NEVER DELETES ITS CRASHED WORK.**
    ///
    /// ▶ Collaborators share one `.wavelyne`, so the host's snapshot carries
    /// the id of a project this producer also has on disk — and a journal is
    /// named for the id. `adopt_snapshot` started its journal with
    /// `Journal::begin`, which deleted the crashed session's unanswered journal
    /// before anybody had been asked about it.
    #[test]
    fn a_room_copy_of_a_crashed_project_keeps_its_crash_journal() {
        let dir = scratch("room-copy-journal");
        let path = dir.join("song.wavelyne");
        let (author, track_id, journal_dir) = a_crash_after_saving(&dir, &path);
        // ⚠ The collaborator hosts a room on the same file.
        let mut host = fresh_session(&dir.join("host"));
        host.open(&path, 30).unwrap();

        let mut guest = Session::new(author, &Template::factory(), 0, Some(journal_dir.clone()));
        let _search = guest.adopt_snapshot(&host.snapshot()).unwrap();
        assert_eq!(
            guest.project().id(),
            host.project().id(),
            "the fixture's room copy is the same project"
        );
        guest
            .commit(ops::rename_track(track_id, "In the room"), 31)
            .unwrap();
        guest.flush(FlushReason::Interval);
        drop(guest);

        let mut later = Session::new(author, &Template::factory(), 0, Some(journal_dir));
        later.open(&path, 40).unwrap();
        let offer = later
            .recovery_offer()
            .expect("⛔⛔ joining a room on this project deleted its unanswered crash journal");
        assert_eq!(
            offer.replayed, 8,
            "⛔ the offer is not the crashed session's work"
        );
        assert!(later.accept_recovery());
        assert_eq!(later.project().track(track_id).unwrap().name, "Keys 7");
    }

    /// ⛔⛔ **#6 — UNDO TO HERE IN A ROOM SENDS EVERY UNDO, HOWEVER MANY.**
    ///
    /// ▶ Each undo is queued for the room, and the queue drops its oldest past
    /// `MAX_OUTBOX` — so undoing three hundred edits sent peers only the last
    /// two hundred, and they kept the first hundred changes for good.
    #[test]
    fn undo_to_here_in_a_room_sends_every_undo() {
        let dir = scratch("undo-to-room");
        let mut session = fresh_session(&dir);
        let track = Track::new(TrackKind::Midi, "Keys");
        let track_id = track.id;
        session.commit(ops::add_track(track), 1).unwrap();
        session.set_sharing(true);
        let _ = session.drain_outbox();
        let here = session.project().log().lamport();
        let edits = MAX_OUTBOX + 100;
        for n in 0..edits {
            session
                .commit(
                    ops::rename_track(track_id, format!("Keys {n}")),
                    2 + n as i64,
                )
                .unwrap();
            // ⚠ The page pumps after every gesture — see `state/seam.ts`.
            let _ = session.drain_outbox();
        }

        assert_eq!(session.undo_to(here, 1_000).unwrap(), edits);
        // ⚠ And a gesture lands before the page's pump gets there.
        session
            .commit(ops::add_track(Track::new(TrackKind::Audio, "After")), 1_001)
            .unwrap();
        let sent = session.drain_outbox();
        let undos = sent
            .iter()
            .filter(|text| {
                serde_json::from_str::<Operation>(text).is_ok_and(|op| op.undoes.is_some())
            })
            .count();
        assert_eq!(
            undos, edits,
            "⛔⛔ peers were sent {undos} of the {edits} undos — they keep the rest for good"
        );
        assert_eq!(sent.len(), edits + 1, "the gesture after it went missing");
        assert_eq!(session.project().track(track_id).unwrap().name, "Keys");

        // ⚠ The bound still holds for ordinary traffic nobody pumps.
        for n in 0..MAX_OUTBOX + 50 {
            session
                .commit(
                    ops::rename_track(track_id, format!("Again {n}")),
                    2_000 + n as i64,
                )
                .unwrap();
        }
        assert_eq!(session.drain_outbox().len(), MAX_OUTBOX);
    }

    /// ⛔⛔ **R7-3 — A STEP PAST THE EDIT BOUND THAT CHANGES NOTHING IS NOT
    /// REFUSED IN A ROOM.**
    ///
    /// ▶ R6A-5 refused a step of more than `MAX_EDITS` edits in a room before
    /// it committed — and a step that changes nothing commits nothing:
    /// `commit_sending` answers `Ok(None)`, records it nowhere and sends it to
    /// nobody. ⚠ So 1,100 notes already at velocity 100, set to velocity 100,
    /// were refused with *"do it in smaller parts"* — for a step that did
    /// nothing. ⛔ Answered as `commit_sending` answers it; one that changes
    /// even one of them is still refused, as before.
    #[test]
    fn a_step_past_the_edit_bound_that_changes_nothing_is_not_refused_in_a_room() {
        let dir = scratch("too-many-no-ops");
        let mut session = fresh_session(&dir);
        let mut source = wavelyne_project::source::MidiSource::empty("Part", 7_680);
        let mut ids = Vec::new();
        for at in 0..(MAX_EDITS + 76) {
            let note = ops::note(AuthorId::nil(), (at as u64 % 1_920) * 4, 4, 60, 100);
            ids.push(note.id);
            source.notes.insert(note.id, note);
        }
        let source_id = source.id;
        session.commit(ops::add_midi_source(source), 1).unwrap();
        session.set_sharing(true);
        let _ = session.drain_outbox();
        let logged = session.project().log().len();

        // ⚠ Every note set to the velocity it already has.
        let same: Vec<_> = ids.iter().map(|id| (*id, 100_u8)).collect();
        let answer = session.commit(ops::set_velocities(source_id, &same), 2);
        assert!(
            matches!(answer, Ok(None)),
            "⛔⛔ a step of {} edits that changes nothing — never recorded, never sent — was \
             refused in a room: {:?}",
            same.len(),
            answer.as_ref().err().map(ToString::to_string)
        );
        assert_eq!(
            session.project().log().len(),
            logged,
            "⛔ it reached the log"
        );
        assert!(
            session.drain_outbox().is_empty(),
            "⛔ it reached the outbox"
        );

        // ⛔ One of them changed, and it is a step past the bound again.
        let mut one = same.clone();
        one[0].1 = 99;
        let refused = session.commit(ops::set_velocities(source_id, &one), 3);
        assert!(
            matches!(refused, Err(SessionError::TooManyEdits { edits, .. }) if edits == one.len()),
            "⛔⛔ a step of {} edits that changes one note was not refused in a room: {:?}",
            one.len(),
            refused
                .as_ref()
                .map(|landed| landed.as_ref().map(|op| op.edits.len()))
        );
        assert_eq!(
            session.project().log().len(),
            logged,
            "⛔ the refused step reached the log"
        );
    }

    /// `count` new notes in `source`, one gesture — an edit each.
    fn notes_gesture(source: wavelyne_project::MidiSourceId, count: usize) -> (OpKind, Vec<Edit>) {
        ops::add_notes(
            source,
            (0..count)
                .map(|at| ops::note(AuthorId::nil(), at as u64 * 4, 4, 60, 100))
                .collect(),
        )
    }

    /// ⛔⛔ **R6A-5 — A GESTURE PAST THE EDIT BOUND IS REFUSED IN A ROOM BEFORE
    /// ANYTHING LANDS, IN SO MANY WORDS.**
    ///
    /// ▶ Round five made `Sync::publish` refuse more than `MAX_EDITS` edits —
    /// a peer's `admit` counts one a strike — and `share` swallows the
    /// refusal: 1,100 selected notes transposed in a room applied here,
    /// reached nobody, and the room split with no word. ⚠ Refused before
    /// anything commits, as a gesture writing one place twice is; and an undo
    /// or a redo of one (made alone, the room opened since) is peeked at first.
    #[test]
    fn a_gesture_past_the_edit_bound_is_refused_in_a_room_with_nothing_landed() {
        let dir = scratch("too-many-edits");
        let mut session = fresh_session(&dir);
        let source = wavelyne_project::source::MidiSource::empty("Part", 7_680);
        let source_id = source.id;
        session.commit(ops::add_midi_source(source), 1).unwrap();
        // ⚠ Alone, it lands: nobody else needs to hear it.
        session
            .commit(notes_gesture(source_id, MAX_EDITS + 1), 2)
            .unwrap();
        session.set_sharing(true);
        let _ = session.drain_outbox();

        let logged = session.project().log().len();
        let undoable = session.history.undo_depth(session.author);
        let refused = session.commit(notes_gesture(source_id, MAX_EDITS + 1), 3);
        assert!(
            matches!(refused, Err(SessionError::TooManyEdits { edits, limit })
                if edits == MAX_EDITS + 1 && limit == MAX_EDITS),
            "⛔⛔ a gesture of {} edits in a room was not refused as too many — `publish` refuses \
             to send it, so it reached nobody: {:?}",
            MAX_EDITS + 1,
            refused
                .as_ref()
                .map(|landed| landed.as_ref().map(|op| op.edits.len()))
        );
        let said = refused
            .err()
            .map(|error| error.to_string())
            .unwrap_or_default();
        assert!(
            said.contains("smaller parts"),
            "⛔ the refusal does not say the way forward: {said}"
        );
        assert_eq!(
            session.project().log().len(),
            logged,
            "⛔ it reached the log"
        );
        assert!(
            session.drain_outbox().is_empty(),
            "⛔ it reached the outbox"
        );

        // ⛔ The undo of the one made alone: refused, its stack as it was.
        let undone = session.undo(4);
        assert!(
            matches!(undone, Err(SessionError::TooManyEdits { .. })),
            "⛔⛔ an undo of {} edits in a room was not refused as too many — it reached nobody: \
             {:?}",
            MAX_EDITS + 1,
            undone
                .as_ref()
                .map(|step| step.as_ref().map(|step| step.operation.edits.len()))
        );
        assert_eq!(
            session.history.undo_depth(session.author),
            undoable,
            "⛔ the refused undo moved the undo stack"
        );
        assert_eq!(
            session.project().log().len(),
            logged,
            "⛔ the undo reached the log"
        );
        assert!(
            session.drain_outbox().is_empty(),
            "⛔ the undo reached the outbox"
        );

        // ⛔ And its redo, undone alone and redone in a room.
        session.set_sharing(false);
        session.undo(5).unwrap();
        session.set_sharing(true);
        let _ = session.drain_outbox();
        let logged = session.project().log().len();
        let redone = session.redo(6);
        assert!(
            matches!(redone, Err(SessionError::TooManyEdits { .. })),
            "⛔⛔ a redo of {} edits in a room was not refused as too many — it reached nobody: \
             {:?}",
            MAX_EDITS + 1,
            redone
                .as_ref()
                .map(|step| step.as_ref().map(|step| step.operation.edits.len()))
        );
        assert_eq!(
            session.project().log().len(),
            logged,
            "⛔ the redo reached the log"
        );
        assert_eq!(session.history.redo_depth(session.author), 1);
        // ⚠ An ordinary step, the room hears.
        session.commit(notes_gesture(source_id, 8), 7).unwrap();
        assert_eq!(
            session.drain_outbox().len(),
            1,
            "⛔ an ordinary step was not sent"
        );
    }

    /// ⛔⛔ **#17 — FILE ▸ NEW DOES NOT OFFER BACK THE SESSION IT JUST LEFT.**
    ///
    /// ▶ A never-saved session's journal carries its own snapshot, which is
    /// what makes it an orphan — so the fresh session File ▸ New builds found
    /// it at once and offered to "recover" work the producer had just chosen to
    /// leave.
    #[test]
    fn file_new_does_not_offer_back_the_session_it_just_left() {
        let dir = scratch("new-leaves");
        let journal_dir = dir.join("journals");
        let author = AuthorId::new();
        let mut session = Session::new(author, &Template::factory(), 0, Some(journal_dir.clone()));
        for n in 0..3 {
            session
                .commit(
                    ops::add_track(Track::new(TrackKind::Audio, format!("Left {n}"))),
                    n,
                )
                .unwrap();
        }
        session.flush(FlushReason::Interval);

        session.start_over(&Template::factory(), 10);
        assert!(
            session.recovery_offer().is_none(),
            "⛔ File ▸ New offered to recover the session the producer just left"
        );
        // ⚠ Passed over, not destroyed: a later launch finds it exactly where a
        // quit without saving would have left it.
        drop(session);
        let next = Session::new(author, &Template::factory(), 0, Some(journal_dir));
        assert!(next
            .recovery_offer()
            .is_some_and(|offer| offer.from_unsaved_session));
    }

    /// ⛔⛔ **#18 — A SAVE WHILE A RECOVERY IS OFFERED DOES NOT REPLAY THE
    /// JOURNAL.** ▶ Every save re-measured the offer: a whole-project clone
    /// and a replay of the crashed journal, under the lock the playback worker
    /// takes every 20 ms.
    #[test]
    fn a_save_while_a_recovery_is_offered_does_not_replay_the_journal() {
        let dir = scratch("save-offer-replay");
        let path = dir.join("song.wavelyne");
        let (author, track_id, journal_dir) = a_crash_after_saving(&dir, &path);
        let mut next = Session::new(author, &Template::factory(), 0, Some(journal_dir));
        next.open(&path, 20).unwrap();
        assert!(next.recovery_offer().is_some());
        next.commit(ops::add_track(Track::new(TrackKind::Audio, "New")), 21)
            .unwrap();

        let before = replays();
        assert!(next.save(22).unwrap());
        assert_eq!(
            replays() - before,
            0,
            "⛔ a save replayed the crashed journal under the session lock"
        );
        let offer = next.recovery_offer().expect("the offer still stands");
        assert_eq!(offer.replayed, 8);
        assert!(next.accept_recovery());
        assert_eq!(next.project().track(track_id).unwrap().name, "Keys 7");
    }

    /// ⛔⛔ **F1, final review of 2026-09-25 (B #11) — A RECOVERY ACCEPTED IN A
    /// ROOM KNOWS WHAT ITS LOG ALREADY DECIDED.** ▶ `accept_recovery` replaced
    /// the project and kept the last-writer-wins table of the one before it, so
    /// a peer's edit stamped below the recovered work overwrote it here only.
    /// ⚠ And the generation moves: the project was replaced.
    #[test]
    fn a_recovery_accepted_in_a_room_refuses_an_edit_older_than_its_log() {
        let dir = scratch("recovery-in-room");
        let path = dir.join("song.wavelyne");
        let (author, track_id, journal_dir) = a_crash_after_saving(&dir, &path);
        let mut next = Session::new(author, &Template::factory(), 0, Some(journal_dir));
        next.open(&path, 20).unwrap();
        next.set_sharing(true);
        let before = next.generation();
        assert!(next.accept_recovery());
        assert!(
            next.generation() > before,
            "⛔ a recovery replaced the project unseen"
        );
        assert_eq!(next.project().track(track_id).unwrap().name, "Keys 7");

        // ⚠ A peer's rename, built before the last recovered one.
        let newest = next.project().log().lamport();
        let (kind, edits) = ops::rename_track(track_id, "Stale");
        let stale = Operation::new(AuthorId::new(), newest - 1, kind, edits, 30);
        let admitted = next
            .admit(
                &PeerId::new("00000000000000b2"),
                &Sync::publish(&stale).unwrap(),
            )
            .unwrap();
        assert!(
            admitted.operation.is_none(),
            "⛔⛔ a stale peer edit overwrote the recovered work"
        );
        assert_eq!(next.project().track(track_id).unwrap().name, "Keys 7");
    }

    /// ⛔ **#12 — THE SEAM COURIER NEVER GOES BACKWARDS.** ▶ Two `with_session`
    /// bodies that finish out of order publish the older serial last.
    #[test]
    fn the_seam_courier_never_goes_backwards() {
        let after_eight = publishable(0, 8);
        assert_eq!(
            publishable(after_eight, 7),
            8,
            "⛔ an older serial published last took the courier backwards"
        );
        assert_eq!(publishable(8, 9), 9);
        assert_eq!(publishable(3, u64::MAX), u32::MAX);
    }

    /// ⛔ **#16 — AN INTRODUCTION IS ANSWERED WITH THE ID THIS MACHINE SPELLS.**
    /// ▶ `AuthorId::parse` takes a braced, upper-case UUID; the page keyed the
    /// pair by that text, so a lookup by the id the log carries missed it.
    #[test]
    fn an_introduction_is_answered_with_the_canonical_id() {
        let author = AuthorId::new();
        let spelled = format!("{{{}}}", author.to_string().to_uppercase());
        let parsed = AuthorId::parse(&spelled).expect("Rust takes the braced spelling");
        let answer = Introduced::taken(parsed);
        assert_eq!(answer.author, Some(author.to_string()));
        assert!(answer.refused.is_none() && answer.failed.is_none());
    }
}
