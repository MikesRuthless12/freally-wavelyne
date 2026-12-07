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

/// ⛔ **One chunk of a file this build opened and does not rewrite** — CRPA20.
///
/// ⚠ Held byte for byte: its kind may be one a newer Wavelyne invented, and
/// this build cannot say what is inside it — only that FR-010 says it survives
/// a save.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptChunk {
    /// What the file said it holds.
    pub kind: ChunkKind,
    /// Which one of its kind.
    pub id: u32,
    /// Its bytes, exactly as read.
    pub payload: Vec<u8>,
}

/// Lays a project out as the bytes of a `.wavelyne` file.
///
/// ⚠ With no chunk carried over — see [`to_bytes_keeping`] for a save of a file
/// that was opened.
#[must_use]
pub fn to_bytes(
    project: &Project,
    unknown_keys: &serde_json::Map<String, serde_json::Value>,
) -> Vec<u8> {
    to_bytes_keeping(project, unknown_keys, &[])
}

/// ⛔⛔ **A SAVE THAT KEEPS WHAT IT DID NOT WRITE** — CRPA20, RC review of
/// 2026-09-24.
///
/// ▶ A save wrote the manifest and nothing else, so every other chunk the file
/// held when it was opened — one a newer Wavelyne wrote, above all — was gone
/// after one save here, though [`ChunkKind::Unknown`] promised it would
/// round-trip. ⚠ `kept` is [`Opened::chunks`], handed back unchanged, and it is
/// written after the manifest in the order it was read. A kept MANIFEST is
/// never written: the project is, and a second one would be a second answer to
/// what the file holds.
#[must_use]
pub fn to_bytes_keeping(
    project: &Project,
    unknown_keys: &serde_json::Map<String, serde_json::Value>,
    kept: &[KeptChunk],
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
    for chunk in kept
        .iter()
        .filter(|chunk| chunk.kind != ChunkKind::Manifest)
    {
        writer.push(chunk.kind, chunk.id, chunk.payload.clone());
    }
    writer.finish()
}

/// Reads a `.wavelyne` file.
///
/// ⛔ **Errors, never panics, never aborts** — whatever the bytes are.
pub fn from_bytes(bytes: &[u8]) -> Result<Opened, FileError> {
    let (directory, payload) = manifest_chunk(bytes)?;
    let mut opened = manifest::read(payload)?;
    opened.chunks = kept_chunks(&directory, bytes);
    // ⛔ S1, item 3: a battle belongs to a room, never to a file — see
    // `Project::without_battle`. ⚠ A file this RC saved mid-battle held one.
    opened.project = opened.project.without_battle();
    Ok(opened)
}

/// ⛔ Every chunk but the manifest, copied out — CRPA20.
///
/// ⚠ Each copy is sized from a slice `Directory::parse` has already proven to be
/// inside the file, never from a length the file merely claims — the rule
/// [`chunk`] exists for.
fn kept_chunks(directory: &Directory, bytes: &[u8]) -> Vec<KeptChunk> {
    directory
        .entries
        .iter()
        .filter(|entry| entry.kind != ChunkKind::Manifest)
        .filter_map(|entry| {
            directory.payload(bytes, entry).map(|payload| KeptChunk {
                kind: entry.kind,
                id: entry.id,
                payload: payload.to_vec(),
            })
        })
        .collect()
}

/// The manifest chunk's bytes, with the container proven sound around them.
///
/// ⛔ **One route, so a bounds fix cannot reach one door and miss the other.**
/// The two public readers used to be three identical lines each, differing in
/// the final token, and only one of them was covered by the fuzz tests.
///
/// ⚠ With the directory it was found through, so the other chunks can be kept
/// (CRPA20) without parsing the directory twice.
fn manifest_chunk(bytes: &[u8]) -> Result<(Directory, &[u8]), FileError> {
    let directory = Directory::parse(bytes)?;
    let entry = *directory.manifest_entry()?;
    let payload = directory
        .payload(bytes, &entry)
        .ok_or(FileError::ManifestUnreachable)?;
    Ok((directory, payload))
}

/// Reads a `.wavelyne` file that a newer Wavelyne wrote, as far as it can.
///
/// ⚠ Only after [`from_bytes`] has refused it and the producer has been told
/// why. The result is [`Openness::ReadOnly`] and must never be saved over.
pub fn from_bytes_read_only(bytes: &[u8]) -> Result<Opened, FileError> {
    let (directory, payload) = manifest_chunk(bytes)?;
    let mut opened = manifest::read_read_only(payload)?;
    opened.chunks = kept_chunks(&directory, bytes);
    // ⛔ S1, item 3 — as `from_bytes`.
    opened.project = opened.project.without_battle();
    Ok(opened)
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

    /// ⛔⛔ **A CHUNK THIS BUILD DID NOT WRITE SURVIVES A SAVE** — CRPA20.
    ///
    /// ▶ `ChunkKind::Unknown` promised a kind a newer Wavelyne invented would
    /// *"round-trip through a save rather than vanishing"* (FR-010), and a save
    /// wrote the manifest alone: one save here and it was gone.
    #[test]
    fn a_chunk_this_build_did_not_write_survives_a_save() {
        let project = a_session();
        let mut writer = Writer::new();
        writer.push(
            ChunkKind::Manifest,
            0,
            manifest::write(&project, &serde_json::Map::new()),
        );
        writer.push(ChunkKind::Unknown(4242), 7, vec![1, 2, 3, 4]);
        writer.push(ChunkKind::Audio, 3, vec![9; 16]);
        let bytes = writer.finish();

        let opened = from_bytes(&bytes).unwrap();
        let saved = to_bytes_keeping(&opened.project, &opened.unknown_keys, &opened.chunks);

        let directory = Directory::parse(&saved).unwrap();
        let Some(unknown) = directory
            .entries
            .iter()
            .find(|entry| entry.kind == ChunkKind::Unknown(4242))
        else {
            panic!("⛔⛔ a chunk a newer Wavelyne wrote did not survive one save here");
        };
        assert_eq!(unknown.id, 7);
        assert_eq!(
            directory.payload(&saved, unknown),
            Some(&[1_u8, 2, 3, 4][..])
        );
        let Some(audio) = directory
            .entries
            .iter()
            .find(|entry| entry.kind == ChunkKind::Audio)
        else {
            panic!("⛔ an embedded take's samples did not survive the save");
        };
        assert_eq!(directory.payload(&saved, audio), Some(&[9_u8; 16][..]));
        // ⚠ Exactly one manifest, and it is still the project.
        assert_eq!(
            directory
                .entries
                .iter()
                .filter(|entry| entry.kind == ChunkKind::Manifest)
                .count(),
            1
        );
        assert_eq!(from_bytes(&saved).unwrap().project, project);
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
