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
    env::var_os(key).filter(|value| !value.is_empty())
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
        let key = "WAVELYNE_STORE_TEST_EMPTY";
        // SAFETY-adjacent: single-threaded test, variable is unique to it.
        env::set_var(key, "");
        assert_eq!(non_empty_var(key), None);
        env::set_var(key, "x");
        assert_eq!(non_empty_var(key), Some(OsString::from("x")));
        env::remove_var(key);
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
