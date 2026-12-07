//! ⛔⛔ **`words_get` AND `words_add`: THE PRODUCER'S OWN WORDS, KEPT ON THIS
//! MACHINE** — TASK-395, FR-109 (Freally Handscore's FR-092, owner
//! instructions 93 and 94).
//!
//! ⚠ The lane's Spelling switch is not here: it is one of this machine's
//! preferences (`lyricSpelling` in `preferences.json`, `src/state/
//! preferences.ts`), read and synced to every window like every other — never
//! a file and a pair of commands of its own (ALT#4, 2026-11-02).
//!
//! A word kept as typed in the Lyric Lane's line editor — its ✓, or Shift+Tab
//! — is never corrected again and is offered by completion: one list for this
//! machine, `words.json` in Wavelyne's data folder ([`crate::store`]), shared
//! by every window and read each time it is asked for, so a word kept in one is
//! known in all. ⚠ **The machine's, never the project's**: a project carried to
//! another machine does not teach it somebody else's spelling.
//!
//! ⛔ **Handscore's two commands, under Handscore's names**, so the page's
//! calls are its own (`commands.json` marks both answered). Neither changes the
//! project, so both are [`Kind::Read`](super::Kind::Read): ⚠ `words_add`
//! writes this machine's own file and nothing a project, its undo or a room
//! holds.
//!
//! ⛔ **Bounded and validated, and never a path from the page.** A word is
//! letters and apostrophes, a letter first, at most [`MAX_LEN`] characters,
//! kept in lower case; at most [`MAX_WORDS`] are kept; the file is read whole
//! up to [`MAX_FILE_BYTES`] or not at all. The page names a word, never where
//! it goes: the folder is the data directory's and the file's name is
//! [`FILE`].
//!
//! ⛔⛔ **A file that cannot be read is never written over** (R4-4's rule,
//! `store::read_document_whole`): it lists as nothing, and `words_add` refuses
//! with a sentence that names it, rather than replacing every word the producer
//! ever kept with one.

use std::collections::BTreeSet;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::registry::Reading;
use super::wire::{keys, no_args, BridgeError};

/// The file, in Wavelyne's data folder.
pub const FILE: &str = "words.json";
/// The most characters a kept word may have.
pub const MAX_LEN: usize = 64;
/// The most words kept.
pub const MAX_WORDS: usize = 10_000;
/// ⛔ The most of the file ever read. ⚠ Ten thousand words of sixty-four
/// characters, quoted, fit in well under a mebibyte.
pub const MAX_FILE_BYTES: usize = 1024 * 1024;

/// The file's shape.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    /// The format's version.
    version: u32,
    /// The words, in lower case.
    words: BTreeSet<String>,
}

/// The format this build writes.
const VERSION: u32 = 1;

/// ⛔ **Whether `word` may be kept**: letters and apostrophes, a letter first,
/// not too long. ⚠ No space, no syllable mark, no digit: a kept word is a word
/// the dictionary would check, and nothing else.
#[must_use]
pub fn is_word(word: &str) -> bool {
    let mut chars = word.chars();
    chars.next().is_some_and(char::is_alphabetic)
        && chars.all(|c| c.is_alphabetic() || c == '\'' || c == '’')
        && word.chars().count() <= MAX_LEN
}

/// Why a word was not kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// It is not a word ([`is_word`]).
    NotAWord,
    /// [`MAX_WORDS`] are kept already.
    Full,
    /// ⛔ The file is there and cannot be read: it is left as it is.
    Unreadable(String),
}

/// The words a stored file holds, or `None` for a file that is not this
/// format. ⚠ Words that are not words (a hand-edited file) are dropped.
fn parse(text: &str) -> Option<BTreeSet<String>> {
    let stored = serde_json::from_str::<Stored>(text).ok()?;
    Some(stored.words.into_iter().filter(|w| is_word(w)).collect())
}

/// ⛔ **The kept words in `dir`, in order** — nothing for no file, and nothing
/// for a file that cannot be read (which [`add_in`] then refuses to write
/// over).
#[must_use]
pub fn list_in(dir: &Path) -> Vec<String> {
    crate::store::read_document_whole_in(dir, FILE, MAX_FILE_BYTES)
        .ok()
        .flatten()
        .and_then(|text| parse(&text))
        .map(|words| words.into_iter().collect())
        .unwrap_or_default()
}

/// ⛔ **Keeps `word` in `dir`, in lower case, and answers the list as it now
/// is** — read, changed and written as one step under the store's lock, so two
/// windows keeping a word at once lose neither.
///
/// # Errors
/// [`Refusal`]: not a word, the list full, or a file that cannot be read.
pub fn add_in(dir: &Path, word: &str) -> Result<Vec<String>, Refusal> {
    if !is_word(word) {
        return Err(Refusal::NotAWord);
    }
    let kept = word.to_lowercase();
    let mut outcome: Result<Vec<String>, Refusal> = Err(Refusal::NotAWord);
    let written = crate::store::update_document_whole_in(dir, FILE, MAX_FILE_BYTES, |before| {
        let mut words = match before {
            None => BTreeSet::new(),
            Some(text) => {
                let Some(words) = parse(text) else {
                    outcome = Err(Refusal::Unreadable(format!(
                        "{FILE} in Wavelyne's data folder is not a list of words, so it was left \
                         as it is"
                    )));
                    return None;
                };
                words
            }
        };
        if words.contains(&kept) {
            outcome = Ok(words.into_iter().collect());
            return None;
        }
        if words.len() >= MAX_WORDS {
            outcome = Err(Refusal::Full);
            return None;
        }
        words.insert(kept.clone());
        let stored = Stored {
            version: VERSION,
            words,
        };
        let text = serde_json::to_string(&stored).ok()?;
        outcome = Ok(stored.words.into_iter().collect());
        Some(text)
    });
    match written {
        Ok(_) => outcome,
        Err(error) => Err(Refusal::Unreadable(format!(
            "{FILE} in Wavelyne's data folder could not be read or written: {error}"
        ))),
    }
}

/// ⛔ **Every word another `words.json` kept, kept here as well** — TASK-407:
/// Freally Handscore's own list, brought over on first run
/// (`score::lessons::migrate`). `other` is that file's text, read by the
/// caller; ⚠ the words already here stay, the list is still at most
/// [`MAX_WORDS`], and the whole is one write. Answers how many were new.
///
/// # Errors
/// [`Refusal::Unreadable`]: `other` is not a list of words, or the file here
/// cannot be read (it is left as it is).
pub(crate) fn keep_all_in(dir: &Path, other: &str) -> Result<usize, Refusal> {
    let theirs = parse(other)
        .ok_or_else(|| Refusal::Unreadable("the other list is not a list of words".to_owned()))?;
    let mut outcome: Result<usize, Refusal> = Ok(0);
    let written = crate::store::update_document_whole_in(dir, FILE, MAX_FILE_BYTES, |before| {
        let mut words = match before {
            None => BTreeSet::new(),
            Some(text) => {
                let Some(words) = parse(text) else {
                    outcome = Err(Refusal::Unreadable(format!(
                        "{FILE} in Wavelyne's data folder is not a list of words, so it was left \
                         as it is"
                    )));
                    return None;
                };
                words
            }
        };
        let had = words.len();
        for word in theirs {
            if words.len() >= MAX_WORDS {
                break;
            }
            words.insert(word);
        }
        if words.len() == had {
            return None;
        }
        outcome = Ok(words.len() - had);
        serde_json::to_string(&Stored {
            version: VERSION,
            words,
        })
        .ok()
    });
    match written {
        Ok(_) => outcome,
        Err(error) => Err(Refusal::Unreadable(format!(
            "{FILE} in Wavelyne's data folder could not be read or written: {error}"
        ))),
    }
}

/// What `words_add` takes.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WordsAdd {
    /// The word, as typed.
    word: String,
}

/// ⛔ **`words_get`**: this machine's kept words, in order — none where the
/// machine has no data folder.
pub(super) fn get(_reading: &Reading<'_>, args: Option<&Value>) -> Result<Value, BridgeError> {
    no_args("words_get", args)?;
    let words = crate::store::data_dir().map_or_else(Vec::new, |dir| list_in(&dir));
    Ok(json!(words))
}

/// ⛔ **`words_add`**: keeps one word, and answers the list as it now is. A
/// word that may not be kept, or a full list, is refused as arguments it does
/// not take (Handscore's own answer); a file that cannot be read, or no data
/// folder at all, is refused with the reason.
pub(super) fn add(_reading: &Reading<'_>, args: Option<&Value>) -> Result<Value, BridgeError> {
    let refused = || BridgeError::bad_args("words_add");
    let asked = args
        .and_then(|args| WordsAdd::deserialize(args).ok())
        .ok_or_else(refused)?;
    let reason = |sentence: String| {
        BridgeError::new(keys::REFUSED)
            .with("command", "words_add")
            .with("reason", sentence)
    };
    let dir = crate::store::data_dir().ok_or_else(|| {
        reason("this machine has no application data folder to keep words in".to_owned())
    })?;
    match add_in(&dir, &asked.word) {
        Ok(words) => Ok(json!(words)),
        Err(Refusal::NotAWord | Refusal::Full) => Err(refused()),
        Err(Refusal::Unreadable(sentence)) => Err(reason(sentence)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scratch folder of its own for one test.
    fn scratch(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("wavelyne-words-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        dir
    }

    #[test]
    fn a_kept_word_is_listed_in_lower_case_and_survives_a_restart() {
        let dir = scratch("kept");
        assert!(list_in(&dir).is_empty(), "nothing kept yet");
        assert_eq!(add_in(&dir, "Brrrap"), Ok(vec!["brrrap".to_owned()]));
        assert_eq!(
            add_in(&dir, "skrrt"),
            Ok(vec!["brrrap".to_owned(), "skrrt".to_owned()])
        );
        // Read again from the file, as another window and a restart read it.
        assert_eq!(list_in(&dir), vec!["brrrap", "skrrt"]);
        // Kept twice is kept once.
        assert_eq!(
            add_in(&dir, "SKRRT"),
            Ok(vec!["brrrap".to_owned(), "skrrt".to_owned()])
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_words_are_kept() {
        let dir = scratch("only");
        let long = "a".repeat(MAX_LEN + 1);
        for bad in [
            "",
            "two words",
            "la-la",
            "lamb_",
            "x1",
            "'twas",
            "../evil",
            long.as_str(),
        ] {
            assert_eq!(add_in(&dir, bad), Err(Refusal::NotAWord), "{bad:?}");
        }
        assert_eq!(add_in(&dir, "y'all"), Ok(vec!["y'all".to_owned()]));
        assert_eq!(
            add_in(&dir, "Ñandú"),
            Ok(vec!["y'all".to_owned(), "ñandú".to_owned()])
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_full_list_takes_no_more() {
        let dir = scratch("full");
        let words: BTreeSet<String> = (0..MAX_WORDS)
            .map(|i| {
                // ⚠ Letters only: the number spelled in letters a–j.
                i.to_string()
                    .chars()
                    .map(|d| char::from(b'a' + d.to_digit(10).map_or(0, |d| d as u8)))
                    .collect::<String>()
                    + "x"
            })
            .collect();
        assert_eq!(words.len(), MAX_WORDS);
        let text = serde_json::to_string(&Stored { version: 1, words }).unwrap();
        std::fs::write(dir.join(FILE), text).unwrap();
        assert_eq!(list_in(&dir).len(), MAX_WORDS);
        assert_eq!(add_in(&dir, "onemore"), Err(Refusal::Full));
        // A word already kept is still answered.
        assert!(add_in(&dir, "ax").is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_that_does_not_read_lists_nothing_and_is_never_written_over() {
        let dir = scratch("bad");
        std::fs::write(dir.join(FILE), "not json").unwrap();
        assert!(list_in(&dir).is_empty());
        assert!(matches!(add_in(&dir, "skrrt"), Err(Refusal::Unreadable(_))));
        assert_eq!(
            std::fs::read_to_string(dir.join(FILE)).unwrap(),
            "not json",
            "⛔ the damaged file is left as it is"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_past_the_bound_is_not_read() {
        let dir = scratch("big");
        let padding = " ".repeat(MAX_FILE_BYTES);
        std::fs::write(
            dir.join(FILE),
            format!("{{\"version\":1,\"words\":[\"ok\"]}}{padding}"),
        )
        .unwrap();
        assert!(list_in(&dir).is_empty());
        assert!(matches!(add_in(&dir, "skrrt"), Err(Refusal::Unreadable(_))));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
