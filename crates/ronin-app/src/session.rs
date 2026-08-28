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

use ronin_project::history::{History, Step};
use ronin_project::id::AuthorId;
use ronin_project::io::{self as project_io, RecentProjects};
use ronin_project::journal::{self, FlushReason, Journal, Recovery};
use ronin_project::op::{Edit, OpKind, Operation};
use ronin_project::project::ApplyError;
use ronin_project::template::Template;
use ronin_project::Project;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::store;

/// Where the recent-projects list is kept.
pub const RECENT_FILE: &str = "recent-projects.json";
/// Where the producer's own default session is kept.
pub const TEMPLATE_FILE: &str = "default-session.json";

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
    /// ⛔ Whether there are changes the `.ronin` on disk does not have.
    pub dirty: bool,
    /// Whether it may be edited. ⚠ False for a project a newer Ronin wrote.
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
}

/// Why the session refused.
///
/// ⛔ **A refusal is not "nothing changed", and conflating them was a real
/// defect.** `Project::commit` returns `Ok(None)` for a gesture that turned out
/// to be a no-op — a drag that ended where it started — and the seam used to
/// return the same thing when a read-only project refused the edit. The
/// producer then pressed an enabled *Undo* on a project a newer Ronin wrote and
/// got silence, which is the failure `src/state/project.ts` names as the one
/// this application is least allowed to have.
#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    /// The project came from a newer Ronin and may only be read.
    #[error("this project was saved by a newer Ronin and can only be read")]
    ReadOnly,
    /// The operation itself was refused — see [`ApplyError`].
    #[error(transparent)]
    Apply(#[from] ApplyError),
}

/// Everything about the open project that the application owns.
pub struct Session {
    author: AuthorId,
    project: Project,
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
    recent: RecentProjects,
    journal_dir: Option<PathBuf>,
    /// The path the producer most recently chose, through a picker or a recent
    /// row — whether or not opening it worked.
    ///
    /// ⛔ **This is what makes a path from the webview trustworthy.** A page can
    /// hand any string to a command; it cannot make the producer pick a file.
    /// A path is accepted only if it is this one, the open project's, or a row
    /// in the recent list. ⚠ It survives a **failed** open on purpose: a file
    /// from a newer Ronin is refused, and *Open read-only* is the follow-up on
    /// exactly that path.
    offered: Option<PathBuf>,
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

    /// ⛔ **Whether Ronin already has a record of this path.**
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
        let applied = self.editable()?.commit(gesture, now)?;
        if let Some(operation) = &applied {
            self.history.observe(operation);
            self.journal_append(operation);
        }
        Ok(applied)
    }

    /// Undoes this author's last operation.
    pub fn undo(&mut self, now: i64) -> Result<Option<Step>, SessionError> {
        if self.read_only {
            return Err(SessionError::ReadOnly);
        }
        let step = self.history.undo(&mut self.project, self.author, now)?;
        if let Some(step) = &step {
            self.journal_append(&step.operation);
        }
        Ok(step)
    }

    /// Redoes this author's last undo.
    pub fn redo(&mut self, now: i64) -> Result<Option<Step>, SessionError> {
        if self.read_only {
            return Err(SessionError::ReadOnly);
        }
        let step = self.history.redo(&mut self.project, self.author, now)?;
        if let Some(step) = &step {
            self.journal_append(&step.operation);
        }
        Ok(step)
    }

    /// Writes the project to `path`.
    ///
    /// ⛔ **The journal is flushed and then thrown away**, in that order: the
    /// `.ronin` now holds everything the journal did, so keeping it would offer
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
        // from a newer Ronin is still a path *Open read-only* may follow up on.
        self.remember_offer(path);
        let opened = project_io::open(path)?;
        self.adopt(opened, path, now, false);
        Ok(())
    }

    /// Opens a project a newer Ronin wrote, read-only.
    ///
    /// ⚠ Only after [`Self::open`] has refused it and the producer has been told
    /// why.
    pub fn open_read_only(&mut self, path: &Path, now: i64) -> Result<(), project_io::IoError> {
        let opened = project_io::open_read_only(path)?;
        self.adopt(opened, path, now, true);
        Ok(())
    }

    fn adopt(
        &mut self,
        opened: ronin_project::file::Opened,
        path: &Path,
        now: i64,
        read_only: bool,
    ) {
        self.project = opened.project;
        self.unknown_keys = opened.unknown_keys;
        self.history = History::from_log(self.project.log().operations());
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
        })
    }

    fn pending_recovery(&self) -> Option<Recovery> {
        let dir = self.journal_dir.as_ref()?;
        let path = journal::journal_path_in(dir, &self.project);
        // ⚠ **The journal is read before the project is cloned.** `attach_journal`
        // creates the file on every launch, so the ordinary no-crash path — every
        // launch — used to pay a whole-project deep copy to be told `None`.
        if !path.is_file() || journal::read(&path).map(|r| r.is_empty()).unwrap_or(true) {
            return None;
        }
        journal::recover(self.project.clone(), &path).ok().flatten()
    }

    /// Accepts the recovery. ⚠ The `.ronin` on disk is untouched until a save.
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
        true
    }

    /// Throws the recovery away. ⛔ Discard means discard.
    pub fn discard_recovery(&mut self) -> bool {
        let Some(dir) = self.journal_dir.clone() else {
            return false;
        };
        let path = journal::journal_path_in(dir.as_path(), &self.project).clone();
        // ⚠ The handle first — see `reset_journal`.
        self.journal = None;
        let gone = journal::discard(&path).is_ok();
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
    /// ⛔ **Only where the `.ronin` on disk now holds everything the journal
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

/// Reads the recent-projects list from Ronin's data directory.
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

/// The producer's own default session, or Ronin's factory one.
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

/// Where journals live. ⚠ In Ronin's data directory, not beside the project —
/// see [`journal::journal_path_in`].
#[must_use]
pub fn journal_dir() -> Option<PathBuf> {
    store::sub_dir("Journals")
}

#[cfg(test)]
mod tests {
    use super::*;
    use ronin_project::ops;
    use ronin_project::track::{Track, TrackKind};

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join("ronin-session-tests").join(name);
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
        let path = dir.join("song.ronin");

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
        let path = dir.join("song.ronin");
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
        let path = dir.join("song.ronin");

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
        assert_eq!(reopened.project(), &before);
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
        let path = dir.join("song.ronin");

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
        let path = dir.join("song.ronin");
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
        let path = dir.join("newer.ronin");

        let mut source = fresh_session(&dir);
        source
            .commit(ops::add_track(Track::new(TrackKind::Audio, "T")), 1)
            .unwrap();
        source.save_as(&path, 2).unwrap();

        // Bump the schema in the saved file.
        let bytes = std::fs::read(&path).unwrap();
        let directory = ronin_project::file::Directory::parse(&bytes).unwrap();
        let entry = *directory.manifest_entry().unwrap();
        let manifest = directory.payload(&bytes, &entry).unwrap();
        let mut value: serde_json::Value = serde_json::from_slice(manifest).unwrap();
        value["schemaVersion"] = serde_json::json!(ronin_project::SCHEMA_VERSION + 1);
        let mut writer = ronin_project::file::Writer::new();
        writer.push(
            ronin_project::file::ChunkKind::Manifest,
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
                ronin_project::SCHEMA_VERSION + 1
            )),
            "the newer file was overwritten with this build's schema"
        );
    }

    #[test]
    fn a_path_the_producer_never_chose_is_not_one_ronin_knows() {
        // ⛔ **The rule the project commands enforce.** A page can hand any
        // string to a Tauri command; it cannot pick a file for somebody. So a
        // path is accepted only if Ronin already has a record of it.
        //
        // ⚠ Without this, `project_reveal`s check was circular: open any path,
        // and a successful open put it in the very list that check consults.
        let dir = scratch("knows");
        let mut session = fresh_session(&dir);

        assert!(!session.knows(Path::new("/etc/shadow")));
        assert!(!session.knows(&dir.join("never-chosen.ronin")));

        // The picker's result is the producer's own act.
        let chosen = dir.join("song.ronin");
        session.remember_offer(&chosen);
        assert!(session.knows(&chosen));

        // So is a row in the recent list.
        let mut recent = session.recent().clone();
        recent.touch(Path::new("/songs/old.ronin"), "Old", 1);
        session.set_recent(recent);
        assert!(session.knows(Path::new("/songs/old.ronin")));
        assert!(!session.knows(Path::new("/songs/other.ronin")));
    }

    #[test]
    fn a_refused_open_still_leaves_a_path_read_only_may_follow_up_on() {
        // ⚠ `open` records the path BEFORE it reads, precisely so that a file
        // refused for being from a newer Ronin is still known to
        // `project_open_read_only` — which is the whole point of that command.
        let dir = scratch("refused-but-known");
        let mut session = fresh_session(&dir);
        let path = dir.join("not-a-project.ronin");
        std::fs::write(&path, b"this is not a Ronin project").unwrap();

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
        let pattern = ronin_project::source::MidiSource::empty("Verse", 3840);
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
