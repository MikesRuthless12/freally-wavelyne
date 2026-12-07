//! ⛔ **Where a scan looks** — TASK-070A.
//!
//! TASK-070 builds the scanner; this decides where it looks, and without it the
//! scanner has nothing to scan.
//!
//! ## ⛔ The defaults are the specifications' own folders, not ours to invent
//!
//! | | VST 3 | CLAP |
//! |---|---|---|
//! | Windows | `%COMMONPROGRAMFILES%\VST3` | `%COMMONPROGRAMFILES%\CLAP`, `%LOCALAPPDATA%\Programs\Common\CLAP` |
//! | macOS | `/Library/Audio/Plug-Ins/VST3`, `~/Library/Audio/Plug-Ins/VST3` | `/Library/Audio/Plug-Ins/CLAP`, `~/Library/Audio/Plug-Ins/CLAP` |
//! | Linux | `/usr/lib/vst3`, `/usr/local/lib/vst3`, `~/.vst3` | `/usr/lib/clap`, `/usr/local/lib/clap`, `~/.clap` |
//!
//! ⚠ **They can be turned off but not edited.** A user who has moved their
//! plugins *adds* the new folder rather than rewriting the standard one, so the
//! list always shows what the standard says as well as what this machine does.
//! An editable default is a support question that begins *"I don't know what it
//! used to say."*
//!
//! ## ⛔ Five user folders, said out loud and enforced
//!
//! Scanning spawns a process per plugin with a timeout. An unbounded list of
//! network drives is how a scan takes an hour, so the limit is real —
//! [`ScanPaths::add`] refuses the sixth, and the front end disables *Add folder*
//! at five with a tooltip that says why (§ F-34: a disabled control explains
//! itself).
//!
//! ## ⚠ A missing folder is shown and kept, never dropped
//!
//! An external drive that is unplugged today is plugged in tomorrow. Silently
//! removing the row loses the user's setting and they never find out why.
//! [`PluginFolder::missing`] is what the row draws itself grey from.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::device::PluginFormat;

/// ⛔ **How many folders of their own a user may add.**
///
/// ⚠ Said out loud rather than enforced quietly: *Add folder* disables at five
/// and its tooltip gives this reason.
pub const MAX_USER_FOLDERS: usize = 5;

/// Where a folder in the list came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum FolderSource {
    /// ⛔ One of the format specifications' own locations.
    ///
    /// ⚠ It may be switched off. It may **not** be edited or removed: the list
    /// is also documentation of what the standard says.
    Standard,
    /// One of the user's own, up to [`MAX_USER_FOLDERS`].
    User,
}

/// One folder a scan may walk.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PluginFolder {
    /// ⛔ **The full path, and it is also the label.**
    ///
    /// ⚠ Not a nickname. A nickname is a second name for a path and the two
    /// drift the first time a folder moves.
    pub path: String,
    /// Which format's standard location this is, or `None` for a user folder,
    /// which is walked for both.
    pub format: Option<PluginFormat>,
    /// Standard or the user's own.
    pub source: FolderSource,
    /// Whether a scan walks it.
    pub enabled: bool,
    /// ⛔ Whether it is not there right now.
    ///
    /// ⚠ Recomputed on every read rather than stored: an external drive is
    /// plugged in between one scan and the next, and a cached "missing" is a
    /// row that stays grey after the drive comes back.
    pub missing: bool,
}

impl PluginFolder {
    /// A folder as it is right now, with [`Self::missing`] freshly answered.
    #[must_use]
    pub fn refreshed(&self) -> Self {
        let mut copy = self.clone();
        copy.missing = !Path::new(&self.path).is_dir();
        copy
    }
}

/// Every folder a scan may walk, standard and user.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ScanPaths {
    /// ⛔ Which standard folders are switched **off**, by path.
    ///
    /// ⚠ Stored as the exceptions rather than as the whole list, and that is
    /// deliberate: the standard list is per-machine and per-version, so a
    /// preferences file holding a *copy* of it would pin a machine's answer
    /// into a document that outlives the machine.
    pub disabled_standard: Vec<String>,
    /// The user's own folders, in the order they were added.
    pub user: Vec<String>,
}

impl ScanPaths {
    /// The whole list a settings panel draws, standard first.
    #[must_use]
    pub fn folders(&self) -> Vec<PluginFolder> {
        let mut folders: Vec<PluginFolder> = default_folders()
            .into_iter()
            .map(|mut folder| {
                folder.enabled = !self.disabled_standard.contains(&folder.path);
                folder.refreshed()
            })
            .collect();
        folders.extend(self.user.iter().map(|path| {
            PluginFolder {
                path: path.clone(),
                format: None,
                source: FolderSource::User,
                enabled: true,
                missing: false,
            }
            .refreshed()
        }));
        folders
    }

    /// ⛔ **Every path a rescan walks — the enabled defaults and every user
    /// folder.**
    ///
    /// ⚠ **A rescan is all of them, every time.** Walking only the folder that
    /// changed is the optimisation that makes *"I moved my plugins and Wavelyne
    /// still cannot find them"* a support question. The cache key is already
    /// path + mtime + size, so a full walk of an unchanged folder is cheap and
    /// is the honest default.
    #[must_use]
    pub fn to_scan(&self) -> Vec<PathBuf> {
        self.folders()
            .into_iter()
            .filter(|folder| folder.enabled && !folder.missing)
            .map(|folder| PathBuf::from(folder.path))
            .collect()
    }

    /// Add one of the user's own folders.
    ///
    /// # Errors
    /// [`PathError::TooMany`] at [`MAX_USER_FOLDERS`], [`PathError::Duplicate`]
    /// for a path that is already in the list — standard or user.
    pub fn add(&mut self, path: &Path) -> Result<(), PathError> {
        let text = path.display().to_string();
        if self.user.iter().any(|existing| same_path(existing, &text)) {
            return Err(PathError::Duplicate(text));
        }
        // ⚠ A user folder that duplicates a standard one is refused rather than
        // silently accepted: it would double every plugin in the results, and
        // the row the user could then remove is not the one doing it.
        if default_folders()
            .iter()
            .any(|folder| same_path(&folder.path, &text))
        {
            return Err(PathError::AlreadyStandard(text));
        }
        if self.user.len() >= MAX_USER_FOLDERS {
            return Err(PathError::TooMany {
                limit: MAX_USER_FOLDERS,
            });
        }
        self.user.push(text);
        Ok(())
    }

    /// Remove one of the user's own folders.
    ///
    /// ⚠ Answers `false` for a standard folder, which cannot be removed — only
    /// switched off. See [`Self::set_enabled`].
    pub fn remove(&mut self, path: &str) -> bool {
        let before = self.user.len();
        self.user.retain(|existing| !same_path(existing, path));
        self.user.len() != before
    }

    /// Switch a standard folder on or off.
    ///
    /// ⚠ Answers `false` for a path that is not a standard folder. A user
    /// folder is removed rather than disabled: it is already the user's own
    /// list, and two ways to say "do not walk this" is one too many.
    pub fn set_enabled(&mut self, path: &str, enabled: bool) -> bool {
        if !default_folders()
            .iter()
            .any(|folder| same_path(&folder.path, path))
        {
            return false;
        }
        self.disabled_standard
            .retain(|existing| !same_path(existing, path));
        if !enabled {
            self.disabled_standard.push(path.to_owned());
        }
        true
    }
}

/// What can go wrong adding a folder.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PathError {
    /// The list is already at [`MAX_USER_FOLDERS`].
    #[error(
        "{limit} folders is the limit, and it is there because a scan spawns a process per plugin"
    )]
    TooMany {
        /// How many are allowed.
        limit: usize,
    },
    /// It is already in the user's list.
    #[error("{0} is already in the list")]
    Duplicate(String),
    /// It is one of the standard folders, which is always in the list.
    #[error("{0} is a standard folder — switch it on rather than adding it")]
    AlreadyStandard(String),
}

/// ⛔ **The standard folders for this operating system**, expanded.
///
/// ⚠ A folder whose environment variable is not set is **left out** rather than
/// listed with an unexpanded `%COMMONPROGRAMFILES%` in it. A path with a
/// variable name still in it is a path that will never match anything and looks
/// like a bug in the panel.
#[must_use]
pub fn default_folders() -> Vec<PluginFolder> {
    let mut folders = Vec::new();
    let mut push = |path: Option<PathBuf>, format: PluginFormat| {
        if let Some(path) = path {
            folders.push(PluginFolder {
                path: path.display().to_string(),
                format: Some(format),
                source: FolderSource::Standard,
                enabled: true,
                missing: false,
            });
        }
    };

    if cfg!(target_os = "windows") {
        let common = common_program_files();
        push(
            common.as_ref().map(|base| base.join("VST3")),
            PluginFormat::Vst3,
        );
        push(common.map(|base| base.join("CLAP")), PluginFormat::Clap);
        push(
            std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .map(|base| base.join("Programs").join("Common").join("CLAP")),
            PluginFormat::Clap,
        );
    } else if cfg!(target_os = "macos") {
        push(
            Some(PathBuf::from("/Library/Audio/Plug-Ins/VST3")),
            PluginFormat::Vst3,
        );
        push(
            home().map(|base| base.join("Library/Audio/Plug-Ins/VST3")),
            PluginFormat::Vst3,
        );
        push(
            Some(PathBuf::from("/Library/Audio/Plug-Ins/CLAP")),
            PluginFormat::Clap,
        );
        push(
            home().map(|base| base.join("Library/Audio/Plug-Ins/CLAP")),
            PluginFormat::Clap,
        );
    } else {
        push(Some(PathBuf::from("/usr/lib/vst3")), PluginFormat::Vst3);
        push(
            Some(PathBuf::from("/usr/local/lib/vst3")),
            PluginFormat::Vst3,
        );
        push(home().map(|base| base.join(".vst3")), PluginFormat::Vst3);
        push(Some(PathBuf::from("/usr/lib/clap")), PluginFormat::Clap);
        push(
            Some(PathBuf::from("/usr/local/lib/clap")),
            PluginFormat::Clap,
        );
        push(home().map(|base| base.join(".clap")), PluginFormat::Clap);
    }
    folders
}

/// ⛔ **Windows' Common Files** (`%COMMONPROGRAMFILES%`), where the standard
/// `VST3` and `CLAP` folders are and where Wavelyne's installer puts the
/// plugins it carries (`scan::bundled_root`). `None` when it is not set — and
/// read here only, so the two cannot disagree about where that is.
#[must_use]
pub fn common_program_files() -> Option<PathBuf> {
    std::env::var_os("COMMONPROGRAMFILES").map(PathBuf::from)
}

/// The user's home folder, where the platform has one.
fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

/// Whether two paths name the same folder, as far as this can be known without
/// touching the disk.
///
/// ⚠ **Case-insensitive on Windows and macOS**, because their file systems are,
/// and a user who typed `c:\plugins` is not adding a second copy of `C:\Plugins`.
/// ⚠ Separators are normalised for the same reason.
fn same_path(left: &str, right: &str) -> bool {
    let normalise = |text: &str| {
        let trimmed = text.trim_end_matches(['/', '\\']).replace('\\', "/");
        if cfg!(target_os = "linux") {
            trimmed
        } else {
            trimmed.to_lowercase()
        }
    };
    normalise(left) == normalise(right)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_the_specifications_own_folders() {
        let folders = default_folders();
        assert!(!folders.is_empty(), "every platform has some");
        let joined = folders
            .iter()
            .map(|folder| folder.path.clone())
            .collect::<Vec<_>>()
            .join(" | ");
        if cfg!(target_os = "windows") {
            assert!(joined.contains("VST3"), "{joined}");
            assert!(joined.contains("CLAP"), "{joined}");
        } else if cfg!(target_os = "macos") {
            assert!(joined.contains("/Library/Audio/Plug-Ins/VST3"), "{joined}");
        } else {
            assert!(joined.contains("/usr/lib/vst3"), "{joined}");
            assert!(joined.contains("/usr/lib/clap"), "{joined}");
        }
        assert!(
            folders
                .iter()
                .all(|folder| folder.source == FolderSource::Standard),
            "every default is a standard folder"
        );
    }

    #[test]
    fn no_default_carries_an_unexpanded_variable_name() {
        // ⛔ A path with `%COMMONPROGRAMFILES%` still in it never matches
        // anything and reads as a bug in the panel.
        for folder in default_folders() {
            assert!(!folder.path.contains('%'), "{}", folder.path);
            assert!(!folder.path.contains("$HOME"), "{}", folder.path);
        }
    }

    #[test]
    fn five_is_the_limit_and_the_sixth_says_why() {
        let mut paths = ScanPaths::default();
        for index in 0..MAX_USER_FOLDERS {
            paths
                .add(Path::new(&format!("/plugins/folder-{index}")))
                .expect("under the limit");
        }
        let error = paths
            .add(Path::new("/plugins/one-too-many"))
            .expect_err("refused");
        assert_eq!(
            error,
            PathError::TooMany {
                limit: MAX_USER_FOLDERS
            }
        );
        assert!(error.to_string().contains("process per plugin"), "{error}");
        assert_eq!(paths.user.len(), MAX_USER_FOLDERS);
    }

    #[test]
    fn the_same_folder_cannot_be_added_twice() {
        let mut paths = ScanPaths::default();
        paths.add(Path::new("/plugins/mine")).expect("first");
        let error = paths.add(Path::new("/plugins/mine")).expect_err("second");
        assert!(matches!(error, PathError::Duplicate(_)), "{error}");
    }

    #[test]
    fn a_trailing_separator_is_not_a_different_folder() {
        let mut paths = ScanPaths::default();
        paths.add(Path::new("/plugins/mine")).expect("first");
        assert!(paths.add(Path::new("/plugins/mine/")).is_err());
    }

    #[test]
    fn a_standard_folder_cannot_be_added_as_a_user_folder() {
        // ⛔ It would double every plugin in the results, and the row the user
        // could remove is not the one doing it.
        let standard = default_folders()
            .first()
            .map(|folder| folder.path.clone())
            .expect("this platform has defaults");
        let mut paths = ScanPaths::default();
        let error = paths.add(Path::new(&standard)).expect_err("refused");
        assert!(matches!(error, PathError::AlreadyStandard(_)), "{error}");
    }

    #[test]
    fn a_standard_folder_is_switched_off_and_stays_in_the_list() {
        let standard = default_folders()
            .first()
            .map(|folder| folder.path.clone())
            .expect("this platform has defaults");
        let mut paths = ScanPaths::default();
        assert!(paths.set_enabled(&standard, false));

        let folders = paths.folders();
        let row = folders
            .iter()
            .find(|folder| folder.path == standard)
            .expect("still listed");
        assert!(!row.enabled, "off");
        assert_eq!(
            row.source,
            FolderSource::Standard,
            "and still shown as the standard's own"
        );
        assert!(!paths
            .to_scan()
            .iter()
            .any(|path| path.display().to_string() == standard));
    }

    #[test]
    fn a_standard_folder_cannot_be_removed_only_disabled() {
        let standard = default_folders()
            .first()
            .map(|folder| folder.path.clone())
            .expect("this platform has defaults");
        let mut paths = ScanPaths::default();
        assert!(
            !paths.remove(&standard),
            "removing a standard row does nothing"
        );
        assert!(
            paths.folders().iter().any(|folder| folder.path == standard),
            "and it is still there"
        );
    }

    #[test]
    fn a_user_folder_is_removed_and_the_limit_frees_up() {
        let mut paths = ScanPaths::default();
        for index in 0..MAX_USER_FOLDERS {
            paths
                .add(Path::new(&format!("/plugins/folder-{index}")))
                .expect("under the limit");
        }
        assert!(paths.remove("/plugins/folder-2"));
        paths.add(Path::new("/plugins/room")).expect("room again");
        assert_eq!(paths.user.len(), MAX_USER_FOLDERS);
    }

    #[test]
    fn a_folder_that_is_not_there_is_shown_as_missing_and_kept() {
        // ⛔ An external drive unplugged today is plugged in tomorrow.
        let mut paths = ScanPaths::default();
        let gone = std::env::temp_dir().join("wavelyne-no-such-plugin-folder");
        let _ = std::fs::remove_dir_all(&gone);
        paths.add(&gone).expect("added");

        let folders = paths.folders();
        let row = folders
            .iter()
            .find(|folder| folder.source == FolderSource::User)
            .expect("still listed");
        assert!(row.missing, "shown as missing");
        assert!(
            !paths.to_scan().contains(&gone),
            "and not walked while it is gone"
        );
        assert_eq!(paths.user.len(), 1, "but never removed");
    }

    #[test]
    fn a_folder_that_is_there_is_not_missing_and_is_walked() {
        let mut paths = ScanPaths::default();
        let real = std::env::temp_dir().join("wavelyne-real-plugin-folder");
        std::fs::create_dir_all(&real).expect("makes it");
        paths.add(&real).expect("added");
        assert!(paths.to_scan().contains(&real));
        let _ = std::fs::remove_dir_all(&real);
    }

    #[test]
    fn preferences_carry_the_exceptions_rather_than_a_copy_of_the_standard_list() {
        // ⚠ A preferences file holding a copy of the standard folders would pin
        // one machine's answer into a document that outlives the machine.
        let mut paths = ScanPaths::default();
        let standard = default_folders()
            .first()
            .map(|folder| folder.path.clone())
            .expect("this platform has defaults");
        paths.set_enabled(&standard, false);
        paths.add(Path::new("/plugins/mine")).expect("added");

        let json = serde_json::to_string(&paths).expect("serialises");
        assert!(json.contains("disabledStandard"), "{json}");
        let back: ScanPaths = serde_json::from_str(&json).expect("round trips");
        assert_eq!(back, paths);
        assert_eq!(back.disabled_standard.len(), 1);
        assert_eq!(back.user.len(), 1);
    }
}
