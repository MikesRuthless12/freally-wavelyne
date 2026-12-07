//! ⛔⛔ **FINDING YOUR OWN COPY OF A SAMPLE SOMEBODY ELSE USED.**
//!
//! ⛔⛔ **Wavelyne is not a way to move sample packs between machines** — owner's
//! rule, 2026-09-07. A room sends the *reference* to a sample and never the
//! sample, so a guest arrives holding a project full of sources with no path on
//! them. This module is the other half of that rule, and it is what makes the
//! rule livable rather than merely correct: a producer who **already owns the
//! same pack** should not have to hunt for anything.
//!
//! ▶ **The match is byte-for-byte.** [`wavelyne_project::AudioSource::sha256`] is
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

use wavelyne_project::{AudioSourceId, Need, Project};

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

/// ⛔ **How many candidates with the right name may be hashed, PER SOURCE.**
///
/// ⚠ Hashing is the expensive half. A name like `kick.wav` appears in every pack
/// a producer owns, so the name narrows the search but does not end it; this
/// bounds what that costs when it narrows badly.
pub const MAX_HASHED: usize = 64;

/// ⛔⛔ **HOW MANY SOURCES ONE SEARCH MAY LOOK FOR AT ALL.**
///
/// ▶ **[`MAX_HASHED`] bounds the work per source, and until this existed nothing
/// bounded the number of sources** — which a peer chooses. A snapshot may carry
/// on the order of half a million `AudioSource` entries within the transport's
/// own 64 MiB ceiling; give each a common file name and a *distinct* pack, and
/// `settle`'s pack ordering picks a different 64 candidates for every one. That
/// is ~10⁷ whole-file SHA-256 reads from one message.
///
/// ⛔ **TASK-116A moved that off the audio thread's lock and said so** — *"off
/// the lock it can no longer silence the audio thread, and it could still spin a
/// core forever."* This is the second half: it can no longer do that either.
///
/// ⚠ **Far above any real project.** A song with more than this many distinct
/// missing samples is not a session anybody is going to rescue by hashing; the
/// panel's *"go and buy these"* list is bounded at twenty as it is.
pub const MAX_WANTED: usize = 512;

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

/// What a search answered, one entry per source it looked for.
pub type Search = BTreeMap<AudioSourceId, Found>;

/// ⛔⛔ **THE SEARCH, LIFTED OUT OF THE PROJECT SO IT NEEDS NO LOCK** —
/// TASK-116A.
///
/// # ⛔⛔ THE BUG THIS TYPE EXISTS TO MAKE UNWRITEABLE
///
/// ▶ Until TASK-116A this module offered one function, `relink(&mut Project,
/// &[PathBuf])`, which read the project, **walked the disk** and wrote the
/// results back. Both of its callers ran it inside `with_session`, which holds
/// the `Project.session` mutex — **and the playback worker takes that same mutex
/// every 20 ms**, while each `PlayRing` holds about 680 ms of audio.
///
/// ⛔ So an adopt that held the lock past ~680 ms starved every ring and the
/// callback rendered **silence**. The walk is bounded at [`MAX_VISITED`] =
/// 200,000 directory entries and [`MAX_HASHED`] = 64 whole-file SHA-256 hashes
/// **per missing source** — and a project with forty missing sources therefore
/// permits 2,560 whole-file hashes, **with the number chosen by whoever sent the
/// snapshot.** ⚠ It is a *remote* denial of service on the audio thread, and it
/// shipped in Phase 9.
///
/// ⚠ **`adopt_snapshot`'s own comment is how it survived** — *"the command is
/// `async`, so the walk is not on the thread the interface waits on"*. That is
/// true of the IPC thread and **false of the mutex**, and the two read alike.
///
/// # ▶ THE SHAPE THAT REPLACES IT
///
/// Three steps, and only the first and last take the lock:
///
/// 1. `Session::adopt_snapshot` / `Session::admit` parse, re-author and rebuild
///    history — **no filesystem** — and hand back one of these.
/// 2. [`Relinkable::search`] walks and hashes **with no lock held**.
/// 3. `Session::apply_relink` writes the answers back under a second short lock.
///
/// ⛔ **`#[must_use]` is the gate.** A caller that adopts and forgets to search
/// is a `clippy -D warnings` error rather than a joiner staring at silent clips,
/// which is the type system doing the job a written rule was doing before.
///
/// ⚠ **The roots travel with the work.** `Session` is what knows where this
/// machine may look, and a `search` that took roots as an argument would let a
/// caller pass different ones than the session was told about.
#[must_use = "a Relinkable that is never searched leaves every missing sample missing —               that is the whole point of TASK-116A"]
#[derive(Debug, Clone, Default)]
pub struct Relinkable {
    wanted: Vec<(AudioSourceId, Need, [u8; 32])>,
    roots: Vec<PathBuf>,
}

impl Relinkable {
    /// ⛔ Everything the walk will need, read out of the project **and nothing
    /// else**. Cheap, and takes no `&mut`.
    pub fn of(project: &Project, roots: Vec<PathBuf>) -> Self {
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
        // ⚠ Roots dropped when there is nothing to look for, so an empty
        // `Relinkable` is empty for one reason rather than two.
        if wanted.is_empty() {
            return Self::default();
        }
        // ⛔⛔ **THE TOTAL, NOT ONLY THE PER-SOURCE COST.** See [`MAX_WANTED`]:
        // the number of missing sources is a hostile peer's to choose, and every
        // one of them costs up to [`MAX_HASHED`] whole-file reads.
        //
        // ⚠ **Truncated rather than refused.** A project really can arrive with
        // more missing samples than this — a producer who owns none of the packs
        // — and refusing to resolve *any* of them would punish the honest case
        // for the hostile one. What is not searched for stays missing **and
        // named**, which is what `room_needs` already reports.
        let mut wanted = wanted;
        wanted.truncate(MAX_WANTED);
        Self { wanted, roots }
    }

    /// Is there anything to look for at all?
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.wanted.is_empty() || self.roots.is_empty()
    }

    /// ⛔⛔ **THE FILESYSTEM HALF. RUN IT WITH NO LOCK HELD.**
    ///
    /// ⚠ **Every bound is carried through unchanged** — [`MAX_VISITED`],
    /// [`MAX_DEPTH`] and [`MAX_HASHED`]. Moving work out of a lock must not drop
    /// the bounds that keep a hostile snapshot finite: off the lock it can no
    /// longer silence the audio thread, and it could still spin a core forever.
    #[must_use]
    pub fn search(&self) -> Search {
        if self.is_empty() {
            return Search::new();
        }

        // ⛔ **One walk for every source, not one walk each.** A library is walked
        // at most once per adopt; the alternative rescans hundreds of thousands
        // of entries per missing sample, which for a project with forty of them
        // is the difference between a moment and a minute.
        let by_name = collect(&self.roots, &self.wanted);

        // ⚠ **And one hash per file, not one per source that names it.** Two
        // missing sources both called `kick.wav` share every candidate, and
        // each would otherwise read all of them again.
        let mut hashed = Hashed::new();
        let mut answers = Search::new();
        for (id, need, hash) in &self.wanted {
            answers.insert(
                *id,
                settle(
                    need.file.as_str(),
                    need.pack.as_deref(),
                    *hash,
                    &by_name,
                    &mut hashed,
                ),
            );
        }
        answers
    }
}

/// ⛔⛔ **POINT EVERY SOURCE THE SEARCH RESOLVED AT THIS MACHINE'S OWN COPY.**
///
/// Answers what happened to each one, so the interface can say *"four samples
/// found, one you need to buy"* rather than leaving a producer with silent clips
/// and no explanation.
///
/// ⚠ **Nothing is written to the log.** `Project::relink_audio` is on the
/// mutation allowlist for exactly this reason: where a machine reads a sample
/// from is that machine's own business, and two producers in one room will
/// resolve the same source to two different paths.
///
/// ⚠ **This is the only half that needs the lock**, and it touches no disk.
pub fn apply(project: &mut Project, found: &Search) {
    for (id, outcome) in found {
        if let Found::Same(path) = outcome {
            project.relink_audio(*id, path.to_string_lossy().into_owned());
        }
    }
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

/// Every candidate one search has hashed, and what it hashed to.
///
/// ⚠ `None` is a file that has no content hash — one that will not read, or
/// that ended before its own header said it should.
type Hashed = BTreeMap<PathBuf, Option<[u8; 32]>>;

/// Which of the same-named files, if any, is the same audio.
fn settle(
    file: &str,
    pack: Option<&str>,
    hash: [u8; 32],
    by_name: &BTreeMap<String, Vec<PathBuf>>,
    hashed: &mut Hashed,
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
        // ⚠ The hash alone, not the drawn shape: `data_sha256` is the same
        // digest `scan` computes, without decoding a sample to throw it away.
        let theirs = *hashed
            .entry(path.clone())
            .or_insert_with(|| wavelyne_explorer::peaks::data_sha256(path).ok().flatten());
        // ⚠ A file that will not read at all is not a near miss — it is a
        // broken file, and reporting it as *"you have a different version"*
        // would send a producer looking for a licence problem they do not have.
        let Some(theirs) = theirs else {
            continue;
        };
        if theirs == hash {
            return Found::Same(path.clone());
        }
        if nearest.is_none() {
            nearest = Some(path.clone());
        }
    }
    nearest.map_or(Found::Absent, Found::Different)
}
