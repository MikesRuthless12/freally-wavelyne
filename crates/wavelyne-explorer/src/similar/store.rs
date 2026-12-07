//! ⛔⛔ **THE EXPLORER'S INDEX, EXTENDED** — Find Similar's store (TASK-485; the owner's answer
//! to TASK-480: *the explorer's own index, extended — no new dependency, one index kept
//! fresh*).
//!
//! ⚠ **Keyed exactly as the peak cache is** — [`crate::index::SourceKey`], path + mtime +
//! size — and stale by the same rule: an entry whose key differs from the file's now is an
//! answer about a different file, and is read again. One key, one staleness rule, for the
//! waveform the explorer draws and the print it searches.
//!
//! ⛔ **On disk it is untrusted input** (prd § 2.7): versioned, length-prefixed, and every
//! length checked against its bound AND against the bytes left **before** anything is
//! allocated. A hostile or truncated file is refused whole and the index starts empty — it is
//! a cache of what the library sounds like, and the cost of losing it is one scan.

use std::collections::HashMap;

use super::audio::{
    Analysis, AudioPrint, Landmark, Triplet, MAX_ENVELOPE, MAX_PEAKS, PROFILE_STEPS, SHAPE_BANDS,
    SHAPE_FRAMES,
};
use super::midi::{Lane, MidiPrint, MAX_STEPS};
use super::{Print, Unprintable};
use crate::index::SourceKey;

/// ⛔ **The format's version.** ⚠ Bumped whenever a print's meaning changes (a hop, a hash,
/// a bound): an index of the old prints is read as empty and the library scanned again,
/// never compared against prints made another way. ▶ 2: the log-frequency profile and the
/// shape (TASK-484's second pass).
pub const FORMAT: u32 = 2;

/// The file's first eight bytes.
const MAGIC: &[u8; 8] = b"OSCFSIM\0";

/// ⛔ **The most files the index holds.** A million: ten times the 100,000 the memory bound
/// is measured at.
pub const MAX_ENTRIES: usize = 1_000_000;

/// The most landmarks or ratio hashes one print may carry (three or two a peak).
const MAX_HASHES: usize = MAX_PEAKS * 3;

/// ⛔ **The longest path the index keeps, in bytes** — all its `u16` length can say. ⚠ The
/// writer never cuts a path to fit (488.2, R7-3): a path cut mid-character, or onto another's
/// first bytes, made the reader refuse the whole file. [`Index::insert`] keeps none longer.
const MAX_PATH: usize = u16::MAX as usize;

/// The most lanes a loop's print carries: one pitched, or six kinds of drum, with room.
const MAX_LANES: usize = 8;

/// ⛔ **One file the index knows**: where it was, as it was, and its print.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// Path, mtime and size when it was read.
    pub key: SourceKey,
    /// What it sounds like, or why it has no print.
    pub print: Print,
}

/// ⛔ **The inverted lists a search reads**, built from the entries on demand.
#[derive(Debug, Default)]
pub(crate) struct Postings {
    pub(crate) landmark_hash: Vec<u32>,
    pub(crate) landmark_entry: Vec<u32>,
    pub(crate) landmark_at: Vec<u16>,
    pub(crate) triplet_hash: Vec<u32>,
    pub(crate) triplet_entry: Vec<u32>,
    pub(crate) triplet_pitch: Vec<u8>,
    pub(crate) file_hash: HashMap<[u8; 32], Vec<u32>>,
    pub(crate) audio_hash: HashMap<[u8; 32], Vec<u32>>,
    pub(crate) notes_hash: HashMap<[u8; 32], Vec<u32>>,
}

impl Postings {
    /// The range of `hashes` equal to `hash` (the list is sorted).
    pub(crate) fn range(hashes: &[u32], hash: u32) -> std::ops::Range<usize> {
        let start = hashes.partition_point(|h| *h < hash);
        let end = start + hashes[start..].partition_point(|h| *h == hash);
        start..end
    }
}

/// ⛔⛔ **THE INDEX.**
#[derive(Debug, Default)]
pub struct Index {
    entries: Vec<Entry>,
    by_path: HashMap<String, usize>,
    postings: Option<Postings>,
}

impl Index {
    /// Nothing known yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// How many files it knows.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether it knows none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Every entry, in the order they were added.
    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The entry for a path, if there is one — ⚠ fresh or not; see [`Self::is_fresh`].
    #[must_use]
    pub fn get(&self, path: &str) -> Option<&Entry> {
        self.by_path.get(path).map(|at| &self.entries[*at])
    }

    /// ⛔ **Whether the index already holds this file as it is now** — its key unchanged.
    #[must_use]
    pub fn is_fresh(&self, key: &SourceKey) -> bool {
        self.get(&key.path).is_some_and(|entry| entry.key == *key)
    }

    /// ⛔ **Remember a file's print**, replacing whatever was held for its path. ⚠ A path past
    /// [`MAX_PATH`] is not kept: it could not be written back as it is.
    pub fn insert(&mut self, entry: Entry) {
        if entry.key.path.is_empty() || entry.key.path.len() > MAX_PATH {
            return;
        }
        if let Some(&at) = self.by_path.get(&entry.key.path) {
            self.entries[at] = entry;
        } else if self.entries.len() < MAX_ENTRIES {
            self.by_path
                .insert(entry.key.path.clone(), self.entries.len());
            self.entries.push(entry);
        }
        self.postings = None;
    }

    /// ⛔ **Keep only the files `keep` says yes to** — what a scan does with the files it no
    /// longer found (deleted, or in a folder the producer removed).
    pub fn retain(&mut self, mut keep: impl FnMut(&Entry) -> bool) {
        let before = self.entries.len();
        self.entries.retain(|entry| keep(entry));
        if self.entries.len() != before {
            self.by_path = self
                .entries
                .iter()
                .enumerate()
                .map(|(at, entry)| (entry.key.path.clone(), at))
                .collect();
            self.postings = None;
        }
    }

    /// ⛔ **Build the inverted lists a search reads**, if they are not built. ⚠ Every change
    /// to the entries drops them; a search on an index that was not prepared builds its own
    /// for that one search.
    pub fn prepare(&mut self) {
        if self.postings.is_none() {
            self.postings = Some(self.build_postings());
        }
    }

    /// The lists as they stand, when they are built.
    pub(crate) fn built(&self) -> Option<&Postings> {
        self.postings.as_ref()
    }

    /// ⛔ The inverted lists, from the entries as they are.
    pub(crate) fn build_postings(&self) -> Postings {
        let mut postings = Postings::default();
        let mut landmarks: Vec<(u32, u32, u16)> = Vec::new();
        let mut triplets: Vec<(u32, u32, u8)> = Vec::new();
        for (at, entry) in self.entries.iter().enumerate() {
            let id = u32::try_from(at).unwrap_or(u32::MAX);
            match &entry.print {
                Print::Audio(print) => {
                    postings
                        .file_hash
                        .entry(print.file_hash)
                        .or_default()
                        .push(id);
                    postings
                        .audio_hash
                        .entry(print.audio_hash)
                        .or_default()
                        .push(id);
                    landmarks.extend(
                        print
                            .analysis
                            .landmarks
                            .iter()
                            .map(|l| (l.hash(), id, l.at())),
                    );
                    triplets.extend(
                        print
                            .analysis
                            .triplets
                            .iter()
                            .map(|t| (t.hash(), id, t.pitch())),
                    );
                }
                Print::Midi(print) => {
                    postings
                        .file_hash
                        .entry(print.file_hash)
                        .or_default()
                        .push(id);
                    postings
                        .notes_hash
                        .entry(print.notes_hash)
                        .or_default()
                        .push(id);
                }
                Print::Unprinted(_) => {}
            }
        }
        landmarks.sort_unstable();
        triplets.sort_unstable();
        postings.landmark_hash = landmarks.iter().map(|l| l.0).collect();
        postings.landmark_entry = landmarks.iter().map(|l| l.1).collect();
        postings.landmark_at = landmarks.iter().map(|l| l.2).collect();
        postings.triplet_hash = triplets.iter().map(|t| t.0).collect();
        postings.triplet_entry = triplets.iter().map(|t| t.1).collect();
        postings.triplet_pitch = triplets.iter().map(|t| t.2).collect();
        postings
    }

    /// ⛔⛔ **WHAT THE INDEX HOLDS IN MEMORY**, in bytes — every allocation it owns, the
    /// inverted lists included when they are built. The figure the 1.5 GB bound is held to.
    #[must_use]
    pub fn heap_bytes(&self) -> usize {
        let entries: usize = self
            .entries
            .iter()
            .map(|entry| entry.key.path.capacity() + entry_heap(&entry.print))
            .sum::<usize>()
            + self.entries.capacity() * std::mem::size_of::<Entry>();
        let by_path = self
            .by_path
            .keys()
            .map(|path| path.capacity() + std::mem::size_of::<(String, usize)>() + 8)
            .sum::<usize>();
        let postings = self.postings.as_ref().map_or(0, |p| {
            p.landmark_hash.capacity() * 4
                + p.landmark_entry.capacity() * 4
                + p.landmark_at.capacity() * 2
                + p.triplet_hash.capacity() * 4
                + p.triplet_entry.capacity() * 4
                + p.triplet_pitch.capacity()
                + [&p.file_hash, &p.audio_hash, &p.notes_hash]
                    .iter()
                    .map(|map| {
                        map.values()
                            .map(|v| v.capacity() * 4 + 32 + 24 + 8)
                            .sum::<usize>()
                    })
                    .sum::<usize>()
        });
        entries + by_path + postings
    }

    // ── On disk ──────────────────────────────────────────────────────────

    /// ⛔ **The index as bytes** — [`FORMAT`], every entry length-prefixed.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&FORMAT.to_le_bytes());
        out.extend_from_slice(&u32::try_from(self.entries.len()).unwrap_or(0).to_le_bytes());
        for entry in &self.entries {
            write_entry(&mut out, entry);
        }
        out
    }

    /// ⛔⛔ **An index read back** — or `None` for anything that is not one this build wrote:
    /// another version, a truncation, a length past its bound or past the bytes left.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let mut reader = Reader { bytes, at: 0 };
        if reader.take(MAGIC.len())? != MAGIC || reader.u32()? != FORMAT {
            return None;
        }
        let count = reader.u32()? as usize;
        // ⛔ Bounded by the cap AND by the bytes left (an entry is never under 30 bytes),
        // before a single slot is reserved.
        if count > MAX_ENTRIES || count > reader.left() / 30 {
            return None;
        }
        let mut index = Self::new();
        index.entries.reserve(count);
        for _ in 0..count {
            let entry = read_entry(&mut reader)?;
            if index.by_path.contains_key(&entry.key.path) {
                return None;
            }
            index
                .by_path
                .insert(entry.key.path.clone(), index.entries.len());
            index.entries.push(entry);
        }
        (reader.left() == 0).then_some(index)
    }
}

/// The heap a print owns.
fn entry_heap(print: &Print) -> usize {
    match print {
        Print::Audio(p) => {
            p.analysis.envelope.capacity()
                + p.analysis.profile.capacity()
                + p.analysis.shape.capacity()
                + p.analysis.landmarks.capacity() * std::mem::size_of::<Landmark>()
                + p.analysis.triplets.capacity() * std::mem::size_of::<Triplet>()
        }
        Print::Midi(p) => {
            (p.lanes.capacity() + p.fine.capacity()) * std::mem::size_of::<Lane>()
                + p.lanes
                    .iter()
                    .chain(&p.fine)
                    .map(|l| l.velocity.capacity())
                    .sum::<usize>()
                + p.keys.capacity()
        }
        Print::Unprinted(_) => 0,
    }
}

const KIND_UNPRINTED: u8 = 0;
const KIND_AUDIO: u8 = 1;
const KIND_MIDI: u8 = 2;

fn write_entry(out: &mut Vec<u8>, entry: &Entry) {
    // ⚠ Never past `MAX_PATH`, which `Index::insert` keeps to: written whole.
    let path = entry.key.path.as_bytes();
    out.extend_from_slice(&u16::try_from(path.len()).unwrap_or(0).to_le_bytes());
    out.extend_from_slice(path);
    out.extend_from_slice(&entry.key.modified.to_le_bytes());
    out.extend_from_slice(&entry.key.size.to_le_bytes());
    match &entry.print {
        Print::Unprinted(why) => {
            out.push(KIND_UNPRINTED);
            out.push(match why {
                Unprintable::Unreadable => 0,
                Unprintable::Silent => 1,
                Unprintable::Empty => 2,
            });
        }
        Print::Audio(p) => {
            out.push(KIND_AUDIO);
            out.extend_from_slice(&p.file_hash);
            out.extend_from_slice(&p.audio_hash);
            out.extend_from_slice(&p.seconds.to_le_bytes());
            out.extend_from_slice(&p.channels.to_le_bytes());
            out.extend_from_slice(&p.rate.to_le_bytes());
            out.extend_from_slice(&p.bits.to_le_bytes());
            out.push(u8::from(p.float));
            let a = &p.analysis;
            put_bytes(out, &a.envelope);
            put_bytes(out, &a.profile);
            put_bytes(out, &a.shape);
            out.extend_from_slice(&u32::try_from(a.landmarks.len()).unwrap_or(0).to_le_bytes());
            for l in &a.landmarks {
                out.extend_from_slice(&l.hash().to_le_bytes());
                out.extend_from_slice(&l.at().to_le_bytes());
            }
            out.extend_from_slice(&u32::try_from(a.triplets.len()).unwrap_or(0).to_le_bytes());
            for t in &a.triplets {
                out.extend_from_slice(&t.hash().to_le_bytes());
                out.push(t.pitch());
                out.extend_from_slice(&t.at().to_le_bytes());
            }
        }
        Print::Midi(p) => {
            out.push(KIND_MIDI);
            out.extend_from_slice(&p.file_hash);
            out.extend_from_slice(&p.notes_hash);
            out.extend_from_slice(&p.steps.to_le_bytes());
            put_lanes(out, &p.lanes);
            out.extend_from_slice(&p.merged.to_le_bytes());
            put_bytes(out, &p.keys);
            out.push(u8::from(p.drums));
            out.extend_from_slice(&p.bpm.to_le_bytes());
            put_lanes(out, &p.fine);
        }
    }
}

/// A loop's lanes, their count first (`u8`) — what [`read_lanes`] reads back.
fn put_lanes(out: &mut Vec<u8>, lanes: &[Lane]) {
    out.push(u8::try_from(lanes.len()).unwrap_or(0));
    for lane in lanes {
        out.push(lane.class);
        out.extend_from_slice(&lane.mask.to_le_bytes());
        put_bytes(out, &lane.velocity);
    }
}

/// A run of bytes, length first (`u16`).
fn put_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
    let bytes = &bytes[..bytes.len().min(usize::from(u16::MAX))];
    out.extend_from_slice(&u16::try_from(bytes.len()).unwrap_or(0).to_le_bytes());
    out.extend_from_slice(bytes);
}

/// ⛔ A cursor over untrusted bytes: every read checks what is left first.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn left(&self) -> usize {
        self.bytes.len() - self.at
    }
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        if count > self.left() {
            return None;
        }
        let out = &self.bytes[self.at..self.at + count];
        self.at += count;
        Some(out)
    }
    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.array()?))
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.array()?))
    }
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.array()?))
    }
    fn f32(&mut self) -> Option<f32> {
        let value = f32::from_le_bytes(self.array()?);
        value.is_finite().then_some(value)
    }
    /// A length-prefixed run, refused past `most`.
    fn run(&mut self, most: usize) -> Option<Vec<u8>> {
        let length = usize::from(self.u16()?);
        if length > most {
            return None;
        }
        Some(self.take(length)?.to_vec())
    }
    /// A count of `width`-byte records, refused past `most` or past the bytes left.
    fn count(&mut self, most: usize, width: usize) -> Option<usize> {
        let count = self.u32()? as usize;
        (count <= most && count.saturating_mul(width) <= self.left()).then_some(count)
    }
}

fn read_entry(reader: &mut Reader<'_>) -> Option<Entry> {
    let path_len = usize::from(reader.u16()?);
    if path_len == 0 || path_len > MAX_PATH {
        return None;
    }
    let path = std::str::from_utf8(reader.take(path_len)?).ok()?.to_owned();
    let modified = reader.u64()?;
    let size = reader.u64()?;
    let key = SourceKey {
        path,
        modified,
        size,
    };
    let print = match reader.u8()? {
        KIND_UNPRINTED => Print::Unprinted(match reader.u8()? {
            0 => Unprintable::Unreadable,
            1 => Unprintable::Silent,
            2 => Unprintable::Empty,
            _ => return None,
        }),
        KIND_AUDIO => {
            let file_hash = reader.array()?;
            let audio_hash = reader.array()?;
            let seconds = reader.f32()?;
            let channels = reader.u16()?;
            let rate = reader.u32()?;
            let bits = reader.u16()?;
            let float = reader.u8()? != 0;
            let envelope = reader.run(MAX_ENVELOPE)?;
            let profile = reader.run(PROFILE_STEPS)?;
            // ⛔ A shape this build wrote: whole frames within their bands, no more of them than
            // a print keeps.
            let shape = reader.run(SHAPE_FRAMES * (SHAPE_BANDS + 2))?;
            super::audio::shape_cells(&shape)?;
            let landmark_count = reader.count(MAX_HASHES, 6)?;
            let mut landmarks = Vec::with_capacity(landmark_count);
            for _ in 0..landmark_count {
                landmarks.push(Landmark::new(reader.u32()?, reader.u16()?));
            }
            let triplet_count = reader.count(MAX_HASHES, 7)?;
            let mut triplets = Vec::with_capacity(triplet_count);
            for _ in 0..triplet_count {
                triplets.push(Triplet::new(reader.u32()?, reader.u8()?, reader.u16()?));
            }
            Print::Audio(AudioPrint {
                file_hash,
                audio_hash,
                seconds,
                channels,
                rate,
                bits,
                float,
                analysis: Analysis {
                    envelope,
                    profile,
                    shape,
                    landmarks,
                    triplets,
                },
            })
        }
        KIND_MIDI => {
            let file_hash = reader.array()?;
            let notes_hash = reader.array()?;
            let steps = reader.u16()?;
            if usize::from(steps) > MAX_STEPS {
                return None;
            }
            let lanes = read_lanes(reader)?;
            let merged = u128::from_le_bytes(reader.array()?);
            let keys = reader.run(MAX_STEPS)?;
            let drums = reader.u8()? != 0;
            let bpm = reader.f32()?;
            let fine = read_lanes(reader)?;
            // ⛔ **Each lane as the print lays it** (488.2, R7-6): `steps` long — the
            // thirty-second grid twice that — and no onset past its end. ▶ A search reads a
            // lane's velocity at every onset its mask has: one past them panicked it.
            let length = usize::from(steps);
            if !lanes_fit(&lanes, length) || !lanes_fit(&fine, 2 * length) {
                return None;
            }
            Print::Midi(MidiPrint {
                file_hash,
                notes_hash,
                steps,
                lanes,
                merged,
                keys,
                drums,
                bpm,
                fine,
            })
        }
        _ => return None,
    };
    Some(Entry { key, print })
}

/// ⛔ Whether every lane is `length` steps long with no onset past its end — what
/// `midi::print_bytes` writes, its lanes folded to the period and its fine lanes to twice that.
fn lanes_fit(lanes: &[Lane], length: usize) -> bool {
    let within = if length >= 128 {
        u128::MAX
    } else {
        (1_u128 << length) - 1
    };
    lanes
        .iter()
        .all(|lane| lane.velocity.len() == length && lane.mask & !within == 0)
}

/// ⛔ A loop's lanes, their count refused past [`MAX_LANES`] before anything is reserved, and
/// each lane bounded as it is read.
fn read_lanes(reader: &mut Reader<'_>) -> Option<Vec<Lane>> {
    let count = usize::from(reader.u8()?);
    if count > MAX_LANES {
        return None;
    }
    let mut lanes = Vec::with_capacity(count);
    for _ in 0..count {
        lanes.push(Lane {
            class: reader.u8()?,
            mask: u128::from_le_bytes(reader.array()?),
            velocity: reader.run(MAX_STEPS)?,
        });
    }
    Some(lanes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn audio_entry(path: &str, seed: u8) -> Entry {
        Entry {
            key: SourceKey {
                path: path.to_owned(),
                modified: 7,
                size: 1_000,
            },
            print: Print::Audio(AudioPrint {
                file_hash: [seed; 32],
                audio_hash: [seed.wrapping_add(1); 32],
                seconds: 0.5,
                channels: 1,
                rate: 44_100,
                bits: 16,
                float: false,
                analysis: Analysis {
                    envelope: vec![seed, 200, 100],
                    profile: vec![255; PROFILE_STEPS],
                    shape: vec![0, 2, seed, 9, 4, 1, seed],
                    landmarks: vec![Landmark::new(5, 1), Landmark::new(9, 3)],
                    triplets: vec![Triplet::new(77, 40, 2)],
                },
            }),
        }
    }

    #[test]
    fn an_index_reads_back_as_it_was_written() {
        let mut index = Index::new();
        index.insert(audio_entry("/a/kick.wav", 1));
        index.insert(audio_entry("/a/snare.wav", 2));
        index.insert(Entry {
            key: SourceKey {
                path: "/a/broken.wav".to_owned(),
                modified: 1,
                size: 3,
            },
            print: Print::Unprinted(Unprintable::Unreadable),
        });
        let back = Index::from_bytes(&index.to_bytes()).expect("read back");
        assert_eq!(back.entries(), index.entries());
    }

    #[test]
    fn a_truncated_or_foreign_index_is_refused_whole() {
        let mut index = Index::new();
        index.insert(audio_entry("/a/kick.wav", 1));
        let bytes = index.to_bytes();
        for cut in [0, 7, 12, 20, bytes.len() - 1] {
            assert!(
                Index::from_bytes(&bytes[..cut]).is_none(),
                "cut at {cut} was read"
            );
        }
        let mut other = bytes.clone();
        other[8] = 99; // another version
        assert!(Index::from_bytes(&other).is_none());
    }

    #[test]
    fn a_hostile_count_is_refused_before_anything_is_reserved() {
        // ⛔ The nih-plug bug prd § 2.7 names: an untrusted count handed to `with_capacity`.
        let mut bytes = MAGIC.to_vec();
        bytes.extend_from_slice(&FORMAT.to_le_bytes());
        bytes.extend_from_slice(&u32::MAX.to_le_bytes());
        assert!(Index::from_bytes(&bytes).is_none());

        let mut index = Index::new();
        index.insert(audio_entry("/a/kick.wav", 1));
        let mut bytes = index.to_bytes();
        // ⚠ The landmark count, a few bytes into the audio record: set past its bound.
        let at = bytes.len() - (4 + 7) - (2 * 6) - 4;
        bytes[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(Index::from_bytes(&bytes).is_none());
    }

    #[test]
    fn one_long_path_never_costs_the_whole_index() {
        // ⛔ 488.2 (R7-3): a path longer than the reader's bound was cut to it as it was
        // written — mid-character, or onto another long path's first 4 096 bytes — and the
        // reader then refused the WHOLE file, so the index was lost on every launch and the
        // library scanned cold again. ▶ A sample folder nested deep enough is a real library.
        let mut index = Index::new();
        index.insert(audio_entry("/a/kick.wav", 1));
        // ⚠ Three bytes a character, so a cut at 4 096 lands inside one.
        let deep = format!("/a/{}/snare.wav", "—".repeat(1_500));
        index.insert(audio_entry(&deep, 2));
        let back = Index::from_bytes(&index.to_bytes())
            .expect("⛔ one long path lost every print the index held");
        assert!(back.get("/a/kick.wav").is_some());
        assert_eq!(
            back.entries(),
            index.entries(),
            "a path came back other than it went"
        );
    }

    /// A one-bar loop's print, as the scan makes it: `(sixteenth, ticks past it)` onsets at
    /// 480 ppq — a thirty-second off the grid gives it its fine lanes too.
    fn loop_print(onsets: &[(u64, u64)]) -> MidiPrint {
        let notes = onsets
            .iter()
            .map(|&(step, past)| crate::smf::OutNote {
                start_tick: step * 120 + past,
                length_ticks: 60,
                pitch: 36,
                velocity: 100,
            })
            .collect();
        let bytes = crate::smf::write(&crate::smf::OutSong {
            ppq: 480,
            tempo: vec![(0, 120.0)],
            time_sig: vec![(0, 4, 4)],
            tracks: vec![crate::smf::OutTrack {
                name: "loop".to_owned(),
                notes,
            }],
        });
        super::super::midi::print_bytes(&bytes).expect("the loop printed")
    }

    fn midi_entry(path: &str, print: MidiPrint) -> Entry {
        Entry {
            key: SourceKey {
                path: path.to_owned(),
                modified: 3,
                size: 99,
            },
            print: Print::Midi(print),
        }
    }

    #[test]
    fn a_loop_whose_onsets_run_past_its_velocities_is_refused() {
        // ⛔ 488.2 (R7-6): the reader bounded a lane's velocities by `MAX_STEPS` alone, and the
        // search reads a lane's velocity at every onset its mask has. ▶ A hostile or damaged
        // index — one onset past a lane's velocities — panicked every MIDI search, under the
        // index's lock: poisoned, Find Similar was dead for the session, and the file, never
        // saved over again, killed it on every launch after.
        let reference = loop_print(&[(0, 0), (4, 0), (8, 0), (12, 0)]);
        let swung = loop_print(&[(0, 0), (4, 60), (8, 0), (12, 0)]);
        assert!(!swung.fine.is_empty(), "the swung loop has no fine lanes");

        // ⚠ What the scan writes reads back whole, fine lanes and all.
        let mut legit = Index::new();
        legit.insert(midi_entry("/a/four.mid", reference.clone()));
        legit.insert(midi_entry("/a/swung.mid", swung.clone()));
        let back = Index::from_bytes(&legit.to_bytes()).expect("⛔ a scanned loop was refused");
        assert_eq!(back.entries(), legit.entries());

        for fine in [false, true] {
            let mut hostile = swung.clone();
            let lanes = if fine {
                &mut hostile.fine
            } else {
                &mut hostile.lanes
            };
            for lane in lanes.iter_mut() {
                lane.velocity.truncate(1);
            }
            let mut index = Index::new();
            index.insert(midi_entry("/a/hostile.mid", hostile));
            let read = Index::from_bytes(&index.to_bytes());
            let panicked = read.as_ref().is_some_and(|read| {
                let Print::Midi(candidate) = &read.entries()[0].print else {
                    return false;
                };
                std::panic::catch_unwind(|| super::super::midi::compare(&reference, candidate))
                    .is_err()
            });
            assert!(
                read.is_none(),
                "⛔ a loop whose onsets run past its velocities (the {} lanes) was read back — \
                 and the search {} on it",
                if fine { "fine" } else { "sixteenth" },
                if panicked {
                    "PANICKED"
                } else {
                    "did not panic"
                }
            );
        }
    }

    #[test]
    fn a_file_is_fresh_only_while_its_key_is_unchanged() {
        let mut index = Index::new();
        index.insert(audio_entry("/a/kick.wav", 1));
        let same = SourceKey {
            path: "/a/kick.wav".to_owned(),
            modified: 7,
            size: 1_000,
        };
        assert!(index.is_fresh(&same));
        assert!(!index.is_fresh(&SourceKey {
            size: 1_001,
            ..same.clone()
        }));
        assert!(!index.is_fresh(&SourceKey {
            modified: 8,
            ..same
        }));
    }

    #[test]
    fn the_postings_find_every_hash() {
        let mut index = Index::new();
        index.insert(audio_entry("/a/kick.wav", 1));
        index.insert(audio_entry("/a/snare.wav", 2));
        index.prepare();
        let postings = index.built().expect("prepared");
        let five = Postings::range(&postings.landmark_hash, 5);
        assert_eq!(five.len(), 2);
        assert_eq!(Postings::range(&postings.landmark_hash, 6).len(), 0);
        assert_eq!(postings.file_hash.get(&[2; 32]).map(Vec::len), Some(1));
    }

    #[test]
    fn retained_files_keep_their_paths_and_the_rest_go() {
        let mut index = Index::new();
        index.insert(audio_entry("/a/kick.wav", 1));
        index.insert(audio_entry("/b/snare.wav", 2));
        index.retain(|entry| entry.key.path.starts_with("/b/"));
        assert_eq!(index.len(), 1);
        assert!(index.get("/b/snare.wav").is_some());
        assert!(index.get("/a/kick.wav").is_none());
    }
}
