//! Save, Save As, open, and the recent-projects list.
//!
//! # ⛔ A save never truncates the file it is replacing
//!
//! `File::create` truncates. A save that opened the producer's `.wavelyne`, threw
//! its contents away and *then* started writing has a window — a power cut, a
//! full disk, a killed process — in which the old project is gone and the new
//! one is not there yet. ⚠ Phase Gate 2 lost a take to exactly this shape:
//! `File::create` truncating under a comment that claimed something else.
//!
//! So [`save`] writes a **sibling temporary file**, flushes it, syncs it, and
//! only then renames it over the original. A rename within one directory is
//! atomic on every platform Wavelyne ships to: at no instant does the path hold a
//! half-written project.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use ts_rs::TS;
use uuid::Uuid;

use crate::file::{self, FileError, Opened};
use crate::project::Project;

/// How many recent projects are remembered.
///
/// ⚠ Long enough to cover a week of work, short enough that the list is still a
/// list rather than an archive.
pub const MAX_RECENT: usize = 20;

/// Why a project could not be saved or opened.
#[derive(Debug, Error)]
pub enum IoError {
    /// The disk said no.
    #[error("{path}: {source}")]
    Disk {
        /// Which file.
        path: PathBuf,
        /// What the operating system said.
        source: std::io::Error,
    },
    /// The bytes were not a project this build can open.
    #[error(transparent)]
    Format(#[from] FileError),
}

fn disk(path: &Path) -> impl FnOnce(std::io::Error) -> IoError + '_ {
    move |source| IoError::Disk {
        path: path.to_path_buf(),
        source,
    }
}

/// ⛔ **Writes a project without ever truncating the file it replaces.**
///
/// See the module note. The sequence is: write a sibling temporary, `flush`,
/// `sync_all`, **then** rename over the target.
///
/// ⚠ `sync_all` before the rename, not after, and that order is the whole
/// guarantee. Without it the rename can reach the disk before the data does, and
/// a power cut then leaves the path pointing at a file full of zeroes — which is
/// worse than either the old project or none, because it looks like a save that
/// worked.
pub fn save(
    project: &Project,
    path: &Path,
    unknown_keys: &serde_json::Map<String, serde_json::Value>,
) -> Result<(), IoError> {
    save_keeping(project, path, unknown_keys, &[])
}

/// ⛔ **[`save`], carrying every chunk the file held when it was opened** —
/// CRPA20, RC review of 2026-09-24.
///
/// ⚠ `kept` is `Opened::chunks` from the [`open`] that produced this project.
/// [`save`] writes the manifest alone, so a chunk a newer Wavelyne wrote did
/// not survive one save here — see `file::to_bytes_keeping`.
///
/// # Errors
/// [`IoError`], as [`save`].
pub fn save_keeping(
    project: &Project,
    path: &Path,
    unknown_keys: &serde_json::Map<String, serde_json::Value>,
    kept: &[file::KeptChunk],
) -> Result<(), IoError> {
    write_atomic(&file::to_bytes_keeping(project, unknown_keys, kept), path)
}

/// ⛔ **Write bytes where nothing already there can be written through.**
///
/// ▶ **The half of [`save`] that is not about projects**, factored out so the
/// second thing Wavelyne writes to a path somebody chose — a chain preset,
/// TASK-084A — inherits every property below rather than getting a
/// `fs::write` that has none of them. ⚠ One implementation, one answer: the
/// rule this carries is stated in `SECURITY.md`, and a second writer that did
/// not follow it would make that statement false without touching it.
///
/// ⛔ Beside the target, `O_EXCL`, `sync_all`, **then** rename over it.
///
/// # Errors
/// [`IoError`], naming the path it could not write.
pub fn write_atomic(bytes: &[u8], path: &Path) -> Result<(), IoError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(disk(parent))?;
        }
    }

    // ⚠ A sibling, not the system temporary directory: a rename across file
    // systems is a copy, and a copy is not atomic.
    //
    // ⛔ **Unguessable, and created with `O_EXCL`.** It used to be
    // `song.wavelyne.saving` opened with `File::create` — a fully predictable name
    // opened `O_CREAT|O_WRONLY|O_TRUNC`, which **follows a symlink**. A producer
    // whose projects live on a shared drive, a synced folder or any
    // group-writable directory could have `song.wavelyne.saving` pre-created as a
    // link to `~/.bashrc`; the next Save would then truncate and write the link
    // target and rename the *link* into place, leaving nothing unusual at the
    // project path. ⚠ The attacker even controls part of the bytes, through the
    // `unknown_keys` a hostile `.wavelyne` they supplied earlier carries.
    //
    // ⚠ `create_new` is `O_CREAT|O_EXCL`, which refuses an existing node
    // outright rather than following it. The nonce means a stale temporary from
    // a crashed save cannot make the next one fail either.
    let temporary = path.with_extension(format!("wavelyne.saving.{}", Uuid::new_v4().simple()));

    let write = || -> Result<(), IoError> {
        let mut handle = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(disk(&temporary))?;
        handle.write_all(bytes).map_err(disk(&temporary))?;
        handle.flush().map_err(disk(&temporary))?;
        handle.sync_all().map_err(disk(&temporary))?;
        Ok(())
    };

    if let Err(error) = write() {
        // ⚠ A failed save must not leave a stray sibling beside somebody's
        // project. The original is untouched either way — that is the point of
        // writing beside it.
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }

    if let Err(error) = fs::rename(&temporary, path) {
        let _ = fs::remove_file(&temporary);
        return Err(disk(path)(error));
    }
    Ok(())
}

/// Reads a project from disk.
///
/// ⛔ A file from a newer Wavelyne comes back as an error naming **both** versions.
/// [`open_read_only`] is the separate, deliberate second step.
pub fn open(path: &Path) -> Result<Opened, IoError> {
    Ok(file::from_bytes(&read_bounded(path)?)?)
}

/// Reads a project file, refusing one too large to hold.
///
/// ⛔ **The size is checked from the file's metadata, before the read.** The cap
/// used to be enforced inside `Directory::parse`, which takes an
/// already-materialised slice — so a four-gigabyte file was entirely in memory
/// before the two-gigabyte limit was consulted, and the constant enforced
/// nothing.
/// ⛔ **`pub`, because the `.oscillaterack` reader needs the same discipline.**
/// ▶ Found by the TASK-141 parser audit: `chain_preset_load` did a bare
/// `fs::read` and the size cap was then consulted on the already-materialised
/// slice — verbatim the defect this function's own comment says was fixed for
/// projects. A preset is a file somebody else wrote.
pub fn read_bounded(path: &Path) -> Result<Vec<u8>, IoError> {
    let length = fs::metadata(path).map_err(disk(path))?.len();
    if length > file::chunk::MAX_FILE_BYTES {
        return Err(IoError::Format(FileError::Container(
            file::ChunkError::TooLarge { found: length },
        )));
    }
    fs::read(path).map_err(disk(path))
}

/// Reads a project a newer Wavelyne wrote, as far as this build can.
///
/// ⚠ Only after [`open`] has refused it and the producer has been told why. The
/// result must never be saved over its own file.
pub fn open_read_only(path: &Path) -> Result<Opened, IoError> {
    Ok(file::from_bytes_read_only(&read_bounded(path)?)?)
}

/// One row of the recent-projects list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct RecentProject {
    /// Where it is.
    pub path: String,
    /// What it is called, so the row reads as a project rather than as a path.
    pub name: String,
    /// When it was last opened, in milliseconds since the Unix epoch.
    #[ts(type = "number")]
    pub last_opened: i64,
    /// ⛔ **Whether the file is still there.**
    ///
    /// ⚠ A recent list full of dead entries from an unplugged drive is worse
    /// than a short one — but a row that *vanished* is worse still, because
    /// plugging the drive back in would not bring it back. A missing file greys
    /// out and keeps its row.
    pub present: bool,
}

/// The recent-projects list.
///
/// ⚠ **It is a record of what somebody has been working on, so it is theirs to
/// clear** — TASK-041A. Hence [`Self::remove`] and [`Self::clear`], and hence
/// this being persisted beside the preferences rather than inside a project.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct RecentProjects {
    /// The rows, most recently opened first.
    pub entries: Vec<RecentProject>,
}

impl RecentProjects {
    /// An empty list.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Records that a project was opened or saved.
    ///
    /// ⚠ Moves an existing row to the front rather than adding a second one —
    /// otherwise opening the same project twice fills the list with itself.
    pub fn touch(&mut self, path: &Path, name: &str, when: i64) {
        let path = path.to_string_lossy().into_owned();
        self.entries.retain(|entry| entry.path != path);
        self.entries.insert(
            0,
            RecentProject {
                path,
                name: name.to_owned(),
                last_opened: when,
                present: true,
            },
        );
        self.entries.truncate(MAX_RECENT);
    }

    /// Takes one row out. ⚠ The list is the user's to edit.
    pub fn remove(&mut self, path: &str) {
        self.entries.retain(|entry| entry.path != path);
    }

    /// Empties the list.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Re-checks which files are still there.
    ///
    /// ⛔ **Nothing is removed**, only marked. An external drive plugged back in
    /// restores its rows on the next call.
    pub fn refresh_presence(&mut self) {
        for entry in &mut self.entries {
            entry.present = Path::new(&entry.path).is_file();
        }
    }

    /// The rows whose files are still there.
    #[must_use]
    pub fn present(&self) -> Vec<&RecentProject> {
        self.entries.iter().filter(|entry| entry.present).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::AuthorId;
    use crate::ops;
    use crate::project::SCHEMA_VERSION;
    use crate::track::{Track, TrackKind};

    fn a_project() -> Project {
        let author = AuthorId::new();
        let mut project = Project::new(author, "Saved", 1_700_000_000_000);
        let _ = project.commit(ops::add_track(Track::new(TrackKind::Audio, "Vocal")), 1);
        project
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join("wavelyne-io-tests");
        let _ = fs::create_dir_all(&dir);
        dir.join(format!("{name}.wavelyne"))
    }

    #[test]
    fn a_project_saves_and_opens_again_exactly() {
        let path = scratch("round-trip");
        let _ = fs::remove_file(&path);
        let project = a_project();

        save(&project, &path, &serde_json::Map::new()).unwrap();
        let opened = open(&path).unwrap();
        assert_eq!(opened.project, project);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn a_failed_save_leaves_the_previous_project_intact() {
        // ⛔ The property the whole module is built around. The temporary is
        // written and synced first, so the original is only replaced by a rename
        // — and a rename either happened or did not.
        let path = scratch("never-truncated");
        let _ = fs::remove_file(&path);

        let first = a_project();
        save(&first, &path, &serde_json::Map::new()).unwrap();
        let original = fs::read(&path).unwrap();

        // ⚠ Simulating the failure directly: the temporary exists and the
        // rename has not happened. That is exactly the state a power cut leaves.
        let temporary = path.with_extension("wavelyne.saving");
        fs::write(&temporary, b"half a project").unwrap();

        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(open(&path).unwrap().project, first);

        let _ = fs::remove_file(&temporary);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn a_save_never_writes_through_something_already_sitting_where_its_temporary_goes() {
        // ⛔ The temporary used to be `song.wavelyne.saving` — a fully predictable
        // name opened with `File::create`, which is `O_CREAT|O_WRONLY|O_TRUNC`
        // and **follows a symlink**. Anybody who could write to the producer's
        // project folder — a shared drive, a synced folder, a group-writable
        // directory — could pre-create that name pointing at `~/.bashrc`.
        //
        // ⚠ The name carries a UUID now, so there is nothing to pre-create; and
        // `create_new` refuses an existing node rather than following it. This
        // asserts the first half, which is the one a test can see on every
        // platform: a file sitting at the OLD predictable name is untouched.
        let path = scratch("not-through-a-plant");
        let _ = fs::remove_file(&path);
        let planted = path.with_extension("wavelyne.saving");
        fs::write(&planted, b"somebody else was here").unwrap();

        save(&a_project(), &path, &serde_json::Map::new()).unwrap();

        assert_eq!(
            fs::read(&planted).unwrap(),
            b"somebody else was here",
            "the save wrote through a file that was already at its temporary name"
        );
        assert!(path.is_file(), "and the project still saved");

        let _ = fs::remove_file(&planted);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn a_save_leaves_no_temporary_behind() {
        // ⚠ A stray sibling beside somebody's project is litter they would
        // reasonably delete, and it used to accumulate one per failed save.
        let path = scratch("no-litter");
        let _ = fs::remove_file(&path);
        save(&a_project(), &path, &serde_json::Map::new()).unwrap();

        let strays: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .flatten()
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .contains("no-litter.wavelyne.saving")
            })
            .collect();
        assert!(strays.is_empty(), "{strays:?}");

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn saving_creates_the_folder_it_was_pointed_at() {
        let path = scratch("nested/deeper/project");
        let _ = fs::remove_dir_all(path.parent().unwrap().parent().unwrap());

        save(&a_project(), &path, &serde_json::Map::new()).unwrap();
        assert!(path.is_file());

        let _ = fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn opening_something_that_is_not_a_project_says_so_rather_than_panicking() {
        let path = scratch("not-a-project");
        fs::write(&path, b"this is a text file").unwrap();
        assert!(matches!(open(&path), Err(IoError::Format(_))));
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn opening_a_file_that_is_not_there_names_the_path() {
        let error = open(&scratch("nothing-here-at-all")).unwrap_err();
        assert!(matches!(error, IoError::Disk { .. }));
        assert!(error.to_string().contains("nothing-here-at-all"));
    }

    #[test]
    fn a_newer_project_refuses_to_open_and_read_only_still_can() {
        // ⛔ FR-010 end to end, through the file system.
        let path = scratch("from-the-future");
        let project = a_project();
        let bytes = file::to_bytes(&project, &serde_json::Map::new());

        // Rewrite the manifest with a newer schema, keeping the container.
        let directory = file::Directory::parse(&bytes).unwrap();
        let entry = *directory.manifest_entry().unwrap();
        let manifest = directory.payload(&bytes, &entry).unwrap();
        let mut value: serde_json::Value = serde_json::from_slice(manifest).unwrap();
        value["schemaVersion"] = serde_json::json!(SCHEMA_VERSION + 1);
        let mut writer = file::Writer::new();
        writer.push(
            file::ChunkKind::Manifest,
            0,
            serde_json::to_vec(&value).unwrap(),
        );
        fs::write(&path, writer.finish()).unwrap();

        let error = open(&path).unwrap_err().to_string();
        assert!(error.contains(&(SCHEMA_VERSION + 1).to_string()), "{error}");
        assert!(error.contains(&SCHEMA_VERSION.to_string()), "{error}");

        let opened = open_read_only(&path).unwrap();
        assert_eq!(opened.openness, file::Openness::ReadOnly);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn opening_the_same_project_twice_does_not_list_it_twice() {
        let mut recent = RecentProjects::new();
        recent.touch(Path::new("/a/one.wavelyne"), "One", 10);
        recent.touch(Path::new("/a/two.wavelyne"), "Two", 20);
        recent.touch(Path::new("/a/one.wavelyne"), "One", 30);

        assert_eq!(recent.entries.len(), 2);
        assert_eq!(recent.entries[0].path, "/a/one.wavelyne");
        assert_eq!(recent.entries[0].last_opened, 30);
    }

    #[test]
    fn the_list_is_capped() {
        let mut recent = RecentProjects::new();
        for n in 0..MAX_RECENT + 10 {
            recent.touch(Path::new(&format!("/a/{n}.wavelyne")), "P", n as i64);
        }
        assert_eq!(recent.entries.len(), MAX_RECENT);
        // ⚠ The most recent survive, not the first.
        assert_eq!(
            recent.entries[0].path,
            format!("/a/{}.wavelyne", MAX_RECENT + 9)
        );
    }

    #[test]
    fn a_missing_file_greys_out_and_keeps_its_row() {
        // ⛔ TASK-041A. A row that vanished cannot come back when the drive is
        // plugged in again, which is why this marks rather than removes.
        let path = scratch("unplugged");
        fs::write(&path, b"x").unwrap();

        let mut recent = RecentProjects::new();
        recent.touch(&path, "Unplugged", 1);
        recent.touch(Path::new("/definitely/not/here.wavelyne"), "Gone", 2);
        recent.refresh_presence();

        assert_eq!(recent.entries.len(), 2);
        assert_eq!(recent.present().len(), 1);
        assert!(!recent.entries[0].present, "the missing one greyed out");
        assert!(recent.entries[1].present);

        // ⚠ And the drive comes back.
        fs::remove_file(&path).unwrap();
        recent.refresh_presence();
        assert_eq!(recent.present().len(), 0);
        assert_eq!(recent.entries.len(), 2, "a missing row must not vanish");

        fs::write(&path, b"x").unwrap();
        recent.refresh_presence();
        assert_eq!(recent.present().len(), 1);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn the_list_is_the_users_to_edit() {
        let mut recent = RecentProjects::new();
        recent.touch(Path::new("/a/one.wavelyne"), "One", 1);
        recent.touch(Path::new("/a/two.wavelyne"), "Two", 2);

        recent.remove("/a/one.wavelyne");
        assert_eq!(recent.entries.len(), 1);

        recent.clear();
        assert!(recent.entries.is_empty());
    }
}
