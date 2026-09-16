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

use wavelyne_project::history::{History, Step};
use wavelyne_project::id::{AudioSourceId, AuthorId, TrackId};
use wavelyne_project::io::{self as project_io, RecentProjects};
use wavelyne_project::journal::{self, FlushReason, Journal, Recovery};
use wavelyne_project::kumite::{Battle, Turn};
use wavelyne_project::op::{Edit, OpKind, Operation, Value};
use wavelyne_project::peer::PeerId;
use wavelyne_project::project::ApplyError;
use wavelyne_project::sync::{Permissions, Sync, SyncError, Verdict};
use wavelyne_project::takeover::{Grant, Grants};
use wavelyne_project::template::Template;
use wavelyne_project::Project;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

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
    /// somebody remembers. ▶ Every [`TakeError`] is the peer being wrong — bytes
    /// that are not the take they said, a size nothing records, a sample this
    /// project never held — so this whole variant is a strike.
    #[error(transparent)]
    Take(#[from] TakeError),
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
    /// ⛔ **Whose bars are whose** — TASK-114. ⚠ Session state like `grants`:
    /// never saved, never loaded, dropped when the room closes.
    battle: Battle,
    history: History,
    journal: Option<Journal>,
    path: Option<PathBuf>,
    /// ⛔ Keys from the file this build did not understand — FR-010. They are
    /// carried through every save.
    unknown_keys: serde_json::Map<String, serde_json::Value>,
    /// The log length when the project was last written to disk, if it ever was.
    ///
    /// ⚠ **Dirtiness is derived rather than flagged.** A boolean somebody has to
    /// remember to set is a boolean that is wrong after the one code path that
    /// forgot; the log length cannot disagree with the log.
    ///
    /// ⚠ **`None` means "no file on disk corresponds to this log"** — a recovered
    /// session, before it is saved. It used to be `usize::MAX`, which is a flag
    /// wearing the derived field's name, and `log().len() - saved_at` is the
    /// obvious next expression anybody writes.
    saved_at: Option<usize>,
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
            // this"*. ⚠ Except the two that are **this machine's own disk saying
            // no**, which are nobody's fault.
            Self::Take(error) => {
                !matches!(error, TakeError::NotWritten(_) | TakeError::NoTakesFolder)
            }
            // ✅ This machine's own model, its own state, or its own permission —
            // never the sender's doing.
            Self::Apply(_) | Self::ReadOnly | Self::HandedOver { .. } => false,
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
        let project = template.open(author, now);
        let history = History::from_log(project.log().operations());
        let saved_at = project.log().len();
        let mut session = Self {
            author,
            project,
            history,
            journal: None,
            path: None,
            unknown_keys: serde_json::Map::new(),
            // ⚠ A brand-new project is NOT dirty. The tracks a template opened
            // are not work the producer would be upset to lose, and prompting
            // to save an untouched *New Project* on quit is the behaviour every
            // DAW gets complaints about.
            saved_at: Some(saved_at),
            read_only: false,
            sync: Sync::new(),
            grants: Grants::default(),
            battle: Battle::default(),
            outbox: Vec::new(),
            needed: std::collections::BTreeMap::new(),
            library: Vec::new(),
            sharing: false,
            recent: RecentProjects::new(),
            journal_dir,
            offered: None,
        };
        session.attach_journal();
        session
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

    /// Where it is saved, if it is.
    #[must_use]
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Whether there are changes the file on disk does not have.
    #[must_use]
    pub fn dirty(&self) -> bool {
        self.saved_at != Some(self.project.log().len())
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
        let applied = self.editable()?.commit(gesture, now)?;
        if let Some(operation) = &applied {
            self.landed(operation, true);
        }
        Ok(applied)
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
            if let Some(track) = self.grants.track_of_edit(&edit.target, &self.project) {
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

    /// ⛔ **Hand a track to a peer.** ⚠ Only this machine's own grants bind it —
    /// see `wavelyne_project::takeover`.
    ///
    /// ⛔ **The holder is a channel.** ▶ It needs no binding and no prior
    /// operation from them, so a peer who has joined and not yet written can be
    /// handed a track — which is the ordinary case, not an edge one.
    pub fn grant(&mut self, track: TrackId, holder: PeerId) {
        self.grants.give(track, holder);
    }

    /// ⛔⛔ **BEGIN A BATTLE** — TASK-114, § F-01.
    ///
    /// ⚠ `bars_per_turn` is resolved to ticks **here**, once, against the metre
    /// as it stands — see `wavelyne_project::kumite`'s header for why that
    /// conversion must never happen inside the predicate.
    ///
    /// ⚠ Answers `false` when the battle could not work: no order, no rounds,
    /// or more turns than the arena may hold.
    pub fn open_battle(
        &mut self,
        order: Vec<PeerId>,
        origin: u64,
        bars_per_turn: u32,
        rounds: u32,
    ) -> bool {
        let ticks = u64::from(bars_per_turn).saturating_mul(self.ticks_per_bar(origin));
        self.battle.start(order, origin, ticks, rounds)
    }

    /// ⛔ **Over.** ⚠ Everything written during it stays written.
    pub fn close_battle(&mut self) {
        self.battle.stop();
    }

    /// Every window, for the ruler and the panel.
    #[must_use]
    pub fn schedule(&self) -> Vec<Turn> {
        self.battle.schedule()
    }

    /// ⛔ **How long a bar is at this point on the timeline.**
    ///
    /// ⚠ **Read once, at the start of a battle, and then frozen into the
    /// windows.** A bar is `numerator × (4 / denominator) × ppq`, and the metre
    /// can change anywhere — so this is a fact about a moment, not a constant.
    fn ticks_per_bar(&self, at: u64) -> u64 {
        let metre = self
            .project
            .time_sig_map()
            .iter()
            .rfind(|mark| mark.tick <= at)
            .copied()
            .unwrap_or(wavelyne_project::project::TimeSigMark {
                tick: 0,
                numerator: 4,
                denominator: 4,
            });
        // ⛔⛔ **MULTIPLY BEFORE DIVIDING, AND THE THREE `.max(1)` GUARDS WERE
        // HIDING A WRONG ANSWER.**
        //
        // ⚠ This was `4 / denominator`, which is INTEGER division: every
        // denominator above 4 truncated to zero, and a `.max(1)` quietly rounded
        // it back up. ▶ A 6/8 project therefore got `6 × 1 × 960 = 5760` ticks
        // for a bar that is **2880** — and `Battle::start` freezes that into every
        // window, so the arena silently covered **twice** the bars the panel
        // claimed. The windows are what `Sync::admit` enforces.
        //
        // ⚠ A bar is `numerator × (4 / denominator) × ppq`; done in this order
        // it is exact for every metre, and `u64` has room to spare — 4/4 at 960
        // is 3840, and the largest representable metre here is nowhere near the
        // ceiling.
        u64::from(metre.numerator.max(1))
            .saturating_mul(4)
            .saturating_mul(u64::from(wavelyne_project::project::PPQ))
            / u64::from(metre.denominator.max(1))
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
    pub fn release_peer(&mut self, peer: &PeerId) {
        self.grants.release_holder(peer);
        self.sync.forget(peer);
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
    /// ⚠ **Every path that puts an operation in the log ends here** — `commit`,
    /// `undo`, `redo` and `admit` — so history, the journal and the room are one
    /// fact rather than three lines each of them has to remember.
    ///
    /// ⛔ **It was three lines each, and that is the shape this project keeps
    /// getting wrong.** `share` had to be remembered in `commit`, `undo` and
    /// `redo`, and deliberately NOT in `admit`; `commit`'s own docstring still
    /// claimed to be *"the one way an edit reaches the project"* after `admit`
    /// existed. ▶ A fourth path now has to hand its operation to this rather
    /// than remember what to call.
    ///
    /// `mine` is false for a peer's operation: it goes in the history and the
    /// journal like any other, and it must **not** be broadcast back.
    fn landed(&mut self, operation: &Operation, mine: bool) {
        self.history.observe(operation);
        self.journal_append(operation);
        // ⚠ **The table is fed for a peer's operation too**, and by
        // `Sync::admit` — see there. What must not happen is the echo.
        if mine {
            self.share(operation);
        }
        // ⛔⛔ **THE SEARCH FOR A PEER'S SAMPLE USED TO HAPPEN HERE, AND IT WAS A
        // REMOTE DENIAL OF SERVICE ON THE AUDIO THREAD** — TASK-116A.
        //
        // ▶ This funnel runs inside `with_session`, which holds the mutex the
        // playback worker takes every 20 ms. `relink_missing` walked up to
        // 200,000 directory entries and hashed up to 64 whole files under that
        // lock, on input a peer chose. ⚠ It has moved to [`Self::admit`], which is
        // the only path that ever reached it — the branch was guarded on `!mine`
        // and `admit` is the one caller that passes `false` — and which can hand
        // the work back to a caller that runs it with **no lock held**.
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
        if let Ok(text) = Sync::publish(operation) {
            // ⚠ **Bounded.** A room whose channel has stalled must not turn
            // into a growing buffer of a producer's whole session; the oldest
            // goes, because the newest is what a peer needs to catch up to and
            // an operation nobody sent is not a correctness problem —
            // last-writer-wins settles it on the next write.
            if self.outbox.len() >= MAX_OUTBOX {
                self.outbox.remove(0);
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
        self.sharing = sharing;
        if sharing {
            self.sync = Sync::new();
            for operation in self.project.log().operations() {
                self.sync.wrote(operation);
            }
        } else {
            // ⚠ Dropped with the room: nothing reads it, and the log can rebuild
            // it the moment another one opens.
            self.sync = Sync::new();
            self.outbox.clear();
            // ⛔⛔ **AND THE GRANTS, IN THE SAME PLACE** — TASK-112, § F-02.
            //
            // ▶ A grant only means anything while the holder is in the room. ⚠
            // Keeping one past the close would lock this producer out of their
            // own track for the rest of the session, by somebody who is no
            // longer there and cannot give it back — which is the exact shape
            // `release_holder` exists to prevent on a disconnect, arriving by a
            // different door.
            self.grants.clear();
            // ⛔ **And the battle**, for the same reason: a turn window means
            // nothing without the room whose peers it names.
            self.battle.stop();
        }
    }

    /// ⛔ **Everything waiting to go out**, and the queue is emptied.
    ///
    /// ⚠ Drained rather than read, because the page broadcasts what it is given
    /// and a second call must not send it all again.
    pub fn drain_outbox(&mut self) -> Vec<String> {
        std::mem::take(&mut self.outbox)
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
        let permissions = Permissions {
            grants: &self.grants,
            tracks: &self.project,
            battle: &self.battle,
            clips: &self.project,
        };
        let verdict = self.sync.admit(raw, from, author, clock, permissions)?;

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
        // ⛔ `mine: false` — it goes in the history and the journal like any
        // other operation, and it must never be broadcast back to the room it
        // came from.
        self.landed(&applied, false);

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
            // ⚠ Cloned because the guard borrows `self` and `history` is a field
            // of it — an undo step is one gesture, so this is a few edits.
            let edits = next.edits.clone();
            self.refuse_if_handed_over(&edits)?;
        }
        let step = self.history.undo(&mut self.project, self.author, now)?;
        if let Some(step) = &step {
            // ⛔⛔ **AN UNDO IS AN OPERATION AND THE ROOM HAS TO HEAR IT.**
            // ⚠ Easy to miss because it does not go through `commit`: an undo is
            // a *new* operation whose `undoes` names what it reversed, so a peer
            // that never received it keeps showing the change that was taken
            // back. ▶ `History::undo` has already told the history about it.
            let operation = step.operation.clone();
            self.journal_append(&operation);
            self.share(&operation);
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
            let edits = next.edits.clone();
            self.refuse_if_handed_over(&edits)?;
        }
        let step = self.history.redo(&mut self.project, self.author, now)?;
        if let Some(step) = &step {
            // ⚠ The same as undo, and for the same reason — a redo is another
            // operation, not the removal of one.
            let operation = step.operation.clone();
            self.journal_append(&operation);
            self.share(&operation);
        }
        Ok(step)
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
        project_io::save(&self.project, path, &self.unknown_keys)?;

        self.path = Some(path.to_path_buf());
        self.saved_at = Some(self.project.log().len());
        self.recent.touch(path, self.project.name(), now);

        if let Some(journal) = &mut self.journal {
            let _ = journal.flush(FlushReason::ProjectSaved);
        }
        self.reset_journal();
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
        self.project = opened.project.shared();
        // ⛔⛔ **A PEER'S UNKNOWN KEYS ARE DROPPED, NOT KEPT** — TASK-106B, found
        // by review. Keeping them would write a stranger's unrecognised JSON into
        // this producer's `.wavelyne` on the next save and re-send it to everybody
        // else in the room. ⚠ FR-010's round-trip promise is about a FILE the
        // producer chose to open, not about relaying bytes nobody can read.
        self.unknown_keys = serde_json::Map::new();
        // ⛔ **The person at this machine is the person at this machine** — the
        // same rule `adopt` carries, and for the same reason: the snapshot
        // arrives authored by the peer who sent it, and without this every
        // operation committed here afterwards would be attributed to them and
        // `Ctrl+Z` would find nothing.
        self.project.reauthor(self.author);
        self.history = History::from_log(self.project.log().operations());
        // ⚠ Everything derived from whatever was open before goes with it.
        self.sync = Sync::new();
        self.outbox.clear();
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
        if self.sharing {
            // ⚠ The table is rebuilt from the log that just arrived, so a peer's
            // older edit cannot overwrite something already in it.
            for operation in self.project.log().operations() {
                self.sync.wrote(operation);
            }
        }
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
        self.saved_at = None;
        self.read_only = matches!(opened.openness, wavelyne_project::file::Openness::ReadOnly);
        self.attach_journal();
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
    #[must_use]
    pub fn takes_to_send(&self, takes_dir: &Path) -> Vec<AudioSourceId> {
        let Ok(root) = takes_dir.canonicalize() else {
            return Vec::new();
        };
        let mut ids: Vec<AudioSourceId> = self
            .project
            .audio_sources()
            .filter(|source| source.recorded)
            .filter(|source| {
                source
                    .path
                    .as_ref()
                    .and_then(|path| Path::new(path).canonicalize().ok())
                    .is_some_and(|path| path.starts_with(&root))
            })
            .map(|source| source.id)
            .collect();
        // ⚠ Sorted, so the order two machines send in is the order a gate can
        // assert rather than whatever a map happened to iterate in.
        ids.sort();
        ids
    }

    /// ⛔ **One take's bytes, ready to encode** — TASK-106D.
    ///
    /// ⚠ **It re-asks [`Self::takes_to_send`] rather than trusting its caller.**
    /// The id comes back through the page, and a page can hand a command any
    /// string; the containment check is the whole licence boundary, so it lives
    /// on the read and not only on the listing.
    ///
    /// # Errors
    /// [`TakeError::NoSuchSource`] when the id is not one this machine may send,
    /// [`TakeError::TooLarge`] when the file grew past the bound, and
    /// [`TakeError::NotWritten`] carrying the reader's own sentence.
    pub fn take_bytes(&self, id: AudioSourceId, takes_dir: &Path) -> Result<Vec<u8>, SessionError> {
        if !self.takes_to_send(takes_dir).contains(&id) {
            return Err(TakeError::NoSuchSource.into());
        }
        let path = self
            .project
            .audio_source(id)
            .and_then(|source| source.path.clone())
            .ok_or(TakeError::NoSuchSource)?;
        // ⛔ **The size is asked before the bytes are read**, not after: reading
        // a file to find out it was too big is how a bound becomes an allocation
        // somebody else chose. ▶ `metadata` is one syscall.
        let size = std::fs::metadata(&path)
            .map_err(|error| TakeError::NotWritten(error.to_string()))?
            .len();
        if size > crate::takewire::MAX_TAKE_BYTES as u64 {
            return Err(TakeError::TooLarge {
                got: usize::try_from(size).unwrap_or(usize::MAX),
                limit: crate::takewire::MAX_TAKE_BYTES,
            }
            .into());
        }
        std::fs::read(&path).map_err(|error| TakeError::NotWritten(error.to_string()).into())
    }

    /// ⛔⛔ **A TAKE ARRIVED FROM A PEER: WRITE IT, AND POINT THE CLIP AT IT** —
    /// TASK-106D.
    ///
    /// ⛔⛔ **THESE BYTES ARE A STRANGER'S AND THIS FUNCTION WRITES A FILE**, so
    /// it is the most dangerous thing in the room feature and every step is a
    /// refusal rather than a fix-up:
    ///
    /// - **The id was parsed before it got here**, into an [`AudioSourceId`] —
    ///   a UUID. ⛔ That is what makes path traversal *structurally* impossible
    ///   rather than sanitised: the filename is that id, whose `Display` is hex
    ///   and hyphens, plus a scrubbed stem. See [`crate::takewire::file_name`].
    /// - **It must name a source this project holds and is missing.** A source
    ///   that already has a file is refused, which is also the flood bound: one
    ///   take per source, and the source closes the moment its bytes land.
    /// - **`create_new`**, so nothing ever overwrites an existing take — not a
    ///   peer's second attempt, not two peers, not a collision.
    /// - ⛔⛔ **The audio is hashed and must match what the project records.**
    ///   `AudioSource::sha256` is over the sample **data**, so this is
    ///   `data_sha256` and not a hash of the file — two files with different
    ///   metadata and the same audio are the same take, which is what that field
    ///   is for. ▶ Without it a peer substitutes their own audio for a clip in
    ///   somebody else's arrangement and it renders into their bounce.
    /// - **A file that fails any of it is removed**, so a refusal leaves the
    ///   takes folder exactly as it was.
    ///
    /// ⚠ **`relink_audio`, not `relink`.** `relink` only ever looks at sources
    /// carrying a `Need`, and a take has none by construction — calling it here
    /// would be a silent no-op that looked wired.
    ///
    /// # Errors
    /// [`SessionError::Take`], and every variant of it is a **strike**.
    pub fn take_in(
        &mut self,
        id: AudioSourceId,
        bytes: &[u8],
        takes_dir: &Path,
    ) -> Result<(), SessionError> {
        if bytes.len() > crate::takewire::MAX_TAKE_BYTES {
            return Err(TakeError::TooLarge {
                got: bytes.len(),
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
        let wanted_sha = source.sha256;
        let name = crate::takewire::file_name(&source.name, id);

        std::fs::create_dir_all(takes_dir).map_err(|_| TakeError::NoTakesFolder)?;
        let path = takes_dir.join(&name);
        {
            use std::io::Write as _;
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .map_err(|error| TakeError::NotWritten(error.to_string()))?;
            file.write_all(bytes)
                .and_then(|()| file.flush())
                .map_err(|error| TakeError::NotWritten(error.to_string()))?;
        }

        // ⛔⛔ **HASHED FROM THE FILE THAT LANDED, NOT FROM THE BUFFER.** ⚠ It is
        // the same read the arrangement will make, through the same decoder, so
        // bytes this build cannot open as audio are refused here rather than
        // drawing as a clip that plays nothing.
        let landed = wavelyne_explorer::peaks::data_sha256(&path).ok().flatten();
        if landed != Some(wanted_sha) {
            // ⚠ A refusal leaves nothing behind: a peer must not be able to fill
            // a producer's disk with files their project never points at.
            let _ = std::fs::remove_file(&path);
            return Err(TakeError::NotThatTake.into());
        }

        self.project
            .relink_audio(id, path.to_string_lossy().into_owned());
        Ok(())
    }

    fn adopt(
        &mut self,
        opened: wavelyne_project::file::Opened,
        path: &Path,
        now: i64,
        read_only: bool,
    ) {
        self.project = opened.project;
        self.unknown_keys = opened.unknown_keys;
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
        self.sync = Sync::new();
        self.outbox.clear();
        // ⚠ **And the search's answers**, which describe the project that was just
        // closed. ▶ Found by review — this function's own comment already records
        // that it patches derived state field by field and that every new field
        // has to be remembered here; `needed` was the third and was forgotten.
        self.needed.clear();
        self.saved_at = Some(self.project.log().len());
        self.path = Some(path.to_path_buf());
        self.read_only = read_only;
        self.recent.touch(path, self.project.name(), now);
        // ⛔ **ATTACH, never reset.** Resetting here discarded the journal of the
        // project that had just been opened — so opening a project after a crash
        // destroyed the very recovery it was about to be offered. ⚠ Found by
        // `a_crash_is_recovered_to_the_last_operation_and_only_when_accepted`,
        // and by nothing else: every piece worked, and the seam threw the
        // recovery away between them.
        self.attach_journal();
    }

    /// Takes the recovery offer, if there is one for this project.
    ///
    /// ⛔ **Offered, never applied.** [`Self::accept_recovery`] is a separate,
    /// deliberate act — replaying a journal over somebody's saved file without
    /// asking is the version of this feature that destroys work.
    #[must_use]
    pub fn recovery_offer(&self) -> Option<RecoveryOffer> {
        let recovery = self.pending_recovery()?;
        Some(RecoveryOffer {
            name: recovery.recovered.name().to_owned(),
            path: self.path.as_ref().map(|p| p.to_string_lossy().into_owned()),
            replayed: recovery.replayed as u32,
            ended_mid_record: recovery.ended_mid_record,
            skipped: recovery.skipped as u32,
            // ⚠ An orphan's journal is not the one named for this project.
            from_unsaved_session: self.journal_dir.as_ref().is_some_and(|dir| {
                recovery.journal_path != journal::journal_path_in(dir, &self.project)
            }),
        })
    }

    fn pending_recovery(&self) -> Option<Recovery> {
        let dir = self.journal_dir.as_ref()?;
        let path = journal::journal_path_in(dir, &self.project);
        // ⚠ **The journal is read before the project is cloned.** `attach_journal`
        // creates the file on every launch, so the ordinary no-crash path — every
        // launch — used to pay a whole-project deep copy to be told `None`.
        if path.is_file() && !journal::read(&path).map(|r| r.is_empty()).unwrap_or(true) {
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
    /// ⛔⛔ **A journal is named `<project id>.oscillatejournal`, and a session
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
        let keep = journal::journal_path_in(dir, &self.project);
        let orphan = journal::newest_orphan(dir, &keep, SystemTime::now())?;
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
            return false;
        };
        self.project = recovery.recovered;
        self.history = History::from_log(self.project.log().operations());
        // ⛔ Dirty by construction: the recovered work is NOT in the file, and
        // saying otherwise would let a producer quit and lose it a second time.
        self.saved_at = None;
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
            return false;
        };
        // ⚠ The handle first — see `reset_journal`.
        self.journal = None;
        let gone = journal::discard(&recovery.journal_path).is_ok();
        self.attach_journal();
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
        let path = journal::journal_path_in(dir.as_path(), &self.project);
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
            let path = journal::journal_path_in(dir.as_path(), &self.project);
            let _ = journal::discard(&path);
        }
        self.attach_journal();
    }

    fn journal_append(&mut self, operation: &Operation) {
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
        if self.path.is_none()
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
}
