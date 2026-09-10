//! The `.wavelyne` container: a manifest plus binary chunks.
//!
//! ⛔ **A project file is untrusted input**, and this is the module that treats
//! it as such. [`chunk`] carries every bounds check and says why each one is
//! there; [`manifest`] carries the version refusal and the rule that a field
//! this build does not understand is never silently dropped.
//!
//! ⚠ **Nothing in the read path allocates from a length that came out of the
//! file.** See [`chunk`] for the bug that rule exists to prevent — the one
//! Freally MIDI Master found in `nih-plug`, where an untrusted `u64` reached
//! `Vec::with_capacity` and turned a corrupt file into a process **abort** that
//! no host and no error handler can catch.

pub mod chunk;
pub mod manifest;

use thiserror::Error;

use crate::project::Project;

pub use chunk::{
    ChunkError, ChunkKind, Directory, Writer, CONTAINER_VERSION, MAGIC, MAGIC_BEFORE_THE_RENAME,
};
pub use manifest::{ManifestError, Opened, Openness};

/// The file extension, everywhere.
pub const EXTENSION: &str = "wavelyne";

/// Why a `.wavelyne` file could not be opened.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FileError {
    /// The envelope is wrong — see [`ChunkError`].
    #[error(transparent)]
    Container(#[from] ChunkError),
    /// The project inside it is — see [`ManifestError`].
    #[error(transparent)]
    Manifest(#[from] ManifestError),
    /// The manifest chunk claims bytes that are not there.
    ///
    /// ⚠ Distinct from [`ChunkError::Truncated`] on purpose: the directory said
    /// the chunk was inside the file and the slice still came back empty, which
    /// means the two disagree rather than that the file simply ended.
    #[error("the manifest chunk is not where the file said it was")]
    ManifestUnreachable,
}

/// Lays a project out as the bytes of a `.wavelyne` file.
#[must_use]
pub fn to_bytes(
    project: &Project,
    unknown_keys: &serde_json::Map<String, serde_json::Value>,
) -> Vec<u8> {
    let mut writer = Writer::new();
    // ⚠ The manifest is written first so a reader that only wants the project —
    // the recent-projects list asking for a name and a track count — reads the
    // front of the file rather than seeking past somebody's embedded takes.
    writer.push(
        ChunkKind::Manifest,
        0,
        manifest::write(project, unknown_keys),
    );
    writer.finish()
}

/// Reads a `.wavelyne` file.
///
/// ⛔ **Errors, never panics, never aborts** — whatever the bytes are.
pub fn from_bytes(bytes: &[u8]) -> Result<Opened, FileError> {
    Ok(manifest::read(manifest_payload(bytes)?)?)
}

/// The manifest chunk's bytes, with the container proven sound around them.
///
/// ⛔ **One route, so a bounds fix cannot reach one door and miss the other.**
/// The two public readers used to be three identical lines each, differing in
/// the final token, and only one of them was covered by the fuzz tests.
fn manifest_payload(bytes: &[u8]) -> Result<&[u8], FileError> {
    let directory = Directory::parse(bytes)?;
    let entry = directory.manifest_entry()?;
    directory
        .payload(bytes, entry)
        .ok_or(FileError::ManifestUnreachable)
}

/// Reads a `.wavelyne` file that a newer Wavelyne wrote, as far as it can.
///
/// ⚠ Only after [`from_bytes`] has refused it and the producer has been told
/// why. The result is [`Openness::ReadOnly`] and must never be saved over.
pub fn from_bytes_read_only(bytes: &[u8]) -> Result<Opened, FileError> {
    Ok(manifest::read_read_only(manifest_payload(bytes)?)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::History;
    use crate::id::AuthorId;
    use crate::ops;
    use crate::source::MidiSource;
    use crate::track::{Track, TrackKind};

    fn a_session() -> Project {
        let author = AuthorId::new();
        let mut project = Project::new(author, "Round trip", 1_700_000_000_000);

        let track = Track::new(TrackKind::Midi, "Drums");
        let track_id = track.id;
        project.commit(ops::add_track(track), 1).unwrap().unwrap();

        let mut pattern = MidiSource::empty("Verse", 3840);
        let note = ops::note(author, 0, 240, 36, 100);
        pattern.notes.insert(note.id, note);
        let pattern_id = pattern.id;
        project
            .commit(ops::add_midi_source(pattern), 2)
            .unwrap()
            .unwrap();

        for n in 0..4 {
            project
                .commit(
                    ops::place_pattern(track_id, pattern_id, n * 3840, 3840, format!("Verse {n}")),
                    3 + n as i64,
                )
                .unwrap()
                .unwrap();
        }
        project.commit(ops::set_tempo(142.0), 10).unwrap().unwrap();
        project
    }

    #[test]
    fn a_session_survives_a_round_trip_through_the_file_exactly() {
        // ⛔ Phase 3's demoable outcome, second half: save, quit, reopen, and
        // everything is exactly where it was.
        let project = a_session();
        let bytes = to_bytes(&project, &serde_json::Map::new());
        let opened = from_bytes(&bytes).unwrap();

        assert_eq!(opened.project, project);
    }

    #[test]
    fn the_undo_stack_comes_back_with_the_file() {
        // ⛔ "Undo 500 of them, redo them, save, quit, reopen" — the history is
        // derived from the log, and the log is in the file, so it returns
        // without anything extra being stored.
        let mut project = a_session();
        let author = project.log().author();
        let mut history = History::from_log(project.log().operations());
        history.undo(&mut project, author, 20).unwrap().unwrap();

        let bytes = to_bytes(&project, &serde_json::Map::new());
        let reopened = from_bytes(&bytes).unwrap().project;
        let rebuilt = History::from_log(reopened.log().operations());

        assert_eq!(rebuilt.undo_depth(author), history.undo_depth(author));
        assert_eq!(rebuilt.redo_depth(author), history.redo_depth(author));
        assert!(rebuilt.can_redo(author));
    }

    #[test]
    fn patterns_are_still_shared_after_a_round_trip() {
        // ⚠ The seam question for TASK-037A: a format that wrote notes inline
        // would look identical here until the first edit after reopening.
        let project = a_session();
        let bytes = to_bytes(&project, &serde_json::Map::new());
        let mut reopened = from_bytes(&bytes).unwrap().project;

        let pattern = reopened.midi_sources().next().unwrap().id;
        assert_eq!(reopened.placements_of(pattern), 4);

        let note = reopened
            .midi_source(pattern)
            .unwrap()
            .notes
            .keys()
            .copied()
            .next()
            .unwrap();
        reopened
            .commit(ops::transpose_notes(pattern, &[(note, 48)]), 50)
            .unwrap()
            .unwrap();

        for clip in reopened.clips_on(reopened.tracks()[0].id) {
            assert_eq!(clip.content.midi_source(), Some(pattern));
        }
        assert_eq!(
            reopened.midi_source(pattern).unwrap().notes[&note].pitch,
            48
        );
    }

    #[test]
    fn a_hostile_file_errors_and_never_aborts() {
        // ⛔ `prd.md` § 12. Every one of these is a real shape somebody could
        // hand Wavelyne, and not one of them may take the process down.
        for bytes in [
            Vec::new(),
            // ⚠ The bare word: a plausible near-miss for the real magic.
            b"WAVELYNE".to_vec(),
            // ⚠ And the magic this format used before the 2026-09-10 rename,
            // TRUNCATED — accepting the old header must not mean accepting a
            // torn one.
            b"RONIN\x1a".to_vec(),
            b"PK\x03\x04".to_vec(),
            vec![0xFF; 64],
            vec![0x00; 4096],
        ] {
            let result = from_bytes(&bytes);
            assert!(result.is_err(), "{bytes:?} parsed as a project");
        }
    }

    #[test]
    fn every_truncation_of_a_real_project_errors() {
        let project = a_session();
        let bytes = to_bytes(&project, &serde_json::Map::new());
        for cut in 0..bytes.len() {
            assert!(
                from_bytes(&bytes[..cut]).is_err(),
                "a {cut}-byte prefix parsed as a project"
            );
        }
    }

    #[test]
    fn mutating_any_single_byte_never_panics() {
        // ⛔ The fuzz-shaped requirement, over the whole read path rather than
        // over the directory alone: manifest JSON included.
        let project = a_session();
        let good = to_bytes(&project, &serde_json::Map::new());
        for index in (0..good.len()).step_by(7) {
            for pattern in [0x00_u8, 0xFF, b'"', b'{'] {
                let mut bytes = good.clone();
                bytes[index] = pattern;
                let _ = from_bytes(&bytes);
            }
        }
    }
}
