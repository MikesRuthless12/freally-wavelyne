//! ⛔⛔ **HANDSCORE'S STORES, BROUGHT OVER ON FIRST RUN** — TASK-407 (owner,
//! 2026-10-28; PRD § 12).
//!
//! A learner who used Freally Handscore keeps what they learnt: its stores are
//! **found in Handscore's data folder** (`HANDSCORE_DATA_DIR` when set, else
//! `Freally Handscore` beside Wavelyne's own folder — `dirs::data_dir()`'s,
//! which is the base `store::data_dir` reads) **and copied in**:
//!
//! | Handscore's | Here | How |
//! |---|---|---|
//! | `lessons.json` — progress and clocks | `lessons/lessons.json` | copied when this machine has none yet |
//! | `portfolio.json` — the working song, its versions, the notebook | `lessons/portfolio.json` | copied when this machine has none yet |
//! | `words.json` — the words kept as typed | `words.json` | merged with Wavelyne's own (`words::keep_all_in`) |
//!
//! ⚠ **Not brought**, each for its reason: `history.json` (the generation
//! history — no generator is built into Wavelyne), `eula.json` (Wavelyne's
//! own EULA), `files.json` (Wavelyne's Explorer has its own folders), and
//! `listen.json` (the listening settings — Wavelyne listens through its own
//! recording input, TASK-405).
//!
//! ⛔ **The originals are never changed**: each is only read, bounded, and
//! parsed as its store before anything is written here. ⛔ **A store that is
//! absent or unreadable is skipped and the rest still come.** ⛔ **It runs
//! once**: what came is written to `lessons/brought-over.json`, which is how a
//! later launch knows it ran — and what the first run says it brought.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use wavelyne_score::lessons::progress::Progress;

use super::store::{self, Kept, Portfolio, FOLDER};

/// The record of the one run, in the lessons' folder.
pub const RECORD: &str = "brought-over.json";
/// Handscore's product folder, beside Wavelyne's.
const HANDSCORE_FOLDER: &str = "Freally Handscore";
/// The most of Handscore's `words.json` read.
const MAX_WORDS_FILE: u64 = 1024 * 1024;

/// ⛔ **What the first run brought**, said once by `lessons_enter`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BroughtOver {
    /// Where it looked.
    pub from: Option<String>,
    /// Each store that came: its file's name.
    pub came: Vec<String>,
    /// Each that did not, and why, in a word: `absent`, `unreadable`,
    /// `already-here`.
    pub skipped: Vec<Skipped>,
}

impl BroughtOver {
    /// `file` left behind, and why in a word.
    fn skip(&mut self, file: &str, why: &str) {
        self.skipped.push(Skipped {
            file: file.to_owned(),
            why: why.to_owned(),
        });
    }
}

/// One store left behind.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Skipped {
    /// Its file's name.
    pub file: String,
    /// `absent`, `unreadable` or `already-here`.
    pub why: String,
}

/// ⛔ **Handscore's data folder on this machine** — its own rule
/// (`HANDSCORE_DATA_DIR`, else the product folder in the data directory),
/// read beside Wavelyne's: `wavelyne` is Wavelyne's own data folder.
#[must_use]
pub fn handscore_dir(wavelyne: &Path) -> Option<PathBuf> {
    match std::env::var_os("HANDSCORE_DATA_DIR").filter(|dir| !dir.is_empty()) {
        Some(dir) => Some(PathBuf::from(dir)),
        None => wavelyne.parent().map(|base| base.join(HANDSCORE_FOLDER)),
    }
}

/// ⛔ **Brings Handscore's stores from `from` into `wavelyne`, once.**
/// `None` when it ran before (the record is there); otherwise what came.
#[must_use]
pub fn bring_over(from: Option<&Path>, wavelyne: &Path) -> Option<BroughtOver> {
    let lessons = wavelyne.join(FOLDER);
    let record = lessons.join(RECORD);
    if record.exists() {
        return None;
    }
    let mut said = BroughtOver {
        from: from.map(|dir| dir.to_string_lossy().into_owned()),
        ..BroughtOver::default()
    };
    match from.filter(|dir| dir.is_dir()) {
        None => {
            for file in [
                store::LESSONS_FILE,
                store::PORTFOLIO_FILE,
                super::WORDS_FILE,
            ] {
                said.skip(file, "absent");
            }
        }
        Some(from) => {
            copy_store::<Progress>(from, &lessons, &mut said);
            copy_store::<Portfolio>(from, &lessons, &mut said);
            merge_words(from, wavelyne, &mut said);
        }
    }
    let _ = fs::create_dir_all(&lessons);
    if let Ok(text) = serde_json::to_string(&said) {
        let _ = wavelyne_project::io::write_atomic(text.as_bytes(), &record);
    }
    Some(said)
}

/// One store copied, when it reads as its store and none is here yet.
///
/// ⛔ 425.2 (AR13): **read once** — bounded, a regular file only
/// (`store::read_text`) — and the very bytes that read as the store are the
/// ones written. It was read twice, the second time unbounded: what was copied
/// was not what had been checked.
fn copy_store<T: Kept>(from: &Path, to: &Path, said: &mut BroughtOver) {
    let source = from.join(T::FILE);
    let target = to.join(T::FILE);
    let text = if !source.is_file() {
        Err("absent")
    } else if target.exists() {
        Err("already-here")
    } else {
        store::read_text(&source, T::MAX_FILE)
            .filter(|text| serde_json::from_str::<T>(text).is_ok())
            .ok_or("unreadable")
    };
    let text = match text {
        Ok(text) => text,
        Err(why) => {
            said.skip(T::FILE, why);
            return;
        }
    };
    // ⚠ The bytes as they are, after they read as the store: Handscore's format
    // is this one, so nothing is lost by re-writing them.
    let _ = fs::create_dir_all(to);
    if wavelyne_project::io::write_atomic(text.as_bytes(), &target).is_ok() {
        said.came.push(T::FILE.to_owned());
    } else {
        said.skip(T::FILE, "unreadable");
    }
}

/// Handscore's kept words, merged with Wavelyne's — ⛔ read as a store is
/// (`store::read_text`, AR13).
fn merge_words(from: &Path, wavelyne: &Path, said: &mut BroughtOver) {
    let source = from.join(super::WORDS_FILE);
    let text = store::read_text(&source, MAX_WORDS_FILE);
    let why = match text {
        None if !source.is_file() => Some("absent"),
        None => Some("unreadable"),
        Some(text) => match super::super::words::keep_all_in(wavelyne, &text) {
            Ok(_) => None,
            Err(_) => Some("unreadable"),
        },
    };
    match why {
        None => said.came.push(super::WORDS_FILE.to_owned()),
        Some(why) => said.skip(super::WORDS_FILE, why),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::hash::{DefaultHasher, Hash, Hasher};

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("wavelyne-migrate-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Every file under `dir` and a hash of its bytes, with its modified time.
    fn fingerprint(dir: &Path) -> BTreeMap<String, (u64, std::time::SystemTime)> {
        fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|entry| {
                let bytes = fs::read(entry.path()).unwrap();
                let mut hasher = DefaultHasher::new();
                bytes.hash(&mut hasher);
                (
                    entry.file_name().to_string_lossy().into_owned(),
                    (
                        hasher.finish(),
                        entry.metadata().unwrap().modified().unwrap(),
                    ),
                )
            })
            .collect()
    }

    /// A Handscore data folder with every store it keeps.
    fn handscore(dir: &Path) {
        fs::write(
            dir.join("lessons.json"),
            r#"{"version":1,"courses":{"piano":{"passed":{"1":20000,"2":20001}}},"last":"piano"}"#,
        )
        .unwrap();
        fs::write(
            dir.join("portfolio.json"),
            r#"{"version":1,"notebook":{"songwriting/day-001/titles":"Golden Hour"},"written":["songwriting/day-001/titles"]}"#,
        )
        .unwrap();
        fs::write(
            dir.join("words.json"),
            r#"{"version":1,"words":["gonna","y'all"]}"#,
        )
        .unwrap();
        fs::write(dir.join("history.json"), r#"{"entries":[]}"#).unwrap();
    }

    /// ⛔ TASK-407: every store comes, the originals unchanged, and it runs once.
    #[test]
    fn the_first_run_copies_every_store_and_changes_none() {
        let root = temp("whole");
        let from = root.join("Freally Handscore");
        let to = root.join("Freally Wavelyne");
        fs::create_dir_all(&from).unwrap();
        fs::create_dir_all(&to).unwrap();
        handscore(&from);
        let before = fingerprint(&from);

        let said = bring_over(Some(&from), &to).expect("the first run brings them");
        assert_eq!(
            said.came,
            vec!["lessons.json", "portfolio.json", "words.json"]
        );
        assert!(said.skipped.is_empty(), "{said:?}");
        assert_eq!(fingerprint(&from), before, "the originals never change");

        let progress = store::Store::<Progress>::in_dir(Some(&to.join(FOLDER))).read();
        assert_eq!(progress.courses["piano"].passed.len(), 2);
        let portfolio = store::Store::<Portfolio>::in_dir(Some(&to.join(FOLDER))).read();
        assert_eq!(
            portfolio.notebook["songwriting/day-001/titles"],
            "Golden Hour"
        );
        assert_eq!(
            super::super::super::words::list_in(&to),
            vec!["gonna".to_owned(), "y'all".to_owned()]
        );
        // ⛔ Once: a second launch brings nothing, even with more to bring.
        fs::write(
            from.join("lessons.json"),
            r#"{"version":1,"courses":{},"last":"bass"}"#,
        )
        .unwrap();
        assert_eq!(bring_over(Some(&from), &to), None);
        let progress = store::Store::<Progress>::in_dir(Some(&to.join(FOLDER))).read();
        assert_eq!(progress.last.as_deref(), Some("piano"));
        let _ = fs::remove_dir_all(root);
    }

    /// ⛔ TASK-407: an absent or unreadable store is skipped, the rest come.
    #[test]
    fn an_unreadable_store_is_skipped_and_the_rest_still_come() {
        let root = temp("partial");
        let from = root.join("hs");
        let to = root.join("osc");
        fs::create_dir_all(&from).unwrap();
        fs::create_dir_all(&to).unwrap();
        fs::write(from.join("lessons.json"), "{ half a file").unwrap();
        fs::write(
            from.join("words.json"),
            r#"{"version":1,"words":["gonna"]}"#,
        )
        .unwrap();
        let before = fingerprint(&from);
        let said = bring_over(Some(&from), &to).unwrap();
        assert_eq!(said.came, vec!["words.json"]);
        assert_eq!(
            said.skipped,
            vec![
                Skipped {
                    file: "lessons.json".into(),
                    why: "unreadable".into()
                },
                Skipped {
                    file: "portfolio.json".into(),
                    why: "absent".into()
                },
            ]
        );
        assert!(!to.join(FOLDER).join("lessons.json").exists());
        assert_eq!(fingerprint(&from), before);
        let _ = fs::remove_dir_all(root);
    }

    /// No Handscore on this machine: nothing comes, said so, and it is not
    /// looked for again.
    #[test]
    fn no_handscore_brings_nothing_once() {
        let root = temp("none");
        let to = root.join("osc");
        fs::create_dir_all(&to).unwrap();
        let said = bring_over(Some(&root.join("nowhere")), &to).unwrap();
        assert!(said.came.is_empty());
        assert_eq!(said.skipped.len(), 3);
        assert_eq!(bring_over(Some(&root.join("nowhere")), &to), None);
        let _ = fs::remove_dir_all(root);
    }

    /// `bring_over`, given ten seconds: `None` if it never came back.
    fn brought_within(from: &Path, to: &Path) -> Option<Option<BroughtOver>> {
        let (from, to) = (from.to_owned(), to.to_owned());
        let (told, brought) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = told.send(bring_over(Some(&from), &to));
        });
        brought
            .recv_timeout(std::time::Duration::from_secs(10))
            .ok()
    }

    /// ⛔⛔ 425.2 (AR13): a store's name that is not a regular file is never
    /// read — here a folder, standing in for what Windows cannot make (a FIFO,
    /// a link to a device; `a_fifo_is_never_read` below) — and the rest is said.
    #[test]
    fn a_store_that_is_not_a_file_is_never_read() {
        let root = temp("not-a-file");
        let from = root.join("hs");
        let to = root.join("osc");
        for file in ["lessons.json", "portfolio.json", "words.json"] {
            fs::create_dir_all(from.join(file)).unwrap();
        }
        fs::create_dir_all(&to).unwrap();
        let said = brought_within(&from, &to)
            .expect("⛔ bringing the stores over never came back")
            .unwrap();
        assert!(said.came.is_empty(), "{said:?}");
        assert_eq!(said.skipped.len(), 3, "{said:?}");
        assert!(!to.join(FOLDER).join("lessons.json").exists());
        let _ = fs::remove_dir_all(root);
    }

    /// ⛔⛔ 425.2 (AR13): a store past its bound is never read, nor copied.
    #[test]
    fn a_store_past_its_bound_is_never_read() {
        let root = temp("oversize");
        let from = root.join("hs");
        let to = root.join("osc");
        fs::create_dir_all(&from).unwrap();
        fs::create_dir_all(&to).unwrap();
        // ⚠ Valid JSON, one byte past each bound: the bound, not the parse, refuses.
        let past = |bound: u64, head: &str| {
            let mut text = String::from(head);
            let pad = usize::try_from(bound).unwrap() + 1 - text.len() - 1;
            text.push_str(&" ".repeat(pad));
            text.push('}');
            text
        };
        fs::write(
            from.join("lessons.json"),
            past(<Progress as Kept>::MAX_FILE, r#"{"version":1,"courses":{}"#),
        )
        .unwrap();
        fs::write(
            from.join("words.json"),
            past(MAX_WORDS_FILE, r#"{"version":1,"words":["gonna"]"#),
        )
        .unwrap();
        let said = brought_within(&from, &to).unwrap().unwrap();
        assert!(said.came.is_empty(), "{said:?}");
        assert!(said
            .skipped
            .iter()
            .any(|s| s.file == "lessons.json" && s.why == "unreadable"));
        assert!(said
            .skipped
            .iter()
            .any(|s| s.file == "words.json" && s.why == "unreadable"));
        assert!(!to.join(FOLDER).join("lessons.json").exists());
        assert!(super::super::super::words::list_in(&to).is_empty());
        let _ = fs::remove_dir_all(root);
    }

    /// ⛔⛔ 425.2 (AR13): Handscore's folder holding a FIFO where a store
    /// should be — reading one waits for a writer that never comes, under the
    /// session's lock. Never opened: said absent, and the rest still come.
    #[cfg(unix)]
    #[test]
    fn a_fifo_is_never_read() {
        let root = temp("fifo");
        let from = root.join("hs");
        let to = root.join("osc");
        fs::create_dir_all(&from).unwrap();
        fs::create_dir_all(&to).unwrap();
        handscore(&from);
        for file in ["lessons.json", "words.json"] {
            fs::remove_file(from.join(file)).unwrap();
            let made = std::process::Command::new("mkfifo")
                .arg(from.join(file))
                .status()
                .unwrap();
            assert!(made.success(), "a FIFO");
        }
        let said = brought_within(&from, &to)
            .expect("⛔ a FIFO held bringing the stores over open")
            .unwrap();
        assert_eq!(said.came, vec!["portfolio.json"], "{said:?}");
        assert_eq!(said.skipped.len(), 2, "{said:?}");
        let _ = fs::remove_dir_all(root);
    }

    /// A store this machine already has is never written over.
    #[test]
    fn a_store_already_here_is_kept() {
        let root = temp("here");
        let from = root.join("hs");
        let to = root.join("osc");
        fs::create_dir_all(&from).unwrap();
        fs::create_dir_all(to.join(FOLDER)).unwrap();
        handscore(&from);
        fs::write(
            to.join(FOLDER).join("lessons.json"),
            r#"{"version":1,"courses":{},"last":"bass"}"#,
        )
        .unwrap();
        let said = bring_over(Some(&from), &to).unwrap();
        assert!(said.skipped.iter().any(|s| s.why == "already-here"));
        let progress = store::Store::<Progress>::in_dir(Some(&to.join(FOLDER))).read();
        assert_eq!(progress.last.as_deref(), Some("bass"));
        let _ = fs::remove_dir_all(root);
    }
}
