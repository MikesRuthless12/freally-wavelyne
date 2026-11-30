//! Where Wavelyne keeps what it remembers about **this machine**, and how it
//! writes it.
//!
//! Two decisions are worth reading before changing anything here.
//!
//! ⛔ **The paths are computed, not depended on.** They are three environment
//! variables and a join — `directories`/`dirs` would pull a crate in for that,
//! and `docs/build-prompts-guide.md` § F-28 already states the three exact
//! paths, so a crate that decided differently would be a second opinion about a
//! documented fact.
//!
//! ⛔ **Every write is atomic.** A settings file is rewritten on every theme
//! change and every panel toggle, and the process it belongs to is a DAW that
//! can be killed mid-write by a plugin taking it down. A truncated JSON file is
//! a first run: the layout, the language and the EULA acceptance all gone at
//! once. Writing a sibling and renaming over the top means the reader sees
//! either the old file or the new one and never half of either.
//!
//! ⚠ What is stored here is **the machine's**, never the project's. A layout
//! that came from somebody else's 4K display must not decide what this one
//! opens at — `product-vision.md` § Layout system, "the machine winning when a
//! project's layout does not fit".

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The folder name, identical on all three operating systems.
///
/// ⚠ It has a space in it and that is deliberate: it is the product's name as a
/// user reads it, and it is what § F-28 tells them to look for when they go
/// hunting for a crash report.
pub const APP_FOLDER: &str = "Freally Wavelyne";

/// The file the front end's preferences live in.
pub const PREFERENCES_FILE: &str = "preferences.json";

/// Reads an environment variable, treating an empty value as absent.
///
/// ⚠ `%APPDATA%` set to the empty string is not the same as unset to
/// `env::var_os`, and joining onto it produces a relative path that writes into
/// whatever directory the process happened to start in.
fn non_empty_var(key: &str) -> Option<OsString> {
    non_empty(env::var_os(key))
}

/// [`non_empty_var`]'s rule on the value itself, so a test never writes the
/// process's environment (see its test).
fn non_empty(value: Option<OsString>) -> Option<OsString> {
    value.filter(|value| !value.is_empty())
}

/// The per-machine data directory for this application, or `None` when the
/// operating system will not say where it is.
///
/// ⚠ `None` is a real answer and callers must handle it. A container with no
/// `HOME` is the usual cause, and inventing `./data` there would scatter a
/// user's settings across whatever directory they launched from.
#[must_use]
pub fn data_dir() -> Option<PathBuf> {
    let base = if cfg!(target_os = "windows") {
        non_empty_var("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        non_empty_var("HOME").map(|home| PathBuf::from(home).join("Library/Application Support"))
    } else {
        non_empty_var("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| non_empty_var("HOME").map(|home| PathBuf::from(home).join(".local/share")))
    }?;
    Some(base.join(APP_FOLDER))
}

/// Where crash reports are written — § F-28's three paths.
#[must_use]
pub fn crash_dir() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("crashes"))
}

/// A named folder inside Wavelyne's data directory, created if it is not there.
///
/// ⚠ **Extracted at the third caller, not the fifth.** Takes, journals and the
/// crash reports each wrote the same four lines in a different file, and only
/// two of the three created the directory — which is exactly the split that
/// produces a fourth one that forgets.
#[must_use]
pub fn sub_dir(name: &str) -> Option<PathBuf> {
    let dir = data_dir()?.join(name);
    fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// Reads a document from the data directory.
///
/// ⚠ A missing file and an unreadable one both come back as `None`. That is
/// correct for everything stored here: the answer to "what did this machine
/// remember?" when the file cannot be read is "nothing", and the recovery —
/// open at defaults — is the same either way.
#[must_use]
pub fn read_document(name: &str) -> Option<String> {
    fs::read_to_string(data_dir()?.join(name)).ok()
}

/// Writes a document into the data directory, atomically.
///
/// # Errors
/// Any filesystem failure: the directory could not be created, the disk is
/// full, the file is locked. ⛔ Reported rather than swallowed — a settings
/// write that silently does nothing is a preference that resets every launch
/// and no way to find out why.
pub fn write_document(name: &str, contents: &str) -> io::Result<()> {
    let dir = data_dir().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "this machine has no application data directory",
        )
    })?;
    fs::create_dir_all(&dir)?;
    write_atomic(&dir.join(name), contents)
}

/// ⛔⛔ **ONE LOCK FOR EVERY READ-MODIFY-WRITE OF A DOCUMENT IN THIS PROCESS** —
/// CRS4/CRB3, RC review of 2026-09-24.
///
/// ▶ `preferences.json` has four writers in this process: the page (once per
/// window — a detached panel is its own webview), the window's geometry on
/// close, and the splash's flag. Each read the file, changed its keys and wrote
/// the whole thing back, with nothing between the read and the write — so two
/// that overlapped each wrote the file as it was BEFORE the other, and one of
/// them lost: a theme chosen in one window put back by a splitter dragged in
/// another.
///
/// ⚠ **One lock for every document**, not one per file: they are small, they
/// are written on a person's timescale, and a map of locks keyed by name is a
/// second thing to get wrong for no measurable gain.
static DOCUMENTS: Mutex<()> = Mutex::new(());

/// ⛔⛔ **READ, CHANGE AND WRITE A DOCUMENT AS ONE STEP** — the only way a
/// document shared by more than one writer may be written.
///
/// `change` is handed the document as it is on disk now (or `None`) and
/// answers the whole new text, or `None` to leave the file alone. ⚠ It runs
/// under the lock, so it must be quick and must not write documents itself.
///
/// Answers whether anything was written.
///
/// # Errors
/// Any filesystem failure writing the result — see [`write_document`].
pub fn update_document(
    name: &str,
    change: impl FnOnce(Option<&str>) -> Option<String>,
) -> io::Result<bool> {
    let dir = data_dir().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "this machine has no application data directory",
        )
    })?;
    update_document_in(&dir, name, change)
}

/// [`update_document`] in a given folder — the whole of it, so a test can
/// drive it without this machine's data directory.
fn update_document_in(
    dir: &Path,
    name: &str,
    change: impl FnOnce(Option<&str>) -> Option<String>,
) -> io::Result<bool> {
    update_with(dir, name, |path| Ok(fs::read_to_string(path).ok()), change)
}

/// ⛔ The read-change-write every document goes through, under [`DOCUMENTS`],
/// reading the document as `read` says.
fn update_with(
    dir: &Path,
    name: &str,
    read: impl FnOnce(&Path) -> io::Result<Option<String>>,
    change: impl FnOnce(Option<&str>) -> Option<String>,
) -> io::Result<bool> {
    // ⚠ A poisoned lock means a writer panicked mid-change; the file itself is
    // whole (the write is atomic), so carrying on is safe.
    let _held = DOCUMENTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let path = dir.join(name);
    let before = read(&path)?;
    let Some(after) = change(before.as_deref()) else {
        return Ok(false);
    };
    fs::create_dir_all(dir)?;
    write_atomic(&path, &after)?;
    Ok(true)
}

/// ⛔⛔ **A DOCUMENT WHOSE LOSS MATTERS, READ WHOLE OR NOT AT ALL** — R4-4,
/// M3's closeout (2026-10-31).
///
/// `Ok(None)` is *there is no such file*, and nothing else is. ⛔ A file that
/// cannot be opened, is not text, or is larger than `most` bytes is an error
/// naming it — so a caller never takes a damaged document for an empty one and
/// writes over it. ▶ [`read_document`]'s *"unreadable is nothing"* is right for
/// a theme or a layout; it let the next star replace a damaged
/// `instrument-browser.json` — every saved sound in it — with an empty one.
///
/// ⛔ **Bounded before it is read**: one byte past `most` is read, never the
/// whole file.
///
/// # Errors
/// The file is unreadable, not text, or too large — a sentence naming it.
pub fn read_document_whole(name: &str, most: usize) -> io::Result<Option<String>> {
    let dir = data_dir().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "this machine has no application data directory",
        )
    })?;
    read_document_whole_in(&dir, name, most)
}

/// [`read_document_whole`] in a given folder — so a test can read without
/// this machine's data directory.
///
/// # Errors
/// As [`read_document_whole`].
pub fn read_document_whole_in(dir: &Path, name: &str, most: usize) -> io::Result<Option<String>> {
    read_whole(&dir.join(name), most)
}

/// [`read_document_whole`] at a path.
///
/// ⛔⛔ **Only a regular file is read** — 425.2's last batch (AR13''), asked of
/// the OPENED handle, so nothing can take the name between the asking and the
/// reading. ▶ The check stood in the lessons' store alone, so the words, the
/// listening settings and every other document read here opened whatever stood
/// at their names: a FIFO is opened only when a writer comes, which may be
/// never, and a link to `/dev/zero` is a file that never ends — both under the
/// session's lock. ⚠ Opened without waiting ([`open_to_read`]), and a link is
/// followed and judged by what it reaches.
fn read_whole(path: &Path, most: usize) -> io::Result<Option<String>> {
    use std::io::Read;
    let named = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let file = match open_to_read(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(io::Error::new(error.kind(), format!("{named}: {error}"))),
    };
    let regular = file
        .metadata()
        .map_err(|error| io::Error::new(error.kind(), format!("{named}: {error}")))?
        .is_file();
    if !regular {
        // ⚠ Not `InvalidData`: that is this reader's word for bytes that are
        // not the format — the soundbook's *damaged, move it aside* — and a
        // folder or a FIFO in the file's place is no such thing.
        return Err(io::Error::other(format!("{named} is not a file")));
    }
    let mut bytes = Vec::new();
    let limit = u64::try_from(most).unwrap_or(u64::MAX).saturating_add(1);
    file.take(limit)
        .read_to_end(&mut bytes)
        .map_err(|error| io::Error::new(error.kind(), format!("{named}: {error}")))?;
    if bytes.len() > most {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{named} is larger than {most} bytes"),
        ));
    }
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, format!("{named} is not text")))
}

/// ⛔ **`path` opened to read, never waiting on what it is** — [`read_whole`]
/// asks the handle. ⚠ On Unix with `O_NONBLOCK`, so a FIFO opens at once
/// rather than when a writer comes (a regular file's reads ignore the flag);
/// on Windows with `FILE_FLAG_BACKUP_SEMANTICS`, so a folder opens too and is
/// refused for what it is, the same sentence as everywhere else.
fn open_to_read(path: &Path) -> io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(&mut options, O_NONBLOCK);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::custom_flags(&mut options, FILE_FLAG_BACKUP_SEMANTICS);
    options.open(path)
}

/// Unix's `O_NONBLOCK`, which `std` does not name (and `libc` is not a
/// dependency of this crate): Linux's and Android's on every architecture this
/// ships for (x86-64, ARM)…
#[cfg(any(target_os = "linux", target_os = "android"))]
const O_NONBLOCK: i32 = 0o4000;
/// …and the BSDs' and Apple's.
#[cfg(all(unix, not(any(target_os = "linux", target_os = "android"))))]
const O_NONBLOCK: i32 = 0x0004;
/// Windows' `FILE_FLAG_BACKUP_SEMANTICS`: a folder may be opened (to be asked
/// what it is, and refused).
#[cfg(windows)]
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;

/// ⛔ **[`update_document`] for a document whose loss matters** — read with
/// [`read_document_whole`], so one this build cannot read is never written
/// over: the error comes back and the file is left as it is.
///
/// # Errors
/// The document could not be read whole, or the write failed.
pub(crate) fn update_document_whole_in(
    dir: &Path,
    name: &str,
    most: usize,
    change: impl FnOnce(Option<&str>) -> Option<String>,
) -> io::Result<bool> {
    update_with(dir, name, |path| read_whole(path, most), change)
}

/// ⛔ **A settings document's `given` read as a `T`, a field at a time** — `T`'s defaults, with
/// every field of `given` this build reads the same way laid over them; one it cannot read keeps
/// its default. ⚠ Objects are followed into, so a bad field inside `playing` costs that field and
/// not the rest of `playing`; a field `T` does not have is ignored. ▶ `midi.json`'s reader
/// (`midiin::parse`, R4-7) and `retro.json`'s (`retro::RetroSettings::parse`).
pub(crate) fn lenient<T>(given: &serde_json::Value) -> T
where
    T: Default + serde::Serialize + serde::de::DeserializeOwned,
{
    let Ok(mut kept) = serde_json::to_value(T::default()) else {
        return T::default();
    };
    absorb::<T>(&mut kept, &mut String::new(), given);
    serde_json::from_value(kept).unwrap_or_default()
}

/// [`lenient`]'s walk: `given`'s fields laid into `kept` at `at` (a JSON
/// pointer), each kept only if the whole still reads as a `T`.
fn absorb<T: serde::de::DeserializeOwned>(
    kept: &mut serde_json::Value,
    at: &mut String,
    given: &serde_json::Value,
) {
    let serde_json::Value::Object(fields) = given else {
        return;
    };
    for (key, value) in fields {
        let before = at.len();
        // ⚠ Escaped, so a key from the file cannot name a path of its own.
        at.push('/');
        at.push_str(&key.replace('~', "~0").replace('/', "~1"));
        match kept.pointer(at) {
            None => {}
            Some(current) if current.is_object() && value.is_object() => {
                absorb::<T>(kept, at, value);
            }
            Some(current) => {
                let was = current.clone();
                if let Some(slot) = kept.pointer_mut(at) {
                    *slot = value.clone();
                }
                if serde_json::from_value::<T>(kept.clone()).is_err() {
                    if let Some(slot) = kept.pointer_mut(at) {
                        *slot = was;
                    }
                }
            }
        }
        at.truncate(before);
    }
}

/// ⛔⛔ **DELEGATED. THERE IS ONE ATOMIC WRITER AND THIS IS NOT IT.**
///
/// ▶ This file used to carry its own `write_atomic`, and it was weaker than
/// `wavelyne_project::io::write_atomic` in three ways that matter on a path
/// every theme change and every panel toggle takes:
///
/// * the temporary was `path.with_extension("tmp")` — **fully predictable**;
/// * it was written with `fs::write`, i.e. `O_CREAT|O_WRONLY|O_TRUNC`, which
///   **follows a symlink**; and
/// * there was no `sync_all`, so a power loss between the write and the rename
///   could leave the renamed file empty.
///
/// ⛔ **That is the exact attack `io.rs` documents having already fixed once**:
/// a pre-created `<name>.tmp` pointing at something else means the next settings
/// write truncates and writes the link target, then renames the *link* into
/// place. `io.rs` uses `create_new` (`O_CREAT|O_EXCL`), which refuses an
/// existing node rather than following it, and a uuid nonce so a stale
/// temporary cannot make the next write fail.
///
/// ⚠ `io.rs`' own header says *"One implementation, one answer: the rule this
/// carries is stated in `SECURITY.md`, and a second writer that did not follow
/// it would make that statement false without touching it."* This was that
/// second writer. Found by `/simplify`, 2026-09-16.
fn write_atomic(path: &Path, contents: &str) -> io::Result<()> {
    // ⚠ The error is flattened to `io::Error` because that is what this
    // module's callers already handle; the message keeps the path `IoError`
    // names, which is the part a person reads.
    wavelyne_project::io::write_atomic(contents.as_bytes(), path)
        .map_err(|error| io::Error::other(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_is_the_product_name_a_user_would_look_for() {
        // ⛔ § F-28 tells the user this exact string when they go looking for a
        // crash report. If it changes, that documentation is wrong.
        assert_eq!(APP_FOLDER, "Freally Wavelyne");
    }

    #[test]
    fn the_crash_directory_sits_inside_the_data_directory() {
        // Both can be `None` on a machine with no HOME, and that agreement is
        // the thing worth asserting — a crash directory that resolves when the
        // data directory does not would be writing somewhere unexpected.
        match (data_dir(), crash_dir()) {
            (Some(data), Some(crashes)) => assert_eq!(crashes, data.join("crashes")),
            (None, None) => {}
            (data, crashes) => panic!("data_dir() and crash_dir() disagree: {data:?} {crashes:?}"),
        }
    }

    #[test]
    fn an_empty_environment_variable_is_treated_as_absent() {
        // ⛔ Watched failing: without the `.filter`, `%APPDATA%=""` produces
        // `Freally Wavelyne/preferences.json` relative to the working directory.
        // ⛔⛔ Through the value, never `env::set_var` (2026-11-22): libtest runs
        // this binary's tests on parallel threads, and on Linux a C `getenv`
        // (ALSA's, linked through cpal) racing a `setenv` can crash the whole
        // binary. `wavelyne_app` died mid-run on ci:linux twice in five runs.
        assert_eq!(non_empty(Some(OsString::new())), None);
        assert_eq!(
            non_empty(Some(OsString::from("x"))),
            Some(OsString::from("x"))
        );
        assert_eq!(non_empty(None), None);
    }

    /// ⛔⛔ **CRS4/CRB3 — TWO WRITERS OF DIFFERENT KEYS BOTH SURVIVE.**
    ///
    /// ▶ Every writer of `preferences.json` read the file, set its keys and
    /// wrote the whole thing back, so two that overlapped each wrote the file as
    /// it stood BEFORE the other — and the loser's setting silently reverted.
    /// ⚠ Many writers at once, so an unlocked read-modify-write loses keys on
    /// any ordinary run rather than once in a thousand.
    #[test]
    fn concurrent_writers_of_different_keys_both_survive() {
        let dir = env::temp_dir().join("wavelyne-store-concurrent-test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp directory");
        let writers: Vec<std::thread::JoinHandle<()>> = (0..16)
            .map(|writer| {
                let dir = dir.clone();
                std::thread::spawn(move || {
                    for round in 0..8 {
                        let key = format!("writer{writer}");
                        update_document_in(&dir, "shared.json", |before| {
                            // ⚠ A pause between the read and the write, as a
                            // real writer's parse and merge take.
                            std::thread::sleep(std::time::Duration::from_micros(200));
                            crate::prefs::merge_patch(
                                &serde_json::json!({ key: round }).to_string(),
                                before,
                            )
                        })
                        .expect("the write goes through");
                    }
                })
            })
            .collect();
        for writer in writers {
            writer.join().expect("a writer finished");
        }
        let stored: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(dir.join("shared.json")).expect("read"))
                .expect("json");
        for writer in 0..16 {
            assert_eq!(
                stored.get(format!("writer{writer}")),
                Some(&serde_json::json!(7)),
                "⛔⛔ writer {writer}'s key was lost to a writer that overlapped it"
            );
        }
        let _ = fs::remove_dir_all(&dir);
    }

    /// A scratch folder of this test's own.
    fn scratch(name: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!("wavelyne-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("a scratch folder");
        dir
    }

    /// ⛔⛔ 425.2's last batch (AR13''): **a document that is not a file is
    /// refused, saying so** — asked of the opened handle, never of the path
    /// first. ▶ The regular-file check stood in the lessons' store alone, so
    /// the words, the listening settings and every other document read here
    /// opened whatever stood at their names. ⚠ A folder: on every platform.
    #[test]
    fn a_folder_where_a_document_should_be_is_refused_as_no_file() {
        let dir = scratch("folder");
        fs::create_dir_all(dir.join("words.json")).expect("a folder at the name");
        match read_document_whole_in(&dir, "words.json", 1_000) {
            Ok(read) => panic!("⛔ a folder read as a document: {read:?}"),
            Err(error) => {
                assert!(
                    error.to_string().contains("words.json is not a file"),
                    "⛔ refused without saying it is not a file: {error}"
                );
                // ⚠ Not the reader's word for bytes of the wrong format, which
                // the soundbook calls damaged.
                assert_ne!(error.kind(), io::ErrorKind::InvalidData, "{error}");
            }
        }
        // ⚠ And a file there still reads.
        fs::write(dir.join("kept.json"), "{}").expect("a file");
        assert_eq!(
            read_document_whole_in(&dir, "kept.json", 1_000).expect("reads"),
            Some("{}".to_owned())
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// ⛔⛔ 425.2's last batch (AR13''): **a FIFO where a document should be is
    /// refused at once** — opening one for reading waits for a writer that may
    /// never come, and the words and listening settings are read under the
    /// session's lock.
    #[cfg(unix)]
    #[test]
    fn a_fifo_where_a_document_should_be_is_refused_at_once() {
        let dir = scratch("fifo");
        let made = std::process::Command::new("mkfifo")
            .arg(dir.join("words.json"))
            .status()
            .expect("mkfifo runs");
        assert!(made.success(), "a FIFO");
        let (told, read) = std::sync::mpsc::channel();
        let held = dir.clone();
        std::thread::spawn(move || {
            let _ = told.send(
                read_document_whole_in(&held, "words.json", 1_000).map_err(|e| e.to_string()),
            );
        });
        match read.recv_timeout(std::time::Duration::from_secs(10)) {
            Ok(Err(said)) => assert!(said.contains("words.json is not a file"), "{said}"),
            Ok(Ok(read)) => panic!("⛔ a FIFO read as a document: {read:?}"),
            Err(_) => panic!("⛔ a FIFO held the document's read open"),
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_atomic_write_replaces_an_existing_file() {
        let dir = env::temp_dir().join("wavelyne-store-atomic-test");
        fs::create_dir_all(&dir).expect("temp directory");
        let path = dir.join("document.json");

        write_atomic(&path, "{\"first\":true}").expect("first write");
        assert_eq!(fs::read_to_string(&path).expect("read"), "{\"first\":true}");

        // ⛔ The second write is the one that matters: on Windows a raw
        // `MoveFileW` would fail here rather than replace.
        write_atomic(&path, "{\"second\":true}").expect("second write");
        assert_eq!(
            fs::read_to_string(&path).expect("read"),
            "{\"second\":true}"
        );

        // …and it leaves no sibling behind.
        assert!(!path.with_extension("tmp").exists());

        fs::remove_dir_all(&dir).expect("clean up");
    }
}
