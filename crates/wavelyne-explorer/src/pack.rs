//! ⛔⛔ **DO WE BOTH OWN THIS EXACT PACK?**
//!
//! ▶ **Owner, 2026-09-07:** *"say they have the same exact sample pack that they
//! both bought … can we check folders byte-by-byte to ensure that sample packs
//! match … put a symbol next to the sample packs that both of them own that are
//! the same?"*
//!
//! Two producers in a room compare a small digest per pack; where the digests
//! agree they hold the same bytes, and the browser marks the folder so both of
//! them know a sound one reaches for is a sound the other can actually hear.
//!
//! ## ⛔ It marks. It does not move anything.
//!
//! ⛔⛔ **A match is not a licence to transfer, and nothing here is wired to
//! anything that sends a file** — owner's decision, 2026-09-07, after the
//! download half was considered and refused:
//!
//! 1. ⛔⛔ **Byte-identical is what piracy produces.** A torrented copy matches a
//!    bought one perfectly. A digest proves the bytes are the same and can never
//!    say how either person came by them.
//! 2. ⛔ **Where it matches there is nothing to send** — they already hold that
//!    file — and where it does not match is precisely the set a transfer would
//!    deliver. The check permits exactly the transfers that do nothing.
//! 3. ⚠ **Matching 197 of 200 does not licence the other three.**
//!
//! ## ⛔⛔ A PACK, NOT A SEARCH ROOT — and the first draft got this wrong
//!
//! ▶ **Found by review.** Fingerprinting was done per *root*, and a producer's
//! root is normally the parent of dozens of packs. So [`Verdict::Same`] required
//! two entire libraries to be byte-identical, which never happens — and the deep
//! pass was guarded by *"only where the cheap pass agreed"*, so the one case that
//! could reach it was the one where the whole library matched. It hashed tens of
//! gigabytes precisely when it was most expensive, and never ran in the case the
//! owner actually asked about.
//!
//! ⚠ So the unit is a **pack**: each immediate child of a root that holds audio
//! anywhere below it, plus the root itself when it holds audio directly. See
//! [`packs_under`].
//!
//! ## ⚠ Two passes, because one of them would be unusable
//!
//! - [`roster`] reads **no file contents at all** — names and sizes off the
//!   directory entries. Near-instant, and a mismatch here is final.
//! - [`contents`] is the byte-for-byte one. ⚠ It runs only on a pack whose roster
//!   already matched somebody, and it hashes through
//!   [`crate::peaks::data_sha256`], which reads the audio data without decoding
//!   it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ts_rs::TS;

/// ⛔ **How many files one pack may be fingerprinted over.**
///
/// ⚠ Generous for a real pack — the largest commercial libraries are a few
/// thousand files — and finite enough that a root pointed at a whole drive
/// cannot hang the browser.
pub const MAX_FILES: usize = 50_000;

/// ⛔ How deep the walk goes. ⚠ Also what stops a symlink loop.
pub const MAX_DEPTH: usize = 12;

/// ⛔ **How many packs one root may be split into.**
///
/// ⚠ A producer's root holds dozens; a mistaken root (a home directory) holds
/// thousands, and each one costs a walk.
pub const MAX_PACKS_PER_ROOT: usize = 512;

/// ⛔⛔ **WHAT TWO MACHINES COMPARE.**
///
/// ⚠ **Digests, and nothing else.** A pack's file names are the vendor's work and
/// a roster of them is most of what a catalogue is worth; the folder's own name
/// is a fact about somebody's disk. ▶ Two hex hashes say *the same* or *not the
/// same* and disclose neither what is in the folder, nor where it sits, nor what
/// it is called.
///
/// ⛔ **The first draft sent the name and the file count**, and its fallback for
/// a folder with no file name — a drive root, or a network share root, both of
/// which canonicalise to exactly that — put the **whole path** on the wire.
/// Found by the security review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Print {
    /// ⚠ Over names and sizes only. Cheap, and a mismatch is final.
    #[ts(type = "string")]
    pub roster: String,
    /// ⛔ Over the audio bytes. `None` until the deep pass has run.
    #[ts(type = "string | null")]
    pub contents: Option<String>,
}

/// What comparing two [`Print`]s says.
///
/// ⚠ **Ordered worst to best on purpose**, so *"the best answer anybody in the
/// room gave"* is `.max()` rather than a ranking table at the call site. One peer
/// having a different release does not un-match the peer who has the same one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum Verdict {
    /// ⚠ Nobody else in the room reported a pack matching this one at all.
    Alone,
    /// ⛔ Two packs that are not the same — a different release, a different bit
    /// depth, or one sample more. ⚠ Worth saying out loud rather than hiding: it
    /// is why one of them hears a different record.
    Differs,
    /// ⚠ The same names and sizes, and the bytes have not been compared yet.
    Probably,
    /// ⛔⛔ **The same pack, byte for byte.** Both hold these sounds already.
    Same,
}

impl Print {
    /// ⛔ **Compares two prints.**
    ///
    /// ⚠ Never claims [`Verdict::Same`] on names and sizes alone — two different
    /// kicks trimmed to the same length are the same size.
    ///
    /// ⚠ **The folder's name is not part of it**, and never was after the first
    /// run of `two_producers_own_the_same_pack`: one producer keeps *"Vengeance
    /// Essential House 3"* and the other keeps *"VEC3"*, and they bought the same
    /// pack. The roster is taken over the paths *inside*, so it identifies a pack
    /// without its folder name.
    #[must_use]
    pub fn against(&self, other: &Self) -> Verdict {
        if self.roster != other.roster {
            return Verdict::Differs;
        }
        match (self.contents.as_deref(), other.contents.as_deref()) {
            (Some(mine), Some(theirs)) if mine == theirs => Verdict::Same,
            (Some(_), Some(_)) => Verdict::Differs,
            _ => Verdict::Probably,
        }
    }
}

/// One file, as the fingerprint sees it.
struct Entry {
    /// The path below the pack root, lower-cased and with `/` separators.
    ///
    /// ⚠ **Normalised, or the two platforms never agree.** The same pack synced
    /// between Windows and macOS differs in separator and often in case.
    relative: String,
    size: u64,
    path: PathBuf,
}

/// ⛔⛔ **THE PACKS UNDER A SEARCH ROOT.**
///
/// Each immediate child folder that holds audio anywhere below it, plus the root
/// itself when it holds audio **directly**. ⚠ A producer who added one pack as a
/// root gets that pack; a producer who added a whole samples folder gets the
/// packs inside it — which is what the badge is drawn beside either way.
#[must_use]
pub fn packs_under(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    if holds_audio_directly(root) {
        found.push(root.to_path_buf());
    }
    for child in child_folders(root) {
        if walk(&child).is_some_and(|entries| !entries.is_empty()) {
            found.push(child);
        }
    }
    found
}

/// ⛔ **The packs under a search root, each with its [`roster`] — one walk per
/// pack.**
///
/// ⚠ The same answer as [`packs_under`] followed by [`roster`] on each pack,
/// less any pack whose roster is `None`. That pairing walks every child folder
/// twice — once to find out that it holds audio, and again to fingerprint it —
/// and this walks each one once.
#[must_use]
pub fn prints_under(root: &Path) -> Vec<(PathBuf, Print)> {
    let mut found = Vec::new();
    if holds_audio_directly(root) {
        if let Some(print) = roster(root) {
            found.push((root.to_path_buf(), print));
        }
    }
    for child in child_folders(root) {
        if let Some(print) = roster(&child) {
            found.push((child, print));
        }
    }
    found
}

/// The immediate child folders of a search root, at most
/// [`MAX_PACKS_PER_ROOT`] of them.
fn child_folders(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut children: Vec<PathBuf> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path())
        .collect();
    // ⚠ Sorted, so two runs on one machine answer in the same order and the bound
    // cuts the same folders.
    children.sort();
    children.truncate(MAX_PACKS_PER_ROOT);
    children
}

/// ⛔ **The cheap pass: names and sizes, no file contents read.**
///
/// Answers `None` when the folder holds no audio, or cannot be walked whole.
#[must_use]
pub fn roster(pack: &Path) -> Option<Print> {
    let entries = walk(pack)?;
    if entries.is_empty() {
        return None;
    }
    Some(Print {
        roster: roster_of(&entries),
        contents: None,
    })
}

/// ⛔⛔ **THE BYTE-FOR-BYTE PASS.**
///
/// ⚠ **Only call this on a pack whose roster already matched somebody.** It reads
/// every audio file in the folder.
///
/// ⚠ **The caller owns the hashing**, and that is deliberate: it is what lets the
/// application decide about caching and locking without this module knowing
/// about either. ▶ The first draft took a `&mut PeakCache`, and the caller held
/// its mutex across the whole pack — minutes, on a lock the browser's waveforms
/// need.
///
/// ⛔ A file that will not read makes the pack **unfingerprintable** rather than
/// merely shorter: skipping it would let two libraries agree by both failing to
/// read the same file.
#[must_use]
pub fn contents(pack: &Path, hash: &mut dyn FnMut(&Path) -> Option<[u8; 32]>) -> Option<Print> {
    let entries = walk(pack)?;
    if entries.is_empty() {
        return None;
    }
    let mut hasher = Sha256::new();
    for entry in &entries {
        let bytes = hash(&entry.path)?;
        hasher.update(entry.relative.as_bytes());
        hasher.update([0]);
        hasher.update(bytes);
    }
    Some(Print {
        roster: roster_of(&entries),
        contents: Some(hex(&hasher.finalize())),
    })
}

/// The cheap digest, over a walk that has already happened.
fn roster_of(entries: &[Entry]) -> String {
    let mut hasher = Sha256::new();
    for entry in entries {
        hasher.update(entry.relative.as_bytes());
        hasher.update([0]);
        hasher.update(entry.size.to_le_bytes());
        hasher.update([0]);
    }
    hex(&hasher.finalize())
}

/// Whether a folder has audio sitting directly in it.
fn holds_audio_directly(at: &Path) -> bool {
    std::fs::read_dir(at).is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            entry.file_type().is_ok_and(|kind| kind.is_file()) && audible(&entry.path())
        })
    })
}

/// Every audio file under a pack, in a stable order.
///
/// ⚠ **Sorted**, because a directory listing comes back in whatever order the
/// file system feels like and that is not the same order on two machines — a
/// digest over an unstable order would produce a false *"you have different
/// packs"*, which is the exact wrong answer for this feature to give.
///
/// ⛔ `None` when the folder cannot be walked whole. ⚠ Answering `Some` with a
/// **truncated** list would be worse than answering nothing: it is a digest that
/// claims to describe a pack it has only seen part of.
fn walk(root: &Path) -> Option<Vec<Entry>> {
    let mut found = BTreeMap::new();
    let mut truncated = false;
    descend(root, root, 0, &mut found, &mut truncated);
    if truncated || found.len() > MAX_FILES {
        return None;
    }
    Some(found.into_values().collect())
}

fn descend(
    root: &Path,
    at: &Path,
    depth: usize,
    found: &mut BTreeMap<String, Entry>,
    truncated: &mut bool,
) {
    if found.len() > MAX_FILES {
        *truncated = true;
        return;
    }
    // ⛔ **Depth is a refusal, not a trim.** ▶ Found by review: stopping quietly
    // at twelve levels meant two libraries identical for twelve levels and
    // different below reported as the same pack — a false *match*, which for a
    // feature about licences is the dangerous direction to fail in.
    if depth > MAX_DEPTH {
        *truncated = true;
        return;
    }
    let Ok(entries) = std::fs::read_dir(at) else {
        // ⚠ A folder that will not open is not an empty folder.
        *truncated = true;
        return;
    };
    for entry in entries.flatten() {
        if found.len() > MAX_FILES {
            *truncated = true;
            return;
        }
        // ⚠ `file_type` does not follow a symlink, so a link to its own parent is
        // one entry rather than a loop.
        let Ok(kind) = entry.file_type() else {
            *truncated = true;
            continue;
        };
        let path = entry.path();
        if kind.is_dir() {
            descend(root, &path, depth + 1, found, truncated);
            continue;
        }
        if !kind.is_file() || !audible(&path) {
            continue;
        }
        // ⛔ Both of these are a refusal, for the same reason the read is: a file
        // silently missing from the roster is a digest describing a pack nobody
        // has.
        let (Ok(meta), Ok(relative)) = (entry.metadata(), path.strip_prefix(root)) else {
            *truncated = true;
            continue;
        };
        let relative = relative
            .components()
            .map(|part| part.as_os_str().to_string_lossy().to_lowercase())
            .collect::<Vec<_>>()
            .join("/");
        found.insert(
            relative.clone(),
            Entry {
                relative,
                size: meta.len(),
                path,
            },
        );
    }
}

/// ⚠ **What the decoder reads**, not what a producer owns — see
/// [`crate::peaks::DECODES`], which is the one module that knows.
///
/// ⛔ The first draft listed six formats. `peaks::scan` refuses everything that
/// is not RIFF/WAVE, so one `.mp3` in a pack made the whole fingerprint fail and
/// left the badge reading *"checking…"* for ever.
fn audible(path: &Path) -> bool {
    path.extension()
        .map(|ext| ext.to_string_lossy().to_lowercase())
        .is_some_and(|ext| crate::peaks::DECODES.contains(&ext.as_str()))
}

/// ⚠ Hex rather than raw bytes: this crosses a data channel as text, and 64
/// characters costs nothing next to keeping it readable.
fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(text, "{byte:02x}");
    }
    text
}
