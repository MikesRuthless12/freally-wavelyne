//! ⛔⛔ **"REPORT THIS"** (owner, 2026-10-01): an error Wavelyne made, or a
//! crash, offered to the producer as a report on the product's docs-site report
//! page — <https://freallyproducts.com/freally-wavelyne/report/>.
//!
//! `freally-report` (`crates/freally-report`, Freally MIDI Master's `report/`
//! at `shared-v7`, imported byte for byte) makes the report — the facts,
//! signed, as the report page's address — and keeps a panic for the next
//! launch. This module decides **when** Wavelyne offers one. It is Flipcopy's
//! `plugin/src/report.rs` by way of MIDI Master's, because Wavelyne's commands
//! answer the way MIDI Master's bridge does: with a sentence
//! (`Result<T, String>`), not a key.
//!
//! - ⛔ **Only for a failure of the app, never a refusal of the producer's
//!   input.** Every `Err(String)` a command answers with is a refusal — nothing
//!   armed, a song past ten minutes, a project from a newer Wavelyne — *unless*
//!   it was made by [`fault`], which is called only where Wavelyne itself
//!   failed: a file it could not write or read, a lock an earlier failure left
//!   wedged, a render it could not finish, a sidecar that would not start.
//!   [`REPORTABLE`] is the one list of what those are, and
//!   `the_reportable_faults_are_the_apps_failures` pins it by name.
//! - ⛔ **The page holds an id, never the facts.** [`fault`] is
//!   `#[track_caller]`: where the error was made (`file:line:col`) is kept here,
//!   in a bounded ledger of recent faults ([`MAX_FAULTS`]). The page asks for
//!   the id of the words it is showing (`report_find`) and opens it by that id
//!   (`report_open`), and this signs what the ledger holds. A page cannot forge
//!   where Wavelyne failed.
//! - ⛔ **A build without a key offers nothing** ([`Key::from_build`]): every
//!   development and CI build has none, so no fault is recorded, no Report
//!   button appears and no crash is kept.
//! - ⛔ **Nothing before the agreement is accepted.** The agreement lives in the
//!   page's preferences (`src/state/eula.ts`); [`agreed`] reads that document
//!   from disk the way `wavelyne_app::update::may_check` reads the update
//!   toggle — never from an argument the page passes — and every report
//!   command refuses without it. The page refuses too, against the exact hash
//!   only it can compute (`src/lib/report.ts`).
//! - ⛔ **A panic caught where Wavelyne goes on is a fault, not a kept crash**
//!   ([`catching`]): the hook kept it for the next launch, but the app did not
//!   stop — so the crash file is put back as it was and the panic is offered
//!   now, with its message and its exact place.
//! - ⛔ **Nothing is sent, and there is no network code here.** Reporting asks
//!   the operating system to open the report page in the producer's browser
//!   (`freally_report::open`, which refuses every other address); the page
//!   shows the facts read-only and only the producer presses Send.
//!
//! ⚠ **One deliberate difference from the two siblings.** § F-28 promises that
//! a report carries no file path from the producer's disk and no project name,
//! so every message here goes through `wavelyne_app::crash::redact` after the
//! home folder is written `~` ([`scrub`]) — the redactor the local crash
//! reports already use. A path the siblings would have kept (`D:\Music\…`)
//! becomes `<path>`.

use std::collections::VecDeque;
use std::io;
use std::panic::{self, AssertUnwindSafe, Location};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use freally_report::{crash, Facts, Key, Kind};
use wavelyne_app::store;
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

/// The product's slug on the report page and in the backend.
pub const SLUG: &str = "wavelyne";

/// What a report says Wavelyne was running in. ⚠ Always this: Wavelyne is a
/// desktop application, never a plugin inside somebody else's host.
pub const HOST: &str = "standalone";

/// The most faults kept for `report_open`; the oldest goes first.
pub const MAX_FAULTS: usize = 16;

/// How much of a page crash's own words a report carries.
const MAX_PAGE_MESSAGE: usize = 500;

/// `debug` or `release`: what a report says this build is.
pub const BUILD: &str = if cfg!(debug_assertions) {
    "debug"
} else {
    "release"
};

/// What a report says a fault was — the `type` on the report page.
pub mod faults {
    /// A file the operating system would not let Wavelyne write: a project, a
    /// take, its own takes folder.
    pub const NOT_SAVED: &str = "files.notSaved";
    /// A project the operating system would not let Wavelyne read.
    pub const UNREADABLE: &str = "files.unreadable";
    /// An export it rendered and could not write where the producer chose: the
    /// companion folder, the timelapse, the session card.
    pub const EXPORT_FAILED: &str = "export.writeFailed";
    /// A render it could not build or finish — the graph, the offline renderer,
    /// the encoder. ⚠ Not a song past the limit or a machine without the
    /// memory: those are refusals, said up front.
    pub const RENDER_FAILED: &str = "export.renderFailed";
    /// A lock an earlier failure left poisoned — the project, the recorder,
    /// the mixer. Only a panic on another thread does that.
    pub const WEDGED: &str = "state.wedged";
    /// The room sidecar broke, and broke again after a restart.
    pub const SIDECAR_FAILED: &str = "room.sidecarFailed";
    /// The window's page threw while drawing (`ErrorBoundary`), told to Rust
    /// by `crash_write_page`.
    pub const PAGE_CRASH: &str = "page.crashed";
}

/// ⛔ **The faults that are the app's failures** — the only errors that offer a
/// Report button. Every other error a command answers with is a refusal and
/// never offers one. `the_reportable_faults_are_the_apps_failures` pins this
/// list by name, and `every_reportable_fault_is_made_somewhere` holds each one
/// to a real call site.
///
/// ⚠ A panic caught by [`catching`] is reported under the panic's own type
/// (`panic in thread '…'`, as a kept crash is), so it is not on this list: it
/// is offered through its own door.
pub const REPORTABLE: [&str; 7] = [
    faults::NOT_SAVED,
    faults::UNREADABLE,
    faults::EXPORT_FAILED,
    faults::RENDER_FAILED,
    faults::WEDGED,
    faults::SIDECAR_FAILED,
    faults::PAGE_CRASH,
];

/// Whether `error_type` is one of the app's failures.
pub fn reportable(error_type: &str) -> bool {
    REPORTABLE.contains(&error_type)
}

/// The key this build was made with — `FREALLY_REPORT_KEY` at compile time,
/// which only `scripts/release-local.mjs` sets — read once.
///
/// ⛔ **Compile time only.** A key read from the environment at run time would
/// let anybody's shell decide what this build signs.
pub fn build_key() -> Option<Key> {
    static KEY: OnceLock<Option<Key>> = OnceLock::new();
    KEY.get_or_init(|| Key::from_build(option_env!("FREALLY_REPORT_KEY")))
        .clone()
}

/// The facts every report from this build shares.
fn facts() -> Facts {
    Facts::new(SLUG, wavelyne_app::BuildInfo::current().version, BUILD, HOST)
}

/// ⛔ **Keep every panic for the next launch** — in a build that can report
/// one, with a crash folder to keep it in. Called from `main` **after**
/// `install_panic_hook`, which `crash::install` chains: a panic writes the
/// pending report, then Wavelyne's own crash report (§ F-28), then the
/// default line on stderr.
///
/// ⚠ **The same folder as § F-28's reports**, and neither half mistakes the
/// other's file: `crash-pending.json` is not a `panic-<at>` or a `page-<at>`
/// name, so `wavelyne_app::crash::list_in` and its prune pass over it.
pub fn keep_crashes() {
    if build_key().is_none() {
        return;
    }
    if let Some(dir) = store::crash_dir() {
        crash::install(&dir, facts());
    }
}

/// ⛔ **Whether this machine has accepted the agreement** — the report
/// commands' gate. See [`agreed_in`].
pub fn agreed() -> bool {
    agreed_in(store::read_document(store::PREFERENCES_FILE).as_deref())
}

/// Whether the preferences `document` holds an acceptance of the agreement.
///
/// ⚠ **The record's shape, not its hash.** Which agreement the hash names is
/// the page's question — `src/state/eula.ts` is the one reader of `EULA.md` and
/// the one implementation of its hash, and a second copy here would be two
/// answers to "has it changed?". What Rust can say without one is whether this
/// machine has agreed to *anything*, with every field `readEula` demands; the
/// page checks the exact hash before it ever asks.
pub fn agreed_in(document: Option<&str>) -> bool {
    let parsed = document.and_then(|text| serde_json::from_str::<Value>(text).ok());
    let Some(eula) = parsed.as_ref().and_then(|value| value.get("eula")) else {
        return false;
    };
    let hash = eula.get("versionHash").and_then(Value::as_str);
    let at = eula.get("acceptedAt").and_then(Value::as_f64);
    let version = eula.get("appVersion");
    hash.is_some_and(|hash| !hash.is_empty())
        && at.is_some_and(f64::is_finite)
        && version.is_some_and(Value::is_string)
}

/// A crash kept from an earlier run (`report_pending`), for the crash notice in
/// Settings ▸ General to offer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/bindings/")]
pub struct PendingCrash {
    /// What the panic said, with no local path in it.
    pub message: String,
    /// Where it panicked, `file:line:col`, with no local path in it.
    pub location: String,
    /// Unix seconds.
    #[ts(type = "number")]
    pub time: u64,
}

/// A fault the page was shown, kept so `report_open` can sign it.
#[derive(Debug, Clone, PartialEq)]
pub struct Fault {
    /// Its id — all the page is ever given.
    pub id: u32,
    /// The words the page was given — what `report_find` matches.
    pub shown: String,
    /// What the report says.
    pub facts: Facts,
}

/// How a report page is opened: the OS's browser, or a test's recorder.
pub type Opener = Arc<dyn Fn(&str) -> io::Result<()> + Send + Sync>;

/// The faults this process made, and the key that signs them.
///
/// ⚠ **One ledger for the process ([`global`])**: a fault is made deep inside
/// a command, a take or the room's sidecar, none of which holds a handle to
/// anything but its own state — and the windows are one producer's.
pub struct Reports {
    key: Option<Key>,
    /// Where a crash is kept (`crash-pending.json`).
    crash_dir: Option<PathBuf>,
    faults: Mutex<VecDeque<Fault>>,
    next: AtomicU32,
    open: Opener,
}

/// ⛔ Never the key: a `Debug` must not print the secret.
impl std::fmt::Debug for Reports {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reports")
            .field("offered", &self.offered())
            .finish_non_exhaustive()
    }
}

/// The process's ledger: this build's key and this machine's crash folder.
///
/// ⚠ **Under `cfg(test)` it holds a test key and opens nothing**, so a unit
/// test can see a real call site record its fault, and no test ever starts a
/// browser or writes into the producer's crash folder.
pub fn global() -> &'static Reports {
    static GLOBAL: OnceLock<Reports> = OnceLock::new();
    GLOBAL.get_or_init(|| {
        #[cfg(not(test))]
        {
            Reports::new(build_key(), store::crash_dir())
        }
        #[cfg(test)]
        {
            Reports::opening_with(Some(tests::key()), None, Arc::new(|_: &str| Ok(())))
        }
    })
}

/// ⛔ **Make `message` a reportable fault of type `error_type`, here** — the one
/// door an error becomes the app's failure through. `#[track_caller]`: the
/// report names the line that called this. The message comes back unchanged,
/// for the `Err` it goes on to be.
///
/// ⚠ **Call it where the final words are made.** The page finds a fault by the
/// exact text it was shown, so a fault whose message a caller then rewords is a
/// fault no page can find.
#[track_caller]
pub fn fault(error_type: &'static str, message: impl Into<String>) -> String {
    fault_at(error_type, message, Location::caller())
}

/// [`fault`], made at `at` — for a `#[track_caller]` helper that only builds
/// errors for its callers (`with_session`), so the report names the caller's
/// line rather than the helper's. ⚠ A closure inside such a helper is not
/// `#[track_caller]` itself: the helper takes `Location::caller()` on entry and
/// hands it here.
pub fn fault_at(
    error_type: &'static str,
    message: impl Into<String>,
    at: &'static Location<'static>,
) -> String {
    let message = message.into();
    global().record(Kind::Error, error_type, &message, at);
    message
}

/// The page threw while drawing (`crash_write_page`): a fault the dialog can
/// offer, found by the words the page sent. ⛔ **The location is this call's**,
/// never the page's — what the page says is its own claim, and where Wavelyne
/// heard it is the one fact it cannot forge.
#[track_caller]
pub fn page_crash(message: &str) -> Option<u32> {
    global().page_crash_at(message, Location::caller())
}

/// ⛔ **Run `work`, catching a panic in it**: the words the page is shown, and
/// — in a build that can report — a fault at the panic's own place. See
/// [`Reports::catching`].
pub fn catching<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    global().catching(work)
}

/// A project the operating system would not give up is Wavelyne failing to
/// read it; one this build cannot open — a newer format, a damaged file — is
/// the file being refused, and the producer is told why. `#[track_caller]`.
#[track_caller]
pub fn opened(error: &wavelyne_project::io::IoError) -> String {
    use wavelyne_project::io::IoError;
    let words = error.to_string();
    match error {
        IoError::Disk { .. } => fault(faults::UNREADABLE, words),
        IoError::Format(_) => words,
    }
}

/// A project Wavelyne could not write is always its own failure — whether the
/// disk said no or the bytes could not be made. `#[track_caller]`.
#[track_caller]
pub fn not_saved(error: &wavelyne_project::io::IoError) -> String {
    fault(faults::NOT_SAVED, error.to_string())
}

/// The companion export's split. ⛔ An exhaustive match with no `_` arm, as
/// `is_hostile` is: a new variant is a decision, never a default.
/// `#[track_caller]`.
#[track_caller]
pub fn companion(error: &wavelyne_app::companion::CompanionError) -> String {
    use wavelyne_app::bounce::BounceError;
    use wavelyne_app::companion::CompanionError;
    let words = error.to_string();
    match error {
        CompanionError::Io(_) => fault(faults::EXPORT_FAILED, words),
        CompanionError::Bounce(BounceError::Graph(_) | BounceError::Render(_)) => {
            fault(faults::RENDER_FAILED, words)
        }
        // ⚠ An empty arrangement, a song past the limit, a machine without the
        // memory: each said up front, in words the producer can act on.
        CompanionError::Bounce(
            BounceError::Empty | BounceError::TooLong { .. } | BounceError::NoMemory { .. },
        ) => words,
    }
}

/// The timelapse's split — exhaustive, as [`companion`]. `#[track_caller]`.
#[track_caller]
pub fn timelapse(error: &wavelyne_app::timelapse::TimelapseError) -> String {
    use wavelyne_app::timelapse::TimelapseError;
    let words = error.to_string();
    match error {
        TimelapseError::Write(_) => fault(faults::EXPORT_FAILED, words),
        TimelapseError::Encode(_) => fault(faults::RENDER_FAILED, words),
        // ⚠ A session too short to sample is the session, not Wavelyne.
        TimelapseError::TooShort => words,
    }
}

impl Reports {
    /// This build's key, keeping crashes in `crash_dir`.
    pub fn new(key: Option<Key>, crash_dir: Option<PathBuf>) -> Self {
        Self::opening_with(key, crash_dir, Arc::new(freally_report::open))
    }

    /// No key and nowhere to keep a crash: nothing is ever offered. ⚠ Tests
    /// only — this is a binary, so an item nothing calls is dead code.
    #[cfg(test)]
    pub fn off() -> Self {
        Self::new(None, None)
    }

    /// As [`Reports::new`], opening report pages with `open` (a test's recorder).
    pub fn opening_with(key: Option<Key>, crash_dir: Option<PathBuf>, open: Opener) -> Self {
        Self {
            key,
            crash_dir,
            faults: Mutex::default(),
            next: AtomicU32::new(1),
            open,
        }
    }

    /// Whether this build can make a report at all.
    pub fn offered(&self) -> bool {
        self.key.is_some()
    }

    fn faults(&self) -> MutexGuard<'_, VecDeque<Fault>> {
        self.faults.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keep a fault the page was shown as `shown`, made at `at`; its id. None
    /// in a build that cannot report, and for a type that is not one of the
    /// app's failures.
    pub fn record(
        &self,
        kind: Kind,
        error_type: &str,
        shown: &str,
        at: &Location<'_>,
    ) -> Option<u32> {
        debug_assert!(reportable(error_type), "{error_type} is not in REPORTABLE");
        if !self.offered() || !reportable(error_type) {
            return None;
        }
        let location = freally_report::clean_location(at.file(), at.line(), at.column());
        let facts = facts().failure(kind, error_type, &scrub(shown), &location);
        Some(self.keep(shown, facts))
    }

    /// The ledger itself: `facts`, found by `shown`; its id. The oldest goes
    /// past [`MAX_FAULTS`].
    ///
    /// ⚠ **A repeat of the newest fault is that fault** — the same words, of the
    /// same kind and type, made at the same place. `with_session` and
    /// `seam_state` sit under commands the page re-reads; against a wedged lock
    /// each would otherwise push every other fault out of the ledger by failing
    /// the same way again and again.
    fn keep(&self, shown: &str, facts: Facts) -> u32 {
        let mut faults = self.faults();
        if let Some(newest) = faults.back().filter(|newest| {
            newest.shown == shown
                && newest.facts.kind == facts.kind
                && newest.facts.error_type == facts.error_type
                && newest.facts.location == facts.location
        }) {
            return newest.id;
        }
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        while faults.len() >= MAX_FAULTS {
            faults.pop_front();
        }
        faults.push_back(Fault {
            id,
            shown: shown.to_owned(),
            facts,
        });
        id
    }

    /// [`page_crash`], into this ledger. The report carries the page's first
    /// line, at most [`MAX_PAGE_MESSAGE`] characters of it; the page finds it
    /// by everything it sent.
    fn page_crash_at(&self, shown: &str, at: &Location<'_>) -> Option<u32> {
        if !self.offered() {
            return None;
        }
        let first: String = shown
            .lines()
            .next()
            .unwrap_or_default()
            .chars()
            .take(MAX_PAGE_MESSAGE)
            .collect();
        let location = freally_report::clean_location(at.file(), at.line(), at.column());
        let facts = facts().failure(Kind::Crash, faults::PAGE_CRASH, &scrub(&first), &location);
        Some(self.keep(shown, facts))
    }

    /// `report_find`: the newest fault the page was shown as `shown` — none for
    /// a refusal, or in a build that cannot report.
    pub fn find(&self, shown: &str) -> Option<u32> {
        if !self.offered() || shown.is_empty() {
            return None;
        }
        self.faults()
            .iter()
            .rev()
            .find(|fault| fault.shown == shown)
            .map(|fault| fault.id)
    }

    /// The fault kept under `id`.
    pub fn fault(&self, id: u32) -> Option<Fault> {
        self.faults().iter().find(|fault| fault.id == id).cloned()
    }

    /// `report_open`: the fault kept under `id`, signed, opened on the report
    /// page in `lang` (empty: the page follows the browser's language).
    pub fn open(&self, id: u32, lang: &str) -> Result<(), String> {
        let key = self.key.as_ref().ok_or_else(unavailable)?;
        let fault = self.fault(id).ok_or_else(unavailable)?;
        (self.open)(&freally_report::url(&fault.facts, key, lang)).map_err(|_| unavailable())
    }

    /// The crash kept from an earlier run, if this build keeps crashes.
    fn kept(&self) -> Option<Facts> {
        if !self.offered() {
            return None;
        }
        crash::pending(self.crash_dir.as_deref()?)
    }

    /// `report_pending`: the crash kept from an earlier run — none in a build
    /// that cannot report it.
    pub fn pending(&self) -> Option<PendingCrash> {
        let kept = self.kept()?;
        Some(PendingCrash {
            message: scrub(&kept.message),
            location: kept.location,
            time: kept.time,
        })
    }

    /// `report_kept_crash`: report the kept crash (`send`) — then, or instead,
    /// forget it. A report the OS would not open is kept, to try again.
    pub fn kept_crash(&self, send: bool, lang: &str) -> Result<(), String> {
        if send {
            let key = self.key.as_ref().ok_or_else(unavailable)?;
            let mut kept = self.kept().ok_or_else(unavailable)?;
            kept.message = scrub(&kept.message);
            (self.open)(&freally_report::url(&kept, key, lang)).map_err(|_| unavailable())?;
        }
        if let Some(dir) = &self.crash_dir {
            crash::clear(dir);
        }
        Ok(())
    }

    /// ⛔ **Run `work`, catching a panic in it** — Flipcopy's `catching`, for a
    /// command that answers with words. A refusal or a fault `work` returns
    /// comes back as it was; a panic comes back as [`caught_words`], kept as a
    /// fault at the panic's own place where this build can report.
    ///
    /// ⚠ The work is asserted unwind safe: a caught panic ends the work that
    /// panicked, and nothing it held is used again — a lock it held is
    /// poisoned, and every later use of it says so ([`faults::WEDGED`]).
    pub fn catching<T>(&self, work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        let earlier = self.kept();
        match panic::catch_unwind(AssertUnwindSafe(work)) {
            Ok(answer) => answer,
            Err(payload) => {
                let said = payload
                    .downcast_ref::<&str>()
                    .map(|said| (*said).to_owned())
                    .or_else(|| payload.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "panic".to_owned());
                let words = caught_words(&said);
                let _ = self.caught(earlier, &words);
                Err(words)
            }
        }
    }

    /// A panic this thread just had caught: the hook kept it as a crash, but
    /// ⛔ **the app did not stop** — so no crash is left for the next launch
    /// (the one kept from before, if any, is put back), and the panic becomes
    /// a fault the page was shown as `shown`, with its message and its exact
    /// place.
    fn caught(&self, earlier: Option<Facts>, shown: &str) -> Option<u32> {
        if !self.offered() {
            return None;
        }
        let dir = self.crash_dir.as_deref()?;
        let thread = format!(
            "panic in thread '{}'",
            std::thread::current().name().unwrap_or("unnamed")
        );
        // ⚠ this thread's, or another's crash is not this panic to clear
        let panicked = crash::pending(dir)
            .filter(|kept| kept.kind == Kind::Panic && kept.error_type == thread)?;
        match &earlier {
            Some(earlier) => {
                let _ = crash::write(dir, earlier);
            }
            None => crash::clear(dir),
        }
        let facts = facts().failure(
            Kind::Panic,
            &panicked.error_type,
            &scrub(&panicked.message),
            &panicked.location,
        );
        Some(self.keep(shown, facts))
    }
}

/// What the page is shown for a panic [`catching`] caught: what went wrong, in
/// the panic's own words, since they are the only clue there is.
pub fn caught_words(said: &str) -> String {
    format!("something inside Wavelyne failed while doing that: {said}")
}

/// The report's own refusal. ⚠ Never a fault: a Report button that could not
/// open is not itself a thing to report.
pub fn unavailable() -> String {
    "the report page could not be opened".to_owned()
}

/// ⛔ `text` as a report may carry it: the home folder written `~`, as the
/// siblings write it, and then — Wavelyne's own rule, § F-28 — every other
/// absolute path and every address taken out by the redactor the local crash
/// reports use.
pub fn scrub(text: &str) -> String {
    wavelyne_app::crash::redact(&without_home(text))
}

/// `text` with the home folder written `~`: a path in an error, or a page's
/// message, can name the producer, and a report carries no local path
/// (`freally_report::clean_location` does the same for a location).
fn without_home(text: &str) -> String {
    ["USERPROFILE", "HOME"]
        .into_iter()
        .filter_map(std::env::var_os)
        .fold(text.to_owned(), |text, home| {
            replace_ignoring_case(
                &text,
                home.to_string_lossy().trim_end_matches(['\\', '/']),
                "~",
            )
        })
}

/// `text` with every `from` (ASCII case ignored, as Windows paths are) made `to`.
fn replace_ignoring_case(text: &str, from: &str, to: &str) -> String {
    if from.is_empty() {
        return text.to_owned();
    }
    // ⚠ ASCII lowering keeps every byte where it was, so an index into one is
    // an index into the other, on the same character boundary
    let (lower, from) = (text.to_ascii_lowercase(), from.to_ascii_lowercase());
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(found) = lower[at..].find(&from) {
        out.push_str(&text[at..at + found]);
        out.push_str(to);
        at += found + from.len();
    }
    out.push_str(&text[at..]);
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use std::path::Path;

    use super::*;

    /// A key for tests (never a product's).
    pub(crate) fn key() -> Key {
        Key::from_hex("k1", &"11".repeat(32)).unwrap()
    }

    /// Every report page asked for, in order.
    pub(crate) type Opened = Arc<Mutex<Vec<String>>>;

    /// Reports with a key, keeping crashes in `dir`, opening into a list.
    pub(crate) fn recording(dir: Option<&Path>) -> (Reports, Opened) {
        let opened = Opened::default();
        let into = opened.clone();
        let reports = Reports::opening_with(
            Some(key()),
            dir.map(Path::to_path_buf),
            Arc::new(move |url: &str| {
                into.lock().unwrap().push(url.to_owned());
                Ok(())
            }),
        );
        (reports, opened)
    }

    /// ⚠ **The panic hook is the process's.** Every test in this binary that
    /// panics on purpose holds this lock — Flipcopy's rule — so a panic in one
    /// cannot overwrite the crash another is reading back. They share the one
    /// folder the hook keeps crashes in.
    pub(crate) fn hooked() -> (MutexGuard<'static, ()>, PathBuf) {
        let held = panicking();
        let dir = std::env::temp_dir().join(format!("wavelyne-report-{}", std::process::id()));
        crash::install(&dir, facts());
        crash::clear(&dir);
        (held, dir)
    }

    /// The lock every test that panics on purpose holds. See [`hooked`].
    pub(crate) fn panicking() -> MutexGuard<'static, ()> {
        static LOCK: Mutex<()> = Mutex::new(());
        LOCK.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A folder of a test's own.
    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "wavelyne-report-{name}-{}",
            freally_report::crash_id()
        ));
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    /// The facts a report page was opened with: its `p`, decoded.
    pub(crate) fn facts_in(url: &str) -> serde_json::Value {
        const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let p = url
            .split_once("#p=")
            .and_then(|(_, rest)| rest.split_once("&s="))
            .map(|(p, _)| p)
            .unwrap_or_else(|| panic!("no payload in {url}"));
        let (mut bits, mut count, mut bytes) = (0u32, 0, Vec::new());
        for c in p.bytes() {
            bits = (bits << 6) | ALPHABET.iter().position(|&a| a == c).unwrap() as u32;
            count += 6;
            if count >= 8 {
                count -= 8;
                bytes.push(((bits >> count) & 0xff) as u8);
            }
        }
        serde_json::from_slice(&bytes).unwrap()
    }

    /// The fault [`global`] holds for exactly `shown`, made by a real call site.
    pub(crate) fn made(shown: &str) -> Fault {
        let id = global()
            .find(shown)
            .unwrap_or_else(|| panic!("no fault was made for {shown:?}"));
        global().fault(id).unwrap()
    }

    #[track_caller]
    fn record(reports: &Reports, error_type: &str, shown: &str) -> Option<u32> {
        reports.record(Kind::Error, error_type, shown, Location::caller())
    }

    /// ⛔ Owner, 2026-10-01: a report is offered for the app's own failures,
    /// never for a refusal of the producer's input — pinned by name, so a type
    /// cannot join (or leave) the list without this test changing with it.
    #[test]
    fn the_reportable_faults_are_the_apps_failures() {
        assert_eq!(
            REPORTABLE,
            [
                "files.notSaved",
                "files.unreadable",
                "export.writeFailed",
                "export.renderFailed",
                "state.wedged",
                "room.sidecarFailed",
                "page.crashed",
            ]
        );
        assert!(!reportable("refusal"));
        assert!(!reportable(""));
        assert!(!reportable("panic in thread 'main'"));
    }

    /// ⛔ **No dead entries.** Each type in [`REPORTABLE`] is made by at least
    /// one real call site outside this file, so the list says what Wavelyne
    /// actually reports, and a type whose last call site was deleted cannot
    /// linger in it.
    #[test]
    fn every_reportable_fault_is_made_somewhere() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut source = String::new();
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "rs")
                && path.file_name().is_some_and(|name| name != "report.rs")
            {
                source.push_str(&std::fs::read_to_string(&path).unwrap());
            }
        }
        // what a call site that makes each type looks like — any one will do
        let made_by: [(&str, &[&str]); 7] = [
            (
                faults::NOT_SAVED,
                &["faults::NOT_SAVED", "report::not_saved("],
            ),
            (faults::UNREADABLE, &["report::opened("]),
            (
                faults::EXPORT_FAILED,
                &["faults::EXPORT_FAILED", "report::companion(", "report::timelapse("],
            ),
            (
                faults::RENDER_FAILED,
                &["report::companion(", "report::timelapse("],
            ),
            (faults::WEDGED, &["faults::WEDGED"]),
            (faults::SIDECAR_FAILED, &["faults::SIDECAR_FAILED"]),
            (faults::PAGE_CRASH, &["report::page_crash("]),
        ];
        assert_eq!(
            made_by.map(|(error_type, _)| error_type),
            REPORTABLE,
            "every reportable type, in order"
        );
        for (error_type, calls) in made_by {
            assert!(
                calls.iter().any(|call| source.contains(call)),
                "nothing makes a {error_type} fault"
            );
        }
        // ⛔ and the door a caught panic comes through is used
        assert!(
            source.contains("report::catching("),
            "nothing catches a panic"
        );
    }

    #[test]
    fn a_fault_gets_an_id_only_where_a_key_exists() {
        let (keyed, _) = recording(None);
        let id = record(&keyed, faults::NOT_SAVED, "could not write x").expect("an id");
        let fault = keyed.fault(id).unwrap();
        assert_eq!(fault.facts.kind, Kind::Error);
        assert_eq!(fault.facts.error_type, "files.notSaved");
        assert_eq!(fault.facts.product, "wavelyne");
        assert_eq!(fault.facts.host, "standalone");
        assert_eq!(fault.facts.version, env!("CARGO_PKG_VERSION"));
        assert!(
            fault.facts.location.starts_with("src-tauri/src/report.rs:"),
            "where it was made: {}",
            fault.facts.location
        );
        assert_eq!(keyed.find("could not write x"), Some(id));
        assert_eq!(keyed.find("a refusal nobody recorded"), None);
        assert_eq!(keyed.find(""), None);

        let off = Reports::off();
        assert_eq!(record(&off, faults::NOT_SAVED, "could not write x"), None);
        assert_eq!(
            off.find("could not write x"),
            None,
            "a build without a key offers nothing"
        );
    }

    #[test]
    fn the_newest_fault_with_the_words_is_the_one_found() {
        let (reports, _) = recording(None);
        let first = record(&reports, faults::NOT_SAVED, "same words").unwrap();
        let second = record(&reports, faults::EXPORT_FAILED, "same words").unwrap();
        assert_ne!(first, second);
        assert_eq!(reports.find("same words"), Some(second));
    }

    /// ⚠ A command the page re-reads, failing the same way against a wedged
    /// lock, is one fault — not sixty that push every other one out.
    #[test]
    fn a_repeat_of_the_newest_fault_is_that_fault() {
        let (reports, _) = recording(None);
        let other = record(&reports, faults::NOT_SAVED, "a real failure").unwrap();
        let ids: Vec<u32> = (0..60)
            .map(|_| record(&reports, faults::WEDGED, "polled and wedged").unwrap())
            .collect();
        assert!(ids.iter().all(|id| *id == ids[0]), "{ids:?}");
        assert_eq!(reports.faults().len(), 2);
        assert!(reports.fault(other).is_some(), "the real failure was pushed out");
        // ⚠ the same words from another place are another fault
        let elsewhere = record(&reports, faults::WEDGED, "polled and wedged").unwrap();
        assert_ne!(elsewhere, ids[0]);
    }

    #[test]
    fn the_ledger_keeps_the_newest_sixteen() {
        let (reports, _) = recording(None);
        let ids: Vec<u32> = (0..MAX_FAULTS + 4)
            .map(|n| record(&reports, faults::NOT_SAVED, &format!("fault {n}")).unwrap())
            .collect();
        assert_eq!(reports.faults().len(), MAX_FAULTS);
        assert!(ids[..4].iter().all(|id| reports.fault(*id).is_none()));
        assert!(ids[4..].iter().all(|id| reports.fault(*id).is_some()));
        assert_eq!(reports.find("fault 0"), None, "dropped with its fault");
    }

    /// The report says what the error said, with no home folder in it — while
    /// the page goes on matching the words it was actually shown.
    #[test]
    fn a_fault_carries_its_words_with_no_home_folder() {
        let home = std::env::var("USERPROFILE")
            .or_else(|_| std::env::var("HOME"))
            .unwrap();
        let shown = format!(
            "could not write {}{}Music{}take.wav: denied",
            home.to_uppercase(),
            std::path::MAIN_SEPARATOR,
            std::path::MAIN_SEPARATOR
        );
        let (reports, _) = recording(None);
        let id = record(&reports, faults::EXPORT_FAILED, &shown).unwrap();
        let fault = reports.fault(id).unwrap();
        assert_eq!(fault.shown, shown);
        assert_eq!(
            fault.facts.message.to_lowercase(),
            format!(
                "could not write ~{0}music{0}take.wav: denied",
                std::path::MAIN_SEPARATOR
            )
        );
        assert_eq!(replace_ignoring_case("aXbxc", "x", "~"), "a~b~c");
        assert_eq!(replace_ignoring_case("é/X/é", "x", "~"), "é/~/é");
    }

    /// ⛔ Wavelyne's own rule (§ F-28), past the siblings': a path that is not
    /// under the home folder — another drive, a share — and an address never
    /// reach a report either. The page still finds the fault by its words.
    #[test]
    fn a_fault_carries_no_other_path_and_no_address() {
        let shown = r"could not write D:\Ægir Þórsson\my track (final).wavelyne";
        let (reports, _) = recording(None);
        let id = record(&reports, faults::NOT_SAVED, shown).unwrap();
        let message = reports.fault(id).unwrap().facts.message;
        assert_eq!(message, "could not write <path>");
        assert_eq!(reports.find(shown), Some(id));
        assert_eq!(
            scrub("peer 192.168.1.44:8080 went away"),
            "peer <address> went away"
        );
    }

    #[test]
    fn a_fault_opens_signed_in_the_producers_language() {
        let (reports, opened) = recording(None);
        let id = record(&reports, faults::SIDECAR_FAILED, "the room sidecar did not start")
            .unwrap();
        reports.open(id, "pt-BR").unwrap();
        let url = opened.lock().unwrap().pop().unwrap();
        assert!(url.starts_with("https://freallyproducts.com/freally-wavelyne/report/#p="));
        assert!(url.ends_with("&l=pt-BR"), "{url}");
        let facts = facts_in(&url);
        assert_eq!(
            (facts["type"].as_str(), facts["kid"].as_str()),
            (Some("room.sidecarFailed"), Some("k1"))
        );
        assert_eq!(facts["message"], "the room sidecar did not start");

        assert_eq!(reports.open(999, "en"), Err(unavailable()), "no such fault");
        assert_eq!(Reports::off().open(id, "en"), Err(unavailable()), "no key");
        let refusing = Reports::opening_with(
            Some(key()),
            None,
            Arc::new(|_: &str| Err(io::Error::other("no browser"))),
        );
        let id = record(&refusing, faults::SIDECAR_FAILED, "x").unwrap();
        assert_eq!(
            refusing.open(id, "en"),
            Err(unavailable()),
            "the OS would not open it"
        );
    }

    /// ⛔ The dialog's fault names where Rust heard of it, never a place the
    /// page claims — carries only the page's first line — and is found by
    /// everything the page sent.
    #[test]
    fn a_page_crash_is_a_fault_at_rusts_own_line() {
        let sent = "TypeError: the mixer fell over\n    at Strip (Strip.tsx:12:3)";
        let line = line!() + 1;
        let id = page_crash(sent).expect("a keyed test build records it");
        let fault = global().fault(id).unwrap();
        assert_eq!(fault.facts.kind, Kind::Crash);
        assert_eq!(fault.facts.error_type, faults::PAGE_CRASH);
        assert_eq!(fault.facts.message, "TypeError: the mixer fell over");
        assert!(
            fault
                .facts
                .location
                .starts_with(&format!("src-tauri/src/report.rs:{line}:")),
            "{}",
            fault.facts.location
        );
        assert_eq!(global().find(sent), Some(id));

        let long = "x".repeat(MAX_PAGE_MESSAGE * 2);
        let id = page_crash(&long).unwrap();
        assert_eq!(
            global().fault(id).unwrap().facts.message.len(),
            MAX_PAGE_MESSAGE
        );
        assert_eq!(Reports::off().page_crash_at(sent, Location::caller()), None);
    }

    /// The crash kept from an earlier run: offered, then reported or dismissed
    /// — and forgotten either way; in a build without a key, never offered.
    #[test]
    fn a_kept_crash_is_offered_then_reported_or_dismissed() {
        let dir = test_dir("kept");
        let kept = facts().failure(
            Kind::Panic,
            "panic in thread 'main'",
            "the len is 3 but the index is 7",
            "crates/wavelyne-audio/src/mixer.rs:212:17",
        );
        let (reports, opened) = recording(Some(&dir));
        assert_eq!(reports.pending(), None, "nothing kept");
        assert_eq!(reports.kept_crash(true, "en"), Err(unavailable()));

        crash::write(&dir, &kept).unwrap();
        let off = Reports::new(None, Some(dir.clone()));
        assert_eq!(off.pending(), None, "a build without a key offers nothing");
        assert_eq!(
            reports.pending(),
            Some(PendingCrash {
                message: kept.message.clone(),
                location: kept.location.clone(),
                time: kept.time,
            })
        );
        reports.kept_crash(false, "en").unwrap();
        assert_eq!(reports.pending(), None, "dismissed");
        assert!(opened.lock().unwrap().is_empty(), "and not opened");

        crash::write(&dir, &kept).unwrap();
        reports.kept_crash(true, "de").unwrap();
        let url = opened.lock().unwrap().pop().unwrap();
        let facts = facts_in(&url);
        assert_eq!(
            facts["crash_id"],
            kept.crash_id.as_str(),
            "the crash as it was kept"
        );
        assert_eq!(facts["kind"], "panic");
        assert_eq!(facts["product"], "wavelyne");
        assert!(url.ends_with("&l=de"));
        assert_eq!(reports.pending(), None, "reported, then forgotten");

        // a report the OS would not open is kept, to try again
        crash::write(&dir, &kept).unwrap();
        let refusing = Reports::opening_with(
            Some(key()),
            Some(dir.clone()),
            Arc::new(|_: &str| Err(io::Error::other("no browser"))),
        );
        assert_eq!(refusing.kept_crash(true, "en"), Err(unavailable()));
        assert!(refusing.pending().is_some(), "still kept");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ⛔ A panic caught where the app goes on is a fault at the panic's own
    /// place — and no crash is left for the next launch, while one kept from
    /// before it is put back.
    #[test]
    fn a_caught_panic_is_a_fault_and_leaves_the_kept_crash_as_it_was() {
        let (_hook, dir) = hooked();
        let (reports, _) = recording(Some(&dir));
        let line = line!() + 1;
        let caught = reports.catching(|| -> Result<(), String> { panic!("index 7 of 3") });
        let words = caught.unwrap_err();
        assert_eq!(words, caught_words("index 7 of 3"));
        let fault = reports.fault(reports.find(&words).expect("a fault")).unwrap();
        assert_eq!(fault.facts.kind, Kind::Panic);
        assert!(
            fault.facts.error_type.starts_with("panic in thread '"),
            "{}",
            fault.facts.error_type
        );
        assert_eq!(fault.facts.message, "index 7 of 3");
        assert!(
            fault
                .facts
                .location
                .starts_with(&format!("src-tauri/src/report.rs:{line}:")),
            "{}",
            fault.facts.location
        );
        assert!(crash::pending(&dir).is_none(), "the app did not stop");

        let earlier = facts().failure(Kind::Panic, "t", "earlier", "a.rs:1:1");
        crash::write(&dir, &earlier).unwrap();
        let again = reports.catching(|| -> Result<(), String> { panic!("again") });
        assert!(again.is_err());
        assert_eq!(
            crash::pending(&dir),
            Some(earlier),
            "the earlier crash is kept"
        );
        crash::clear(&dir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What `work` answers comes back as it was: a value, a refusal (no fault),
    /// or a fault it made itself.
    #[test]
    fn catching_leaves_an_answer_as_it_was() {
        let (reports, _) = recording(None);
        assert_eq!(reports.catching(|| Ok::<_, String>(7)), Ok(7));
        assert_eq!(
            reports.catching(|| Err::<(), _>("a refusal".to_owned())),
            Err("a refusal".to_owned())
        );
        assert_eq!(reports.find("a refusal"), None, "a refusal stays one");
    }

    /// ⛔ In a build that cannot report, a caught panic still answers with
    /// words — and nothing is recorded.
    #[test]
    fn a_caught_panic_in_a_build_without_a_key_is_only_words() {
        let _held = panicking();
        let off = Reports::off();
        let caught = off.catching(|| -> Result<(), String> { panic!("{}", "formatted") });
        let words = caught.unwrap_err();
        assert_eq!(words, caught_words("formatted"));
        assert_eq!(off.find(&words), None);
    }

    /// ⛔ A project the disk would not give up is a fault; one this build cannot
    /// open is the file — and the words are the error's own either way.
    #[test]
    fn opening_splits_the_disk_from_the_file() {
        use wavelyne_project::file::FileError;
        use wavelyne_project::io::IoError;

        let disk = IoError::Disk {
            path: PathBuf::from("song.wavelyne"),
            source: io::Error::other("the device is not ready"),
        };
        let words = opened(&disk);
        assert_eq!(words, disk.to_string());
        assert_eq!(made(&words).facts.error_type, faults::UNREADABLE);

        let format = IoError::Format(FileError::ManifestUnreachable);
        let words = opened(&format);
        assert_eq!(words, format.to_string());
        assert_eq!(global().find(&words), None, "a refusal: {words}");

        // ⚠ a save Wavelyne could not make is always its own failure
        let line = line!() + 1;
        let words = not_saved(&format);
        let fault = made(&words);
        assert_eq!(fault.facts.error_type, faults::NOT_SAVED);
        assert!(
            fault
                .facts
                .location
                .starts_with(&format!("src-tauri/src/report.rs:{line}:")),
            "the caller's line: {}",
            fault.facts.location
        );
    }

    /// ⛔ The companion export's split, variant for variant: a folder that would
    /// not be written and a render that would not run are Wavelyne's; an empty
    /// arrangement, a song past the limit and a machine without the memory are
    /// refusals said up front.
    #[test]
    fn the_companion_split_is_the_apps_failures_only() {
        use wavelyne_app::bounce::BounceError;
        use wavelyne_app::companion::CompanionError;
        use wavelyne_audio::freeze::FreezeError;

        for (error, expected) in [
            (
                CompanionError::Io(io::Error::other("disk full one")),
                Some(faults::EXPORT_FAILED),
            ),
            (
                CompanionError::Bounce(BounceError::Graph("no graph one".to_owned())),
                Some(faults::RENDER_FAILED),
            ),
            (
                CompanionError::Bounce(BounceError::Render(FreezeError::NoOutput)),
                Some(faults::RENDER_FAILED),
            ),
            (CompanionError::Bounce(BounceError::Empty), None),
            (
                CompanionError::Bounce(BounceError::TooLong {
                    minutes: 11,
                    seconds: 2,
                    limit: 10,
                }),
                None,
            ),
            (
                CompanionError::Bounce(BounceError::NoMemory {
                    minutes: 3,
                    seconds: 4,
                    khz: 96.0,
                    megabytes: 9000,
                }),
                None,
            ),
        ] {
            let words = companion(&error);
            assert_eq!(words, error.to_string());
            assert_eq!(
                global()
                    .find(&words)
                    .and_then(|id| global().fault(id))
                    .map(|fault| fault.facts.error_type),
                expected.map(str::to_owned),
                "{words}"
            );
        }
    }

    #[test]
    fn the_timelapse_split_is_the_apps_failures_only() {
        use wavelyne_app::timelapse::TimelapseError;

        let write = TimelapseError::Write(io::Error::other("the timelapse disk is full"));
        let words = timelapse(&write);
        assert_eq!(made(&words).facts.error_type, faults::EXPORT_FAILED);

        let short = TimelapseError::TooShort;
        let words = timelapse(&short);
        assert_eq!(words, short.to_string());
        assert_eq!(global().find(&words), None, "a refusal: {words}");
    }

    /// ⛔ Nothing before the agreement: only a whole acceptance record counts —
    /// the same fields `readEula` in `src/state/preferences.ts` demands.
    #[test]
    fn only_an_accepted_agreement_opens_the_door() {
        let accepted = r#"{"eula":{"versionHash":"0f1e2d3c","acceptedAt":1.5,"appVersion":"1.0"}}"#;
        assert!(agreed_in(Some(accepted)));
        for refused in [
            None,
            Some(""),
            Some("not json"),
            Some(r#"{"theme":"dark"}"#),
            Some(r#"{"eula":null}"#),
            Some(r#"{"eula":{"versionHash":"","acceptedAt":1,"appVersion":"x"}}"#),
            Some(r#"{"eula":{"versionHash":"abc","appVersion":"x"}}"#),
            Some(r#"{"eula":{"versionHash":"abc","acceptedAt":"yesterday","appVersion":"x"}}"#),
            Some(r#"{"eula":{"versionHash":"abc","acceptedAt":1}}"#),
        ] {
            assert!(!agreed_in(refused), "{refused:?}");
        }
    }

    /// ⛔ The pending report and § F-28's crash reports share one folder, and
    /// neither half mistakes the other's file for its own.
    #[test]
    fn the_pending_report_is_invisible_to_the_crash_notice() {
        let dir = test_dir("shared-folder");
        crash::write(&dir, &facts()).unwrap();
        assert!(dir.join("crash-pending.json").is_file());
        assert!(wavelyne_app::crash::list_in(&dir).is_empty());
        wavelyne_app::crash::prune_in(&dir, 0);
        assert!(
            dir.join("crash-pending.json").is_file(),
            "the prune took the pending report"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ⛔ **Never the key**, however the ledger is printed.
    #[test]
    fn a_debug_print_never_shows_the_key() {
        let (reports, _) = recording(None);
        let printed = format!("{reports:?}");
        assert!(!printed.contains(&"11".repeat(32)), "{printed}");
        assert!(printed.contains("offered: true"), "{printed}");
    }
}
