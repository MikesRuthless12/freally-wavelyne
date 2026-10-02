//! ⛔⛔ **THE APPLICATION'S IDENTIFIER, AND THE FOLDERS NAMED AFTER IT.**
//!
//! ▶ Owner, 2026-10-02: *"move all of them to com.freallyproducts"* — every
//! Freally app's id is the company's domain reversed (Freally Products LLC,
//! freallyproducts.com). Wavelyne's was `com.freally.wavelyne`; it is
//! [`IDENTIFIER`]. `src-tauri/tauri.conf.json` carries it, and
//! `the_bundle_carries_the_identifier` holds the two together.
//!
//! ⛔ **Tauri and the webview keep per-user data in folders named after it** —
//! WebView2's profile under `%LOCALAPPDATA%\<identifier>\EBWebView`, and the
//! `app_data_dir`, `app_local_data_dir`, `app_config_dir` and `app_cache_dir`
//! of every platform. A new identifier would start every one of them empty, so
//! [`migrate`] moves each old folder to its new name **once, at startup, before
//! the window opens** (and its webview takes the folder). A folder that already
//! has the new name is never touched, so this does nothing from the second
//! launch on.
//!
//! ⚠ **Wavelyne's own data is not in any of these.** The preferences, the
//! crash reports, the takes and the journal live under
//! [`crate::store::data_dir`], which is named after the product
//! ([`crate::store::APP_FOLDER`]), not the identifier — so they are where they
//! were, and `oscillates_own_data_is_named_after_the_product` says so.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// ⛔ **The application's identifier** — owner, 2026-10-02: *"move all of them
/// to com.freallyproducts"*. The bundle id on macOS, the name of Tauri's and
/// the webview's per-user folders everywhere.
pub const IDENTIFIER: &str = "com.freallyproducts.wavelyne";

/// The identifier every release before 2026-10-02 carried. ⚠ Only
/// [`migrate`] may name it: nothing else should ever look for it again.
pub const OLD_IDENTIFIER: &str = "com.freally.wavelyne";

/// What [`migrate_in`] did with one base folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Moved {
    /// There was nothing to move — no old folder, or the new one already
    /// exists, which is every launch after the first.
    Nothing,
    /// The old folder was renamed to the new name, whole.
    Renamed,
    /// The rename was refused, so the old folder was copied to the new name
    /// and then set aside as `<old>.moved` (or left, if even that was refused).
    Copied,
    /// It could not be moved; the old folder is as it was. The reason.
    Failed(String),
}

/// ⛔ **Moves every old folder to the new identifier**, in every per-user base
/// this platform keeps them in — what moved, where. Called from `main` before
/// the window is built.
#[must_use]
pub fn migrate() -> Vec<(PathBuf, Moved)> {
    bases_in(std::env::consts::OS, std::env::var_os)
        .into_iter()
        .map(|base| {
            let moved = migrate_in(&base);
            (base, moved)
        })
        .filter(|(_, moved)| *moved != Moved::Nothing)
        .collect()
}

/// The per-user folders `os` keeps identifier-named data in, from the
/// environment `var` reads — Tauri's `app_*_dir` bases, and on macOS the
/// webview's own.
///
/// ⚠ An empty variable is absent, as [`crate::store::data_dir`] treats one: a
/// relative base would move folders inside whatever directory the process
/// started in.
#[must_use]
pub fn bases_in(os: &str, var: impl Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    let read = |key: &str| var(key).filter(|value| !value.is_empty()).map(PathBuf::from);
    let home = read("HOME");
    let mut bases: Vec<PathBuf> = match os {
        // Roaming (`app_data_dir`, `app_config_dir`) and Local
        // (`app_local_data_dir`, `app_cache_dir`, and WebView2's profile).
        "windows" => [read("APPDATA"), read("LOCALAPPDATA")]
            .into_iter()
            .flatten()
            .collect(),
        // Application Support (data, local data, config), Caches, Logs, and
        // WebKit's own storage, which it keys on the bundle id.
        "macos" => home
            .map(|home| {
                ["Application Support", "Caches", "Logs", "WebKit", "HTTPStorages"]
                    .into_iter()
                    .map(|folder| home.join("Library").join(folder))
                    .collect()
            })
            .unwrap_or_default(),
        // The XDG data, config and cache homes, each with its default.
        _ => [
            ("XDG_DATA_HOME", ".local/share"),
            ("XDG_CONFIG_HOME", ".config"),
            ("XDG_CACHE_HOME", ".cache"),
        ]
        .into_iter()
        .filter_map(|(key, fallback)| {
            read(key).or_else(|| home.as_ref().map(|home| home.join(fallback)))
        })
        .collect(),
    };
    bases.dedup();
    bases
}

/// ⛔ **Moves `<base>/<old identifier>` to `<base>/<new identifier>`** — only
/// when the old one is there and the new one is not. A rename first, which is
/// atomic within one folder; if the operating system refuses it (a file held
/// open), a copy under a staging name, renamed into place whole, and the old
/// folder set aside rather than deleted.
pub fn migrate_in(base: &Path) -> Moved {
    let old = base.join(OLD_IDENTIFIER);
    let new = base.join(IDENTIFIER);
    if !old.is_dir() || new.exists() {
        return Moved::Nothing;
    }
    match fs::rename(&old, &new) {
        Ok(()) => Moved::Renamed,
        Err(_) => copy_then_set_aside(&old, &new),
    }
}

/// The fallback half of [`migrate_in`]. ⚠ Staged, so a copy that fails part
/// way leaves no half-filled new folder for the webview to open as if it were
/// whole — the old folder is then untouched, and the reason comes back.
fn copy_then_set_aside(old: &Path, new: &Path) -> Moved {
    let staging = new.with_file_name(format!("{IDENTIFIER}.migrating"));
    let _ = fs::remove_dir_all(&staging);
    let placed = copy_tree(old, &staging).and_then(|()| fs::rename(&staging, new));
    if let Err(error) = placed {
        let _ = fs::remove_dir_all(&staging);
        return Moved::Failed(error.to_string());
    }
    // ⚠ Set aside, never deleted: whatever refused the rename may still hold it.
    let _ = fs::rename(old, old.with_file_name(format!("{OLD_IDENTIFIER}.moved")));
    Moved::Copied
}

/// Copies the tree at `from` to `to`. ⚠ Files and folders only: a link is not
/// followed, so a copy cannot reach outside the folder it was asked to move.
fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    /// A base folder of a test's own.
    fn base(name: &str) -> PathBuf {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "wavelyne-identity-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// An old identifier folder holding a WebView2-shaped profile.
    fn old_profile(base: &Path) {
        let profile = base.join(OLD_IDENTIFIER).join("EBWebView").join("Default");
        fs::create_dir_all(&profile).unwrap();
        fs::write(profile.join("Preferences"), b"{\"camera\":\"granted\"}").unwrap();
        fs::write(base.join(OLD_IDENTIFIER).join("note.txt"), b"kept").unwrap();
    }

    /// The new folder holds exactly what the old one did.
    fn assert_moved(base: &Path) {
        let new = base.join(IDENTIFIER);
        assert_eq!(
            fs::read(new.join("EBWebView").join("Default").join("Preferences")).unwrap(),
            b"{\"camera\":\"granted\"}"
        );
        assert_eq!(fs::read(new.join("note.txt")).unwrap(), b"kept");
    }

    /// ⛔ Owner, 2026-10-02 — pinned, and held to the bundle's own config.
    #[test]
    fn the_bundle_carries_the_identifier() {
        assert_eq!(IDENTIFIER, "com.freallyproducts.wavelyne");
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../src-tauri/tauri.conf.json");
        let text = fs::read_to_string(&path).unwrap();
        let config: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(config["identifier"], IDENTIFIER);
        assert!(
            !text.contains(OLD_IDENTIFIER),
            "tauri.conf.json still names the old identifier"
        );
    }

    #[test]
    fn the_old_folder_is_moved_to_the_new_name_whole() {
        let base = base("rename");
        old_profile(&base);
        assert_eq!(migrate_in(&base), Moved::Renamed);
        assert_moved(&base);
        assert!(!base.join(OLD_IDENTIFIER).exists(), "the old folder stayed");
        assert_eq!(
            migrate_in(&base),
            Moved::Nothing,
            "a second launch moves nothing"
        );
        let _ = fs::remove_dir_all(&base);
    }

    /// ⛔ A new folder that already exists is the producer's current data —
    /// never replaced, never merged into.
    #[test]
    fn a_new_folder_that_exists_is_never_touched() {
        let base = base("both");
        old_profile(&base);
        fs::create_dir_all(base.join(IDENTIFIER)).unwrap();
        fs::write(base.join(IDENTIFIER).join("current.txt"), b"now").unwrap();
        assert_eq!(migrate_in(&base), Moved::Nothing);
        assert_eq!(
            fs::read(base.join(IDENTIFIER).join("current.txt")).unwrap(),
            b"now"
        );
        assert!(!base.join(IDENTIFIER).join("note.txt").exists());
        assert!(base.join(OLD_IDENTIFIER).join("note.txt").exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn nothing_to_move_is_nothing() {
        let base = base("empty");
        assert_eq!(migrate_in(&base), Moved::Nothing);
        assert!(!base.join(IDENTIFIER).exists(), "a folder was made from nothing");
        // ⚠ A FILE with the old name is not a folder to move.
        fs::write(base.join(OLD_IDENTIFIER), b"not a folder").unwrap();
        assert_eq!(migrate_in(&base), Moved::Nothing);
        let _ = fs::remove_dir_all(&base);
    }

    /// ⛔ The fallback when the rename is refused: copied whole under the new
    /// name, the old folder set aside — never deleted — and no staging left.
    #[test]
    fn a_refused_rename_is_copied_and_the_old_folder_set_aside() {
        let base = base("copy");
        old_profile(&base);
        let moved = copy_then_set_aside(&base.join(OLD_IDENTIFIER), &base.join(IDENTIFIER));
        assert_eq!(moved, Moved::Copied);
        assert_moved(&base);
        assert!(!base.join(OLD_IDENTIFIER).exists());
        let aside = base.join(format!("{OLD_IDENTIFIER}.moved"));
        assert_eq!(fs::read(aside.join("note.txt")).unwrap(), b"kept");
        assert!(!base.join(format!("{IDENTIFIER}.migrating")).exists());
        let _ = fs::remove_dir_all(&base);
    }

    /// ⛔ A copy that cannot be made leaves no new folder behind, and the old
    /// one exactly as it was.
    #[test]
    fn a_copy_that_fails_leaves_the_old_folder_as_it_was() {
        let base = base("fail");
        let missing = base.join(OLD_IDENTIFIER);
        let moved = copy_then_set_aside(&missing, &base.join(IDENTIFIER));
        assert!(matches!(moved, Moved::Failed(_)), "{moved:?}");
        assert!(!base.join(IDENTIFIER).exists());
        assert!(!base.join(format!("{IDENTIFIER}.migrating")).exists());
        let _ = fs::remove_dir_all(&base);
    }

    /// ⛔ Wavelyne's own data folder is named after the product, not the
    /// identifier: the migration never names it, and a folder of that name
    /// beside the identifier's is left exactly where it is.
    #[test]
    fn oscillates_own_data_is_named_after_the_product() {
        assert_eq!(crate::store::APP_FOLDER, "Freally Wavelyne");
        for identifier in [IDENTIFIER, OLD_IDENTIFIER] {
            assert_ne!(crate::store::APP_FOLDER, identifier);
        }
        if let Some(dir) = crate::store::data_dir() {
            assert_eq!(
                dir.file_name().and_then(|name| name.to_str()),
                Some(crate::store::APP_FOLDER)
            );
        }

        let base = base("own-data");
        old_profile(&base);
        let own = base.join(crate::store::APP_FOLDER);
        fs::create_dir_all(&own).unwrap();
        fs::write(own.join("preferences.json"), b"{}").unwrap();
        assert_eq!(migrate_in(&base), Moved::Renamed);
        assert_eq!(fs::read(own.join("preferences.json")).unwrap(), b"{}");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn the_bases_are_where_each_platform_keeps_them() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |key: &str| {
                pairs
                    .iter()
                    .find(|(name, _)| *name == key)
                    .map(|(_, value)| OsString::from(value))
            }
        };

        let windows = bases_in(
            "windows",
            env(&[
                ("APPDATA", r"C:\Users\p\AppData\Roaming"),
                ("LOCALAPPDATA", r"C:\Users\p\AppData\Local"),
            ]),
        );
        assert_eq!(
            windows,
            [
                PathBuf::from(r"C:\Users\p\AppData\Roaming"),
                PathBuf::from(r"C:\Users\p\AppData\Local"),
            ]
        );

        let macos = bases_in("macos", env(&[("HOME", "/Users/p")]));
        assert_eq!(macos.len(), 5);
        assert!(macos.contains(&PathBuf::from("/Users/p/Library/Application Support")));
        assert!(macos.contains(&PathBuf::from("/Users/p/Library/WebKit")));

        let linux = bases_in(
            "linux",
            env(&[("HOME", "/home/p"), ("XDG_CONFIG_HOME", "/home/p/.cfg")]),
        );
        assert_eq!(
            linux,
            [
                PathBuf::from("/home/p/.local/share"),
                PathBuf::from("/home/p/.cfg"),
                PathBuf::from("/home/p/.cache"),
            ]
        );

        // ⚠ Empty is absent: no relative base, ever.
        assert!(bases_in("windows", env(&[("APPDATA", ""), ("LOCALAPPDATA", "")])).is_empty());
        assert!(bases_in("linux", env(&[("HOME", "")])).is_empty());
    }
}
