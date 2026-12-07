//! ⛔⛔ **THE LEARNER'S STORES: PROGRESS AND THE PORTFOLIO, IN WAVELYNE'S DATA
//! FOLDER** — TASK-407 (Freally Handscore's `plugin/src/json_file.rs`,
//! `lessons.rs`' store and `portfolio.rs`).
//!
//! - **`lessons.json`** — the progress: each course's passed Days, its reviews,
//!   the tempo ladder's rungs, the clocks, the place to continue from, the
//!   making steps made and their targets marked intended; Read Aloud; the
//!   course open last (`wavelyne_score::lessons::progress::Progress`).
//! - **`portfolio.json`** — the learner's own work: the working song (a
//!   `SongDoc`, with its title, words and named versions) and the notebook
//!   pages.
//!
//! ⛔ **One learner per computer user, never in a project**: both live in
//! `<Wavelyne's data folder>/lessons/`, Handscore's own formats, so the stores
//! Handscore kept come over by copying ([`super::migrate`]).
//!
//! ⛔ **Bounded and untrusted.** A file is read only when it is at most its
//! bound and parses; one past the bound, or one that does not read, **is an
//! empty store** — and before the first change is written it is **set aside**
//! as `<name>.unreadable`, never written over (Wavelyne's rule for a file
//! whose loss matters, `store::read_document_whole`). Written aside and moved
//! over (`wavelyne_project::io::write_atomic`), so a crash mid-write never
//! leaves half a file. Read again whenever the file has changed (another
//! window may have written since).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use wavelyne_score::lessons::progress::{Progress, VERSION as PROGRESS_VERSION};
use wavelyne_score::song::SongDoc;

/// The progress's file.
pub const LESSONS_FILE: &str = "lessons.json";
/// The portfolio's file.
pub const PORTFOLIO_FILE: &str = "portfolio.json";
/// The folder both live in, inside Wavelyne's data folder.
pub const FOLDER: &str = "lessons";

/// `path`'s value; `None` with no file, one bigger than `max` bytes, or one
/// that does not read — see [`read_text`].
pub(super) fn read<T: DeserializeOwned>(path: &Path, max: u64) -> Option<T> {
    serde_json::from_str(&read_text(path, max)?).ok()
}

/// ⛔⛔ **A STORE'S FILE AS TEXT, READ ONCE AND BOUNDED** — 425.2's
/// `/security-review` (AR13). `None` with no file, one bigger than `max`
/// bytes, one that is not text — ⛔ **or one that is not a regular file**: a
/// FIFO is opened only when a writer comes, which may be never, and a link to
/// `/dev/zero` is a file that never ends; both were read whole, under the
/// session's lock. ⚠ All of it `store::read_document_whole_in`'s own (425.2's
/// last batch, AR13''): the file asked what it is once it is open, never by
/// its name first, and the read stops one byte past `max` — a file that grows
/// while it is read is refused, never read to its end.
pub(super) fn read_text(path: &Path, max: u64) -> Option<String> {
    let (dir, name) = (path.parent()?, path.file_name()?.to_str()?);
    let most = usize::try_from(max).unwrap_or(usize::MAX);
    crate::store::read_document_whole_in(dir, name, most)
        .ok()
        .flatten()
}

/// Keeps `value` at `path`, written aside and moved over. The file's stamp as
/// written, `None` if it could not be.
fn write<T: Serialize>(path: &Path, value: &T) -> Option<(SystemTime, u64)> {
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let text = serde_json::to_string(value).ok()?;
    wavelyne_project::io::write_atomic(text.as_bytes(), path).ok()?;
    stamp_of(path)
}

/// A file's stamp: when it was modified, and its length.
fn stamp_of(path: &Path) -> Option<(SystemTime, u64)> {
    let meta = fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// What a [`Store`] keeps.
pub(super) trait Kept: Clone + Serialize + DeserializeOwned {
    /// Its file's name.
    const FILE: &'static str;
    /// A file bigger than this is not read.
    const MAX_FILE: u64;
    /// What a machine with none starts with.
    fn fresh() -> Self;
    /// Whether this build may write it back: never over a newer build's.
    fn writable(&self) -> bool;
    /// Before it is written: brought to this build's version and its bounds.
    fn before_write(&mut self);
    /// As it is read: what this build would not have written let go.
    fn read_back(self) -> Self {
        self
    }
}

/// ⛔ **A value kept in its JSON file, or in memory** (no data folder).
pub(super) struct Store<T> {
    path: Option<PathBuf>,
    held: Mutex<Held<T>>,
}

/// What this instance holds, and the file's stamp when it was last read or
/// written.
struct Held<T> {
    value: Option<T>,
    stamp: Option<(SystemTime, u64)>,
    /// ⛔ The file is there and could not be read: set aside before the next
    /// write.
    unreadable: bool,
}

impl<T: Kept> Store<T> {
    /// The store in `dir` (its file named [`Kept::FILE`]), or in memory.
    pub(super) fn in_dir(dir: Option<&Path>) -> Self {
        Self {
            path: dir.map(|dir| dir.join(T::FILE)),
            held: Mutex::new(Held {
                value: None,
                stamp: None,
                unreadable: false,
            }),
        }
    }

    /// The value as it is now: the file's, read again only when it has changed.
    fn now<'a>(&self, held: &'a mut Held<T>) -> &'a mut T {
        let stamp = self.path.as_deref().and_then(stamp_of);
        if stamp.is_some() && stamp != held.stamp {
            match self.path.as_deref().and_then(|p| read::<T>(p, T::MAX_FILE)) {
                Some(read) => {
                    held.value = Some(read.read_back());
                    held.stamp = stamp;
                    held.unreadable = false;
                }
                None => {
                    // ⛔ An empty store, and the file kept for the next write
                    // to set aside.
                    held.value = None;
                    held.stamp = stamp;
                    held.unreadable = true;
                }
            }
        }
        held.value.get_or_insert_with(T::fresh)
    }

    /// Looks at the value as it is now.
    pub(super) fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        f(self.now(&mut held))
    }

    /// The value as it is now.
    pub(super) fn read(&self) -> T {
        self.with(T::clone)
    }

    /// Changes the value and keeps it, built on the file as it is now.
    pub(super) fn update<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let unreadable = {
            self.now(&mut held);
            held.unreadable
        };
        let value = held.value.get_or_insert_with(T::fresh);
        let out = f(value);
        if value.writable() {
            value.before_write();
            if let Some(path) = self.path.as_deref() {
                if unreadable {
                    // ⛔ Never written over: kept beside, as it was.
                    let _ = fs::rename(path, path.with_extension("unreadable"));
                }
                if let Some(stamp) = write(path, value) {
                    held.stamp = Some(stamp);
                    held.unreadable = false;
                }
            }
        }
        out
    }
}

impl Kept for Progress {
    const FILE: &'static str = LESSONS_FILE;
    /// A file bigger than this is not one Handscore or Wavelyne wrote.
    const MAX_FILE: u64 = 4 * 1024 * 1024;

    fn fresh() -> Self {
        Self {
            version: PROGRESS_VERSION,
            ..Self::default()
        }
    }

    fn writable(&self) -> bool {
        Self::writable(self)
    }

    fn before_write(&mut self) {
        self.version = self.version.max(PROGRESS_VERSION);
    }
}

/// The longest notebook page, and the most pages kept (the oldest let go).
pub const MAX_PAGE: usize = 20 * 1024;
/// The most notebook pages kept.
pub const MAX_PAGES: usize = 400;

/// ⛔ **The learner's own work** — Handscore's `portfolio.json`, field for
/// field.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Portfolio {
    pub(super) version: u32,
    /// The song the creative lessons work on — with its title, words and named
    /// versions.
    pub(super) working: Option<SongDoc>,
    /// Notebook pages by making step (`<course>/day-NNN/<step id>`).
    pub(super) notebook: BTreeMap<String, String>,
    /// The pages' keys, least recently written first.
    pub(super) written: Vec<String>,
}

/// The portfolio's format.
const PORTFOLIO_VERSION: u32 = 1;

impl Portfolio {
    /// A notebook page's text — `""` for a page never written.
    pub(super) fn page(&self, key: &str) -> String {
        self.notebook.get(key).cloned().unwrap_or_default()
    }

    /// A notebook page written (`""` lets it go).
    pub(super) fn write_page(&mut self, key: String, text: String) {
        self.written.retain(|k| *k != key);
        if text.is_empty() {
            self.notebook.remove(&key);
        } else {
            self.notebook.insert(key.clone(), text);
            self.written.push(key);
        }
    }
}

impl Kept for Portfolio {
    const FILE: &'static str = PORTFOLIO_FILE;
    const MAX_FILE: u64 = 16 * 1024 * 1024;

    fn fresh() -> Self {
        Self::default()
    }

    fn writable(&self) -> bool {
        self.version <= PORTFOLIO_VERSION
    }

    fn before_write(&mut self) {
        self.version = PORTFOLIO_VERSION;
        while self.notebook.len() > MAX_PAGES {
            let oldest = self
                .notebook
                .keys()
                .find(|k| !self.written.contains(k))
                .or_else(|| self.written.first())
                .cloned();
            let Some(key) = oldest else { break };
            self.notebook.remove(&key);
            self.written.retain(|k| *k != key);
        }
    }

    /// A working song past the stage's bounds is not one this build wrote.
    fn read_back(self) -> Self {
        Self {
            working: self.working.filter(|d| d.check().is_ok()),
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_score::lessons::progress::Place;

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("wavelyne-lessons-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_place_survives_a_restart() {
        let dir = temp("place");
        Store::<Progress>::in_dir(Some(&dir)).update(|p| {
            p.course("piano").place = Some(Place {
                day: 12,
                step: 3,
                word: 41,
                bars: None,
                tempo: Some(60),
                hand: None,
                view: None,
            });
        });
        let again = Store::<Progress>::in_dir(Some(&dir)).read();
        let place = again.courses["piano"]
            .place
            .as_ref()
            .map(|p| (p.day, p.step, p.word));
        assert_eq!(place, Some((12, 3, 41)));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_newer_builds_file_is_never_written_over() {
        let dir = temp("newer");
        let path = dir.join(LESSONS_FILE);
        fs::write(&path, r#"{"version": 99, "courses": {}}"#).unwrap();
        Store::<Progress>::in_dir(Some(&dir)).update(|p| {
            p.course("piano").passed.insert(1, 1);
        });
        assert!(fs::read_to_string(&path).unwrap().contains("99"));
        let _ = fs::remove_dir_all(dir);
    }

    /// ⛔ TASK-407: a file past its bound is an empty store — read as nothing,
    /// and set aside, never written over.
    #[test]
    fn a_file_over_its_bound_is_an_empty_store_and_kept_aside() {
        let dir = temp("bound");
        let path = dir.join(LESSONS_FILE);
        let huge = format!(
            r#"{{"version":1,"courses":{{}},"pad":"{}"}}"#,
            "x".repeat(usize::try_from(Progress::MAX_FILE).unwrap())
        );
        fs::write(&path, &huge).unwrap();
        let store = Store::<Progress>::in_dir(Some(&dir));
        assert!(store.read().courses.is_empty(), "an empty store");
        store.update(|p| {
            p.last = Some("bass".to_owned());
        });
        assert_eq!(
            fs::read_to_string(path.with_extension("unreadable")).unwrap(),
            huge,
            "the file it could not read is kept beside, as it was"
        );
        assert_eq!(store.read().last.as_deref(), Some("bass"));
        let _ = fs::remove_dir_all(dir);
    }

    /// ⛔⛔ 425.2 (AR13): the learner's store a FIFO — opening one for reading
    /// waits for a writer that never comes, and every lesson command would
    /// wait with it, under the session's lock. Never opened: an empty store.
    #[cfg(unix)]
    #[test]
    fn a_fifo_is_an_empty_store_never_opened() {
        let dir = temp("fifo");
        let made = std::process::Command::new("mkfifo")
            .arg(dir.join(LESSONS_FILE))
            .status()
            .unwrap();
        assert!(made.success(), "a FIFO");
        let (told, courses) = std::sync::mpsc::channel();
        let held = dir.clone();
        std::thread::spawn(move || {
            let _ = told.send(Store::<Progress>::in_dir(Some(&held)).read().courses.len());
        });
        assert_eq!(
            courses
                .recv_timeout(std::time::Duration::from_secs(10))
                .ok(),
            Some(0),
            "⛔ a FIFO held the store's read open"
        );
        let _ = fs::remove_dir_all(dir);
    }

    /// ⛔ TASK-407: a file that is not a store is an empty store.
    #[test]
    fn a_bad_file_is_an_empty_store() {
        let dir = temp("bad");
        fs::write(dir.join(PORTFOLIO_FILE), "{ not json").unwrap();
        fs::write(dir.join(LESSONS_FILE), r#"{"courses": 7}"#).unwrap();
        assert_eq!(
            Store::<Portfolio>::in_dir(Some(&dir)).read(),
            Portfolio::default()
        );
        assert!(Store::<Progress>::in_dir(Some(&dir))
            .read()
            .courses
            .is_empty());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn the_notebook_survives_a_restart() {
        let dir = temp("notebook");
        Store::<Portfolio>::in_dir(Some(&dir)).update(|p| {
            p.write_page("songwriting/day-001/titles".into(), "Golden Hour".into());
        });
        let again = Store::<Portfolio>::in_dir(Some(&dir)).read();
        assert_eq!(
            again
                .notebook
                .get("songwriting/day-001/titles")
                .map(String::as_str),
            Some("Golden Hour")
        );
        assert!(again.working.is_none());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn past_the_most_pages_the_least_recently_written_goes() {
        let mut p = Portfolio::default();
        p.write_page("z/first".into(), "one".into());
        for n in 0..MAX_PAGES {
            p.write_page(format!("a/{n:03}"), "two".into());
        }
        p.write_page("z/first".into(), "three".into());
        p.before_write();
        assert_eq!(p.notebook.len(), MAX_PAGES);
        assert!(!p.notebook.contains_key("a/000"));
        assert_eq!(p.notebook.get("z/first").map(String::as_str), Some("three"));
        p.write_page("z/first".into(), String::new());
        assert!(!p.written.contains(&"z/first".to_string()));
    }
}
