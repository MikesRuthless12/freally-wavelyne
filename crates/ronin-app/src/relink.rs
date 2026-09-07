//! ⛔⛔ **FINDING YOUR OWN COPY OF A SAMPLE SOMEBODY ELSE USED.**
//!
//! ⛔⛔ **Ronin is not a way to move sample packs between machines** — owner's
//! rule, 2026-09-07. A room sends the *reference* to a sample and never the
//! sample, so a guest arrives holding a project full of sources with no path on
//! them. This module is the other half of that rule, and it is what makes the
//! rule livable rather than merely correct: a producer who **already owns the
//! same pack** should not have to hunt for anything.
//!
//! ▶ **The match is byte-for-byte.** [`ronin_project::AudioSource::sha256`] is
//! the content hash of the audio the other machine used. A candidate here is
//! accepted only when its own hash is equal, so *"the same pack"* means the same
//! bytes and not the same file name. ⚠ A pack re-released at a different bit
//! depth is a **different** pack by this test, and that is the answer a producer
//! wants: it is why their mix sounds different.
//!
//! ## ⛔ Why this cannot become a transfer, however it is asked for
//!
//! A hash is not proof of possession, because the hash is exactly what the far
//! side would have to be told in order to look. A peer who owns nothing can echo
//! back the hash it was just sent and claim a match. Proving possession needs a
//! challenge — a nonce, and a digest over the nonce **and the file's bytes**,
//! which only a holder can compute. ⚠ **And a peer that can pass that challenge
//! already has the file**, so there is nothing left to send. The two states are
//! exclusive: either the bytes are already there, or they must be bought. This
//! module implements the first and names the second.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ronin_project::{AudioSourceId, Need, Project};

/// ⛔ **How many files a single search may look at.**
///
/// ⚠ A producer may have 128 roots holding hundreds of thousands of samples, and
/// this runs when a project is adopted — on the thread the page is waiting on.
/// The bound is generous enough for a real library and finite enough that a
/// pathological one (a root pointed at `C:\`) cannot hang the join.
pub const MAX_VISITED: usize = 200_000;

/// ⛔ **How deep into a root the walk goes.**
///
/// ⚠ Sample packs nest — `Vendor / Pack / Kits / 808s / kick.wav` is ordinary —
/// but nothing legitimate is forty deep, and a symlink loop is.
pub const MAX_DEPTH: usize = 12;

/// ⛔ **How many candidates with the right name may be hashed.**
///
/// ⚠ Hashing is the expensive half. A name like `kick.wav` appears in every pack
/// a producer owns, so the name narrows the search but does not end it; this
/// bounds what that costs when it narrows badly.
pub const MAX_HASHED: usize = 64;

/// What a search found for one source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// ⛔ A file on this machine whose **bytes are identical**. The clip plays.
    Same(PathBuf),
    /// ⚠ A file with the right name whose bytes are **not** the same.
    ///
    /// ⛔ Deliberately not accepted, and deliberately not silent. A producer with
    /// a different release of the pack hears a different record than everybody
    /// else in the room and has no way to know why — so it is reported, with the
    /// path, and they decide.
    Different(PathBuf),
    /// Nothing of that name is anywhere in this library. It has to be obtained.
    Absent,
}

/// ⛔⛔ **POINT EVERY MISSING SOURCE AT THIS MACHINE'S OWN COPY.**
///
/// Answers what happened to each one, so the interface can say *"four samples
/// found, one you need to buy"* rather than leaving a producer with silent clips
/// and no explanation.
///
/// ⚠ **Nothing is written to the log.** `Project::relink_audio` is on the
/// mutation allowlist for exactly this reason: where a machine reads a sample
/// from is that machine's own business, and two producers in one room will
/// resolve the same source to two different paths.
pub fn relink(project: &mut Project, roots: &[PathBuf]) -> BTreeMap<AudioSourceId, Found> {
    let wanted: Vec<(AudioSourceId, Need, [u8; 32])> = project
        .missing_audio()
        .into_iter()
        .filter_map(|source| {
            source
                .need
                .clone()
                .map(|need| (source.id, need, source.sha256))
        })
        .collect();
    if wanted.is_empty() {
        return BTreeMap::new();
    }

    // ⛔ **One walk for every source, not one walk each.** A library is walked at
    // most once per adopt; the alternative rescans hundreds of thousands of
    // entries per missing sample, which for a project with forty of them is the
    // difference between a moment and a minute.
    let by_name = collect(roots, &wanted);

    let mut answers = BTreeMap::new();
    for (id, need, hash) in wanted {
        let found = settle(need.file.as_str(), need.pack.as_deref(), hash, &by_name);
        if let Found::Same(path) = &found {
            project.relink_audio(id, path.to_string_lossy().into_owned());
        }
        answers.insert(id, found);
    }
    answers
}

/// Every path in the library whose file name is one somebody is looking for.
///
/// ⚠ Keyed by the **lower-cased** name: Windows and macOS are case-insensitive
/// and a producer who renamed a folder on one and synced it to the other should
/// not lose the match over it.
fn collect(
    roots: &[PathBuf],
    wanted: &[(AudioSourceId, Need, [u8; 32])],
) -> BTreeMap<String, Vec<PathBuf>> {
    let names: std::collections::BTreeSet<String> = wanted
        .iter()
        .map(|(_, need, _)| need.file.to_lowercase())
        .collect();

    let mut found: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
    let mut visited = 0_usize;
    for root in roots {
        walk(root, 0, &names, &mut found, &mut visited);
        if visited >= MAX_VISITED {
            break;
        }
    }
    found
}

fn walk(
    directory: &Path,
    depth: usize,
    names: &std::collections::BTreeSet<String>,
    found: &mut BTreeMap<String, Vec<PathBuf>>,
    visited: &mut usize,
) {
    if depth > MAX_DEPTH || *visited >= MAX_VISITED {
        return;
    }
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        if *visited >= MAX_VISITED {
            return;
        }
        *visited += 1;
        let path = entry.path();
        // ⚠ `file_type` rather than `metadata`: it does not follow a symlink, so
        // a link pointing at its own parent is one entry rather than a loop.
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            walk(&path, depth + 1, names, found, visited);
        } else if kind.is_file() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if names.contains(&name) {
                found.entry(name).or_default().push(path);
            }
        }
    }
}

/// Which of the same-named files, if any, is the same audio.
fn settle(
    file: &str,
    pack: Option<&str>,
    hash: [u8; 32],
    by_name: &BTreeMap<String, Vec<PathBuf>>,
) -> Found {
    let Some(candidates) = by_name.get(&file.to_lowercase()) else {
        return Found::Absent;
    };

    // ⚠ **The pack name only orders the search, it never decides it.** A producer
    // who put the pack in a folder of their own naming still matches on bytes;
    // trying their folder first just means the common case hashes one file.
    let mut ordered: Vec<&PathBuf> = candidates.iter().collect();
    if let Some(pack) = pack.map(str::to_lowercase) {
        ordered.sort_by_key(|path| {
            let same = path
                .parent()
                .and_then(Path::file_name)
                .map(|p| p.to_string_lossy().to_lowercase() == pack);
            !same.unwrap_or(false)
        });
    }

    let mut nearest = None;
    for path in ordered.into_iter().take(MAX_HASHED) {
        match ronin_explorer::peaks::scan(path) {
            Ok(peaks) if peaks.sha256.len() == 32 => {
                let mut theirs = [0_u8; 32];
                theirs.copy_from_slice(&peaks.sha256);
                if theirs == hash {
                    return Found::Same(path.clone());
                }
                if nearest.is_none() {
                    nearest = Some(path.clone());
                }
            }
            // ⚠ A file that will not read at all is not a near miss — it is a
            // broken file, and reporting it as *"you have a different version"*
            // would send a producer looking for a licence problem they do not
            // have.
            _ => {}
        }
    }
    nearest.map_or(Found::Absent, Found::Different)
}
