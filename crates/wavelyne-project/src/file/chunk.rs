//! The chunk directory — ⛔ **and every bounds check in the format.**
//!
//! # The bug this file exists to not reproduce
//!
//! ⛔ Freally MIDI Master found exactly this in `nih-plug`: an untrusted `u64`
//! read from a file and handed to `Vec::with_capacity`, so a corrupt or hostile
//! file decoding to a ~1 exabyte allocation. Rust turns that into an **abort** —
//! not a panic, not an error, an abort — and **no host and no error handler can
//! catch it**. A DAW that aborts has taken the producer's unsaved session with
//! it.
//!
//! ⛔ **So nothing here ever allocates from a length that came out of a file.**
//! [`Directory::parse`] takes a `&[u8]` and hands back **slices into it**. There
//! is no `with_capacity` anywhere in the read path, which makes the rule
//! structural rather than a check somebody has to remember at each new call
//! site. The directory's own `Vec` is the one exception and it is bounded by
//! [`MAX_CHUNKS`] **before** the reserve happens.
//!
//! ⚠ A hostile input must **error**. It must never abort, and it must never
//! panic — so every read is a checked slice and every arithmetic is
//! `checked_add`.

use serde::{Deserialize, Serialize};
use thiserror::Error;
use ts_rs::TS;

/// What every `.wavelyne` file starts with.
///
/// ⚠ `0x1A` is the DOS end-of-file byte and `0x0A`/`0x0D` are the two newline
/// characters, in that order, on purpose: it is the PNG trick. A transfer that
/// mangled line endings, or a text editor that "helpfully" saved the file, shows
/// up as a magic mismatch here rather than as a mystery further in.
pub const MAGIC: &[u8; 8] = b"OSCIL\x1a\x0a\x0d";

/// ⛔⛔ **WHAT THE FILES WRITTEN BEFORE THE RENAME START WITH.**
///
/// ▶ The product was **Freally Ronin** until 2026-09-10, and its magic said so.
/// ⚠ Changing the eight bytes without reading the old ones would make every
/// project saved before that day report *"this is not an Wavelyne project
/// file"* — and a rename that eats the owner's own sessions is not a rename.
///
/// ⚠ **Read-only, and deliberately.** Nothing writes it: a file opened and saved
/// comes back with the new magic, so the old form drains out of the world on its
/// own rather than being carried for ever.
///
/// ⛔ Five characters, because [`MAGIC`] is eight bytes and three of them are the
/// PNG-style newline trap — `OSCIL`, not `WAVELYNE`.
pub const MAGIC_BEFORE_THE_RENAME: &[u8; 8] = b"RONIN\x1a\x0a\x0d";

/// The container layout this build reads and writes.
///
/// ⚠ Separate from `SCHEMA_VERSION`. This is the *envelope* — magic, directory,
/// chunk offsets — and the schema is what the manifest inside it means. A change
/// to the project model bumps one; a change to how chunks are laid out bumps the
/// other, and conflating them means every model change breaks every reader.
pub const CONTAINER_VERSION: u32 = 1;

/// The most chunks a file may declare.
///
/// ⛔ **Checked before the directory is reserved.** A file claiming four billion
/// chunks is 64 bytes of attacker input and, without this, 128 GB of
/// `Vec::reserve`. ⚠ Generous: a chunk is a manifest, a take, a peaks cache or a
/// plugin state blob, and a very large session has thousands, not millions.
pub const MAX_CHUNKS: u32 = 100_000;

/// The largest `.wavelyne` this build will read into memory.
///
/// ⚠ **A real limit, and it is temporary.** Phase 3 reads the whole file to
/// parse it; embedded audio streaming is a later task, and until it exists an
/// embedded-heavy project is bounded here rather than by the machine's RAM.
pub const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// How many bytes the fixed header takes.
const HEADER_LEN: usize = 8 + 4 + 4;
/// How many bytes one directory entry takes.
const ENTRY_LEN: usize = 4 + 4 + 8 + 8;

/// What a chunk holds.
///
/// ⛔ **An unknown kind is kept, not dropped.** FR-010 says a file written by
/// another Wavelyne never has fields silently discarded; the same applies to
/// chunks, so an unrecognised kind round-trips through a save rather than
/// vanishing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum ChunkKind {
    /// The project itself, as JSON. ⚠ Exactly one, and it must be first.
    Manifest,
    /// Samples for an embedded `AudioSource`.
    Audio,
    /// A drawn waveform.
    Peaks,
    /// A hosted plugin's own opaque state.
    PluginState,
    /// Something a newer Wavelyne wrote. ⚠ Carried through a save untouched.
    Unknown(u32),
}

impl ChunkKind {
    /// The number this kind is written as.
    #[must_use]
    pub const fn tag(self) -> u32 {
        match self {
            Self::Manifest => 1,
            Self::Audio => 2,
            Self::Peaks => 3,
            Self::PluginState => 4,
            Self::Unknown(tag) => tag,
        }
    }

    /// The kind a number means.
    #[must_use]
    pub const fn from_tag(tag: u32) -> Self {
        match tag {
            1 => Self::Manifest,
            2 => Self::Audio,
            3 => Self::Peaks,
            4 => Self::PluginState,
            other => Self::Unknown(other),
        }
    }
}

/// One entry in the chunk directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkEntry {
    /// What it holds.
    pub kind: ChunkKind,
    /// Which one of its kind — an `AudioSource` names its peaks chunk by this.
    pub id: u32,
    /// Where the payload starts, from the beginning of the file.
    pub offset: u64,
    /// How long the payload is.
    pub length: u64,
}

/// Why a `.wavelyne` file could not be read.
///
/// ⛔ **Every variant is an error with a reason.** None of them is a panic and
/// none of them is an abort — `prd.md` § 12: *"Corrupt/hostile project file:
/// bounds-checked before allocation; errors with a reason. Never aborts the
/// process."*
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ChunkError {
    /// It does not start with [`MAGIC`].
    #[error("this is not a Wavelyne project file")]
    NotWavelyne,
    /// The envelope is from a newer Wavelyne.
    #[error("this project file uses container format {found}, and this Wavelyne reads {ours}")]
    ContainerTooNew {
        /// What the file says.
        found: u32,
        /// What this build understands.
        ours: u32,
    },
    /// It ends before something it promised.
    #[error("the file ends before its {what} does — it is truncated or damaged")]
    Truncated {
        /// Which part ran out.
        what: &'static str,
    },
    /// It declares more chunks than the format allows.
    #[error("the file declares {found} chunks, and the limit is {MAX_CHUNKS}")]
    TooManyChunks {
        /// What the file says.
        found: u32,
    },
    /// A chunk points outside the file, or its span overflows.
    #[error("chunk {index} claims bytes {offset}..+{length}, which is not inside a {file_len}-byte file")]
    ChunkOutOfBounds {
        /// Which directory entry.
        index: usize,
        /// Where it said the payload was.
        offset: u64,
        /// How long it said the payload was.
        length: u64,
        /// How long the file actually is.
        file_len: u64,
    },
    /// Two chunks name the same bytes (Gemini's review, S-2).
    #[error("chunks {first} and {second} share bytes, which no Wavelyne writes")]
    ChunksOverlap {
        /// The chunk that starts first.
        first: usize,
        /// The chunk that starts inside it.
        second: usize,
    },
    /// The file is larger than this build will read.
    #[error("this project is {found} bytes, and the limit is {MAX_FILE_BYTES}")]
    TooLarge {
        /// How big it is.
        found: u64,
    },
    /// There is no manifest.
    #[error("the file has no manifest chunk, so there is no project in it")]
    NoManifest,
}

/// The chunk directory, parsed and every entry proven to be inside the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Directory {
    /// The container layout the file was written with.
    pub container_version: u32,
    /// The entries, in the order they were written.
    pub entries: Vec<ChunkEntry>,
}

/// Reads four bytes as a little-endian `u32`, or says the file ran out.
fn read_u32(bytes: &[u8], at: usize, what: &'static str) -> Result<u32, ChunkError> {
    bytes
        .get(at..at.checked_add(4).ok_or(ChunkError::Truncated { what })?)
        .and_then(|slice| slice.try_into().ok())
        .map(u32::from_le_bytes)
        .ok_or(ChunkError::Truncated { what })
}

/// Reads eight bytes as a little-endian `u64`, or says the file ran out.
fn read_u64(bytes: &[u8], at: usize, what: &'static str) -> Result<u64, ChunkError> {
    bytes
        .get(at..at.checked_add(8).ok_or(ChunkError::Truncated { what })?)
        .and_then(|slice| slice.try_into().ok())
        .map(u64::from_le_bytes)
        .ok_or(ChunkError::Truncated { what })
}

impl Directory {
    /// Reads the header and the directory, and proves every chunk is inside the file.
    ///
    /// ⛔ **The order of the checks is the whole security property**, so it is
    /// spelled out rather than left to be inferred:
    ///
    /// 1. the magic, so a wrong file type is named as one;
    /// 2. the container version, so a newer file is refused rather than
    ///    misparsed;
    /// 3. ⛔ `chunk_count` against [`MAX_CHUNKS`] **before anything reserves**;
    /// 4. that the directory itself fits in the file;
    /// 5. every entry's `offset + length`, with `checked_add`, against the real
    ///    file length.
    ///
    /// ⚠ Step 5 is the one that must use checked arithmetic. `offset = u64::MAX`
    /// with `length = 1` wraps to `0` in release and every subsequent bounds
    /// check then passes.
    pub fn parse(bytes: &[u8]) -> Result<Self, ChunkError> {
        let file_len = bytes.len() as u64;
        if file_len > MAX_FILE_BYTES {
            return Err(ChunkError::TooLarge { found: file_len });
        }

        if bytes.len() < HEADER_LEN {
            return Err(ChunkError::Truncated { what: "header" });
        }
        // ⚠ **Either magic opens a file.** See `MAGIC_BEFORE_THE_RENAME`: this
        // product was called something else until 2026-09-10, and the
        // projects saved then are still the owner's.
        if &bytes[..8] != MAGIC && &bytes[..8] != MAGIC_BEFORE_THE_RENAME {
            return Err(ChunkError::NotWavelyne);
        }

        let container_version = read_u32(bytes, 8, "container version")?;
        if container_version > CONTAINER_VERSION {
            return Err(ChunkError::ContainerTooNew {
                found: container_version,
                ours: CONTAINER_VERSION,
            });
        }

        let chunk_count = read_u32(bytes, 12, "chunk count")?;
        // ⛔ THE check. Everything below this line is allowed to size something.
        if chunk_count > MAX_CHUNKS {
            return Err(ChunkError::TooManyChunks { found: chunk_count });
        }

        // ⚠ And the directory has to actually be there. A file declaring
        // 100,000 chunks in sixteen bytes is under the cap and still a lie.
        let directory_len = (chunk_count as usize)
            .checked_mul(ENTRY_LEN)
            .ok_or(ChunkError::Truncated { what: "directory" })?;
        let directory_end = HEADER_LEN
            .checked_add(directory_len)
            .ok_or(ChunkError::Truncated { what: "directory" })?;
        if bytes.len() < directory_end {
            return Err(ChunkError::Truncated { what: "directory" });
        }

        // ⚠ Only now, with the bytes proven present, is a capacity taken from
        // the file's own number.
        let mut entries = Vec::with_capacity(chunk_count as usize);
        for index in 0..chunk_count as usize {
            let at = HEADER_LEN + index * ENTRY_LEN;
            let kind = ChunkKind::from_tag(read_u32(bytes, at, "chunk kind")?);
            let id = read_u32(bytes, at + 4, "chunk id")?;
            let offset = read_u64(bytes, at + 8, "chunk offset")?;
            let length = read_u64(bytes, at + 16, "chunk length")?;

            // ⛔ `checked_add`, not `+`. `offset = u64::MAX, length = 1` wraps
            // to zero in release and then passes every check after it.
            let end = offset
                .checked_add(length)
                .ok_or(ChunkError::ChunkOutOfBounds {
                    index,
                    offset,
                    length,
                    file_len,
                })?;
            if offset < directory_end as u64 || end > file_len {
                return Err(ChunkError::ChunkOutOfBounds {
                    index,
                    offset,
                    length,
                    file_len,
                });
            }

            entries.push(ChunkEntry {
                kind,
                id,
                offset,
                length,
            });
        }

        // ⛔ **No two chunks share a byte** (Gemini's review, S-2). Each was
        // proven inside the file on its own, so every entry could name the same
        // span, and the reader copies each: a 25 MB file asked for about 2 TB.
        // With no overlap, all the copies together are never more than the file.
        let mut by_offset: Vec<usize> = (0..entries.len())
            .filter(|&index| entries[index].length > 0)
            .collect();
        by_offset.sort_unstable_by_key(|&index| entries[index].offset);
        for pair in by_offset.windows(2) {
            let (first, second) = (&entries[pair[0]], &entries[pair[1]]);
            if second.offset < first.offset + first.length {
                return Err(ChunkError::ChunksOverlap {
                    first: pair[0],
                    second: pair[1],
                });
            }
        }

        Ok(Self {
            container_version,
            entries,
        })
    }

    /// The bytes of one chunk, as a **slice into the file** — never a copy.
    ///
    /// ⚠ Returning a slice is what keeps the "no allocation from an untrusted
    /// length" rule structural. A caller that genuinely needs an owned copy has
    /// the real bytes in hand first and can size the allocation from those.
    #[must_use]
    pub fn payload<'a>(&self, bytes: &'a [u8], entry: &ChunkEntry) -> Option<&'a [u8]> {
        let start = usize::try_from(entry.offset).ok()?;
        let end = usize::try_from(entry.offset.checked_add(entry.length)?).ok()?;
        bytes.get(start..end)
    }

    /// The manifest chunk, which every project file has exactly one of.
    pub fn manifest_entry(&self) -> Result<&ChunkEntry, ChunkError> {
        self.entries
            .iter()
            .find(|entry| entry.kind == ChunkKind::Manifest)
            .ok_or(ChunkError::NoManifest)
    }
}

/// Builds a `.wavelyne` file from a manifest and any number of binary chunks.
#[derive(Debug, Default)]
pub struct Writer {
    chunks: Vec<(ChunkKind, u32, Vec<u8>)>,
}

impl Writer {
    /// An empty file.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a chunk. ⚠ The manifest must be added first — see [`Self::finish`].
    pub fn push(&mut self, kind: ChunkKind, id: u32, payload: Vec<u8>) {
        self.chunks.push((kind, id, payload));
    }

    /// Lays the file out and hands back its bytes.
    ///
    /// ⚠ The directory is written before the payloads, so a reader knows where
    /// everything is without walking the file — which is what makes streaming an
    /// embedded take possible later without changing the format.
    #[must_use]
    pub fn finish(self) -> Vec<u8> {
        let directory_len = self.chunks.len() * ENTRY_LEN;
        let mut out = Vec::with_capacity(
            HEADER_LEN
                + directory_len
                + self
                    .chunks
                    .iter()
                    .map(|(_, _, data)| data.len())
                    .sum::<usize>(),
        );

        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&CONTAINER_VERSION.to_le_bytes());
        out.extend_from_slice(&(self.chunks.len() as u32).to_le_bytes());

        let mut offset = (HEADER_LEN + directory_len) as u64;
        for (kind, id, data) in &self.chunks {
            out.extend_from_slice(&kind.tag().to_le_bytes());
            out.extend_from_slice(&id.to_le_bytes());
            out.extend_from_slice(&offset.to_le_bytes());
            out.extend_from_slice(&(data.len() as u64).to_le_bytes());
            offset += data.len() as u64;
        }

        for (_, _, data) in &self.chunks {
            out.extend_from_slice(data);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_file() -> Vec<u8> {
        let mut writer = Writer::new();
        writer.push(ChunkKind::Manifest, 0, br#"{"name":"Test"}"#.to_vec());
        writer.push(ChunkKind::Peaks, 7, vec![1, 2, 3, 4]);
        writer.finish()
    }

    #[test]
    fn a_file_round_trips_through_its_own_format() {
        let bytes = a_file();
        let directory = Directory::parse(&bytes).unwrap();

        assert_eq!(directory.container_version, CONTAINER_VERSION);
        assert_eq!(directory.entries.len(), 2);

        let manifest = directory.manifest_entry().unwrap();
        assert_eq!(
            directory.payload(&bytes, manifest).unwrap(),
            br#"{"name":"Test"}"#
        );

        let peaks = directory.entries[1];
        assert_eq!(peaks.kind, ChunkKind::Peaks);
        assert_eq!(peaks.id, 7);
        assert_eq!(directory.payload(&bytes, &peaks).unwrap(), &[1, 2, 3, 4]);
    }

    /// ⛔⛔ **A PROJECT SAVED BEFORE THE RENAME STILL OPENS.**
    ///
    /// ▶ The product was **Freally Ronin** until 2026-09-10 and its magic said
    /// so. ⚠ Changing the eight bytes without reading the old ones would make
    /// every project saved before that day report *"this is not an Wavelyne
    /// project file"* — the owner's own sessions, refused by a rename.
    ///
    /// ⛔ **The whole file is parsed, not just the first eight bytes.** A check
    /// that only compared the magic would pass over a reader that accepted the
    /// header and then mis-read everything after it.
    #[test]
    fn a_project_saved_before_the_rename_still_opens() {
        let mut bytes = a_file();
        bytes[..8].copy_from_slice(MAGIC_BEFORE_THE_RENAME);

        let directory = Directory::parse(&bytes).expect(
            "⛔⛔ A PROJECT SAVED UNDER THE OLD NAME NO LONGER OPENS — the rename              ate somebody's sessions",
        );
        let manifest = directory.manifest_entry().expect("the manifest is there");
        assert_eq!(
            directory.payload(&bytes, manifest).unwrap(),
            br#"{"name":"Test"}"#,
            "⛔ the header was accepted and the contents were not"
        );
    }

    /// ⚠ **THE NEGATIVE CONTROL.** ▶ Without it, a reader that accepted *any*
    /// eight bytes would pass the case above — and this format's whole point is
    /// that a mangled file is caught at the header rather than deeper in.
    #[test]
    fn something_that_is_not_a_wavelyne_file_is_named_as_such() {
        let error = Directory::parse(b"PK\x03\x04this is a zip file").unwrap_err();
        assert_eq!(error, ChunkError::NotWavelyne);
    }

    #[test]
    fn an_empty_file_errors_rather_than_panicking() {
        assert!(matches!(
            Directory::parse(&[]),
            Err(ChunkError::Truncated { .. })
        ));
    }

    #[test]
    fn a_newer_container_is_refused_and_both_versions_are_named() {
        let mut bytes = a_file();
        bytes[8..12].copy_from_slice(&(CONTAINER_VERSION + 5).to_le_bytes());
        let error = Directory::parse(&bytes).unwrap_err();
        assert_eq!(
            error,
            ChunkError::ContainerTooNew {
                found: CONTAINER_VERSION + 5,
                ours: CONTAINER_VERSION,
            }
        );
        // ⚠ The message names both, because "cannot open this file" with no
        // version numbers is a support ticket nobody can answer.
        let text = error.to_string();
        assert!(
            text.contains(&(CONTAINER_VERSION + 5).to_string()),
            "{text}"
        );
        assert!(text.contains(&CONTAINER_VERSION.to_string()), "{text}");
    }

    #[test]
    fn a_declared_chunk_count_of_four_billion_errors_before_it_allocates() {
        // ⛔ THE bug this file exists to not reproduce. Sixty-four bytes of
        // attacker input; without the cap, a multi-gigabyte reserve.
        let mut bytes = a_file();
        bytes[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(
            Directory::parse(&bytes).unwrap_err(),
            ChunkError::TooManyChunks { found: u32::MAX }
        );
    }

    #[test]
    fn a_chunk_count_under_the_cap_still_has_to_be_present() {
        // ⚠ A file declaring a thousand chunks in sixteen bytes is under the cap
        // and is still a lie.
        let mut bytes = a_file();
        bytes[12..16].copy_from_slice(&1000_u32.to_le_bytes());
        assert!(matches!(
            Directory::parse(&bytes),
            Err(ChunkError::Truncated { what: "directory" })
        ));
    }

    #[test]
    fn a_chunk_length_that_would_overflow_its_offset_is_refused() {
        // ⛔ `offset + length` with `u64::MAX` wraps to something small in
        // release, and then every check after it passes. `checked_add` is the
        // only reason this is an error rather than an out-of-bounds read.
        let mut bytes = a_file();
        let first = HEADER_LEN;
        bytes[first + 8..first + 16].copy_from_slice(&u64::MAX.to_le_bytes());
        bytes[first + 16..first + 24].copy_from_slice(&2_u64.to_le_bytes());
        assert!(matches!(
            Directory::parse(&bytes),
            Err(ChunkError::ChunkOutOfBounds { .. })
        ));
    }

    #[test]
    fn a_chunk_that_points_past_the_end_of_the_file_is_refused() {
        let mut bytes = a_file();
        let first = HEADER_LEN;
        bytes[first + 16..first + 24].copy_from_slice(&1_000_000_u64.to_le_bytes());
        assert!(matches!(
            Directory::parse(&bytes),
            Err(ChunkError::ChunkOutOfBounds { .. })
        ));
    }

    #[test]
    fn a_chunk_pointing_back_into_the_directory_is_refused() {
        // ⚠ Not merely tidiness: a payload overlapping the directory means the
        // same bytes are both a length and data, which is where parser
        // confusion bugs live.
        let mut bytes = a_file();
        let first = HEADER_LEN;
        bytes[first + 8..first + 16].copy_from_slice(&0_u64.to_le_bytes());
        assert!(matches!(
            Directory::parse(&bytes),
            Err(ChunkError::ChunkOutOfBounds { .. })
        ));
    }

    /// ⛔ Gemini's review (2026-12-01), S-2: each chunk was checked against
    /// the file alone, so 100,000 entries could all name the same 20 MB, and
    /// the reader copied every one: about 2 TB from a 25 MB file. Two chunks
    /// may not share a byte.
    #[test]
    fn two_chunks_naming_the_same_bytes_are_refused() {
        let mut bytes = a_file();
        let (first, second) = (HEADER_LEN, HEADER_LEN + ENTRY_LEN);
        let span = bytes[first + 8..first + 24].to_vec();
        bytes[second + 8..second + 24].copy_from_slice(&span);
        assert!(matches!(
            Directory::parse(&bytes),
            Err(ChunkError::ChunksOverlap { .. })
        ));
    }

    #[test]
    fn a_file_with_no_manifest_says_so() {
        let mut writer = Writer::new();
        writer.push(ChunkKind::Peaks, 0, vec![9]);
        let bytes = writer.finish();
        let directory = Directory::parse(&bytes).unwrap();
        assert_eq!(
            directory.manifest_entry().unwrap_err(),
            ChunkError::NoManifest
        );
    }

    #[test]
    fn an_unknown_chunk_kind_is_kept_rather_than_dropped() {
        // ⛔ FR-010: never silently drop what it does not understand. A chunk a
        // newer Wavelyne wrote round-trips instead of vanishing.
        let mut writer = Writer::new();
        writer.push(ChunkKind::Manifest, 0, b"{}".to_vec());
        writer.push(ChunkKind::Unknown(4242), 1, vec![7, 7, 7]);
        let bytes = writer.finish();

        let directory = Directory::parse(&bytes).unwrap();
        assert_eq!(directory.entries[1].kind, ChunkKind::Unknown(4242));
        assert_eq!(
            directory.payload(&bytes, &directory.entries[1]).unwrap(),
            &[7, 7, 7]
        );
    }

    #[test]
    fn every_truncation_of_a_good_file_errors_and_never_panics() {
        // ⛔ The fuzz-shaped half: every prefix of a valid file. A parser that
        // reads one byte past a length is found here rather than by a producer
        // whose drive filled up mid-save.
        let bytes = a_file();
        for cut in 0..bytes.len() {
            let result = Directory::parse(&bytes[..cut]);
            assert!(
                result.is_err(),
                "a {cut}-byte prefix of a {}-byte file parsed as valid",
                bytes.len()
            );
        }
        assert!(Directory::parse(&bytes).is_ok());
    }

    #[test]
    fn every_single_byte_mutation_of_a_good_file_errors_or_parses_but_never_panics() {
        // ⛔ The other fuzz-shaped half. ⚠ The assertion is NOT "it errors" —
        // flipping a byte inside a payload legitimately still parses. It is
        // **"it does not panic and does not abort"**, which is what `prd.md`
        // § 12 actually requires of a hostile file.
        let good = a_file();
        for index in 0..good.len() {
            for pattern in [0x00_u8, 0xFF, 0x7F, 0x80] {
                let mut bytes = good.clone();
                bytes[index] = pattern;
                // ⚠ Any outcome is acceptable except a crash. If this ever
                // panics, the test fails by panicking, which is the point.
                let _ = Directory::parse(&bytes).map(|directory| {
                    for entry in &directory.entries {
                        let _ = directory.payload(&bytes, entry);
                    }
                });
            }
        }
    }

    #[test]
    fn the_magic_catches_a_file_a_text_editor_saved() {
        // ⚠ The PNG trick: 0x1A is DOS end-of-file, then LF and CR. A transfer
        // that mangled line endings shows up here rather than as a mystery
        // further in.
        let mut bytes = a_file();
        bytes[6] = b'\n';
        bytes[7] = b'\n';
        assert_eq!(
            Directory::parse(&bytes).unwrap_err(),
            ChunkError::NotWavelyne
        );
    }
}
