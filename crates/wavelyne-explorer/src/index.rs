//! ⛔⛔ **INDEXING A LIBRARY, AND CACHING THE WAVEFORMS IT FINDS.**
//!
//! ▶ TASK-092. Two things, and they are one module because the second is what
//! the first is *for*: walking a sample library is only worth doing if what it
//! learns survives the walk.
//!
//! ## ⛔ The bar is DETERMINATE, and that is a rule rather than a preference
//!
//! ▶ Build Philosophy § 5, and TASK-092 says it in one line: *"a determinate
//! indexing bar with a file count — **never** an indeterminate spinner."*
//!
//! ⚠ **An indexer knows exactly how many files it has to look at**, because
//! finding them is the first thing it does. A spinner in front of a number the
//! program is holding is not a progress indicator, it is a decision to withhold
//! one — and it is the difference between *"eleven thousand samples, four
//! thousand done"* and *"something is happening, possibly for ever"*.
//!
//! ## ⛔⛔ WHAT WAS ALREADY HERE — and it was the name, not the thing
//!
//! [`crate::peaks`] opens by calling itself *"the waveform peak cache"* and
//! spends four paragraphs on why a cache beats reading the file while drawing.
//! ⛔ **It has no cache in it.** `scan()` reads a file and returns [`Peaks`];
//! nothing stores them, nothing keys them, and nothing survives a restart. The
//! module was named after the feature this one builds.
//!
//! ⚠ ▶ Not the callerless-mechanism defect — a *misnamed* one, which is its
//! quieter cousin: `grep` for a cache found a file that said it was one.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::peaks::Peaks;

/// ⛔⛔ **WHAT MAKES A CACHED WAVEFORM STALE.**
///
/// ▶ TASK-092: *"peaks cached by path + mtime + size."* All three, and each
/// earns its place:
///
/// - **path** — it is what the entry is *about*.
/// - **mtime** — a producer who normalises a sample in an editor gets a file
///   the same size at the same path with different audio in it.
/// - **size** — mtime alone is not enough. A copy, a restore from backup or an
///   `rsync -a` all preserve mtime deliberately, and a truncated download has
///   the mtime of the moment it stopped.
///
/// ⚠ **Deliberately NOT the content hash**, even though [`Peaks::sha256`] has
/// one. Hashing to decide whether to read the file means reading the file,
/// which is the work the cache exists to avoid. The hash answers *"is this the
/// same audio as that?"* across machines; this answers *"has this changed since
/// I looked?"* on one.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct SourceKey {
    /// Where it is.
    pub path: String,
    /// Seconds since the epoch, as the file system reported them.
    ///
    /// ⚠ **`0` when the platform would not say**, which makes the entry
    /// conservatively **stale** rather than wrongly fresh — the same choice
    /// `wavelyne_host::scan::CacheKey` makes, for the same reason.
    #[ts(type = "number")]
    pub modified: u64,
    /// How big it is. ⛔ `number` on the wire: 53 bits is nine petabytes.
    #[ts(type = "number")]
    pub size: u64,
}

impl SourceKey {
    /// Reads the key for a file, or `None` when it cannot be read at all.
    #[must_use]
    pub fn of(path: impl AsRef<Path>) -> Option<Self> {
        let path = path.as_ref();
        // ⛔⛔ SEC-F1 — **the guard BEFORE the stat.** `arrangement_peaks` asks
        // the cache first with a path out of an untrusted `.wavelyne` or a
        // peer's op, and on Windows `metadata` on `\\attacker\share\x.wav` is
        // itself the SMB request that leaks the producer's NetNTLMv2 exchange.
        // ⚠ The same rule `peaks::open_wave` opens with, asked first.
        if !crate::peaks::is_local_file(path) {
            return None;
        }
        let meta = std::fs::metadata(path).ok()?;
        if !meta.is_file() {
            return None;
        }
        let modified = meta
            .modified()
            .ok()
            .and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |since| since.as_secs());
        Some(Self {
            path: path.to_string_lossy().into_owned(),
            modified,
            size: meta.len(),
        })
    }
}

/// ⛔ **How many waveforms the cache will hold.**
///
/// ⚠ **A bound against a library, not against a producer.** A sample folder of
/// forty thousand one-shots is ordinary; forty thousand cached waveforms at
/// [`crate::peaks::MAX_PEAKS`] buckets each is not something to hold in memory
/// or write to a disk on every change. The oldest-used entries go first.
///
/// ⚠ **Measured against what it protects**: an entry is two `Vec<u8>` of at
/// most `MAX_PEAKS`, so 4 096 entries is bounded by a few tens of megabytes and
/// covers every folder a producer browses in a session several times over.
pub const MAX_CACHED: usize = 4_096;

/// ⛔⛔ **THE PEAK CACHE — the thing `peaks.rs` is named after.**
///
/// ⚠ **A `BTreeMap`, so what is written to disk is in a stable order.** A
/// `HashMap` would serialise differently run to run, which turns every save
/// into a whole-file rewrite and makes a diff of the document meaningless.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeakCache {
    entries: BTreeMap<String, Entry>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Entry {
    key: SourceKey,
    peaks: Peaks,
    /// ⚠ A counter rather than a timestamp: it only has to *order* uses, and a
    /// clock that goes backwards over a DST change would reorder them.
    used: u64,
}

impl PeakCache {
    /// Nothing cached yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// How many waveforms it is holding.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether it is holding none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// ⛔⛔ **THE CACHED WAVEFORM FOR THIS FILE *AS IT IS NOW*.**
    ///
    /// ⚠ **`None` for a file that has changed**, which is the whole point: an
    /// entry whose stored key differs from the file's current one is not a
    /// slightly-old answer, it is an answer about a different file. Serving it
    /// would draw one sample's waveform over another's audio.
    pub fn get(&mut self, path: impl AsRef<Path>) -> Option<&Peaks> {
        let now = SourceKey::of(path.as_ref())?;
        // ⚠ **Staleness is decided before the mutable borrow**, so the drop and
        // the hit are not two live borrows of the same map.
        let stale = self
            .entries
            .get(&now.path)
            .is_some_and(|entry| entry.key != now);
        if stale {
            // ⚠ **Dropped rather than kept.** A stale entry that is left in
            // place is a slot that can never be hit and never be evicted.
            self.entries.remove(&now.path);
            return None;
        }
        // ⛔ Gemini's review, B-21: a hit is the newest use, as an insert is (the highest count
        // plus one), never its own count plus one, which left the waveform just looked at to be
        // evicted ahead of files nobody had touched since.
        let newest = self
            .entries
            .values()
            .map(|entry| entry.used)
            .max()
            .unwrap_or(0);
        let entry = self.entries.get_mut(&now.path)?;
        if entry.used < newest {
            entry.used = newest.saturating_add(1);
        }
        Some(&entry.peaks)
    }

    /// Remembers a waveform against the file's key as it is right now.
    pub fn insert(&mut self, path: impl AsRef<Path>, peaks: Peaks) {
        let Some(key) = SourceKey::of(path.as_ref()) else {
            return;
        };
        let used = self
            .entries
            .values()
            .map(|entry| entry.used)
            .max()
            .unwrap_or(0)
            + 1;
        self.entries
            .insert(key.path.clone(), Entry { key, peaks, used });
        self.evict();
    }

    /// ⛔ **Forget one file**, for a producer who has removed the folder it was
    /// in — see `Roots::forget`.
    pub fn forget(&mut self, path: &str) {
        self.entries.remove(path);
    }

    /// ⚠ **Least-recently-used, and it is a loop rather than one drop.** A
    /// cache read from a document may arrive over the bound; dropping a single
    /// entry per insert would take thousands of inserts to come back under it.
    fn evict(&mut self) {
        while self.entries.len() > MAX_CACHED {
            let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.used)
                .map(|(path, _)| path.clone())
            else {
                break;
            };
            self.entries.remove(&oldest);
        }
    }

    /// ⛔ **Read a stored cache, clamped on the way in.**
    ///
    /// ⚠ Truncated on read and **not written back**, the same rule
    /// `Roots::from_stored` follows and for the same reason.
    #[must_use]
    pub fn from_stored(mut stored: Self) -> Self {
        stored.evict();
        stored
    }
}

/// ⛔⛔ **WHAT AN INDEXING PASS IS DOING, AND IT IS ALWAYS A NUMBER.**
///
/// ▶ TASK-092: *"a determinate indexing bar with a file count — never an
/// indeterminate spinner."*
///
/// ⚠ **`total` is set before any work is done**, because the walk that finds
/// the files is separate from the reads that index them. That ordering is what
/// makes the bar honest from its first frame instead of growing its own
/// denominator as it goes — which reads as a bar that keeps going backwards.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Indexing {
    /// How many files have been looked at.
    pub done: u32,
    /// How many there are. ⛔ Never zero while indexing — see [`Self::start`].
    pub total: u32,
    /// ⚠ **The name, not the path.** A progress line is read at a glance and a
    /// full Windows path pushes the number off the end of it.
    pub current: String,
}

impl Indexing {
    /// ⛔ **Begin a pass over a known number of files.**
    #[must_use]
    pub fn start(total: usize) -> Self {
        Self {
            done: 0,
            total: u32::try_from(total).unwrap_or(u32::MAX),
            current: String::new(),
        }
    }

    /// One file looked at.
    pub fn advance(&mut self, name: &str) {
        self.done = self.done.saturating_add(1).min(self.total);
        self.current = name.to_owned();
    }

    /// ⛔ **How far through, 0…1.**
    ///
    /// ⚠ **An empty pass is DONE, not zero.** `0 / 0` drawn as an empty bar is
    /// a pass that looks stuck; there was nothing to do and it is finished.
    ///
    /// ⚠ Test-only: the page draws the bar from `done` and `total` itself, and
    /// this is the rule the tests below hold the counter to.
    #[cfg(test)]
    #[must_use]
    pub fn progress(&self) -> f64 {
        if self.total == 0 {
            return 1.0;
        }
        f64::from(self.done) / f64::from(self.total)
    }

    /// Whether every file has been looked at. ⚠ Test-only, like [`Self::progress`].
    #[cfg(test)]
    #[must_use]
    pub fn finished(&self) -> bool {
        self.done >= self.total
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peaks(marker: u8) -> Peaks {
        Peaks {
            frames_per_peak: 512,
            frames: 48_000,
            channels: 2,
            sample_rate: 48_000,
            low: vec![marker],
            high: vec![255 - marker],
            rms: vec![marker],
            truncated: false,
            sha256: Vec::new(),
        }
    }

    /// A real file, so the metadata the key reads is real too.
    struct Scratch(std::path::PathBuf);

    impl Scratch {
        fn new(name: &str, bytes: &[u8]) -> Self {
            let path = std::env::temp_dir().join(format!("wavelyne-index-{name}"));
            let _ = std::fs::remove_file(&path);
            std::fs::write(&path, bytes).expect("wrote");
            Self(path)
        }

        fn rewrite(&self, bytes: &[u8]) {
            std::fs::write(&self.0, bytes).expect("rewrote");
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    #[test]
    fn a_cached_waveform_comes_back_for_an_unchanged_file() {
        let file = Scratch::new("hit.wav", b"aaaa");
        let mut cache = PeakCache::new();

        cache.insert(&file.0, peaks(7));

        assert_eq!(cache.get(&file.0).map(|p| p.low.clone()), Some(vec![7]));
    }

    #[test]
    fn a_file_whose_size_changed_is_not_served_from_the_cache() {
        // ⛔ The plain case: the file is different, so the waveform is.
        let file = Scratch::new("resized.wav", b"aaaa");
        let mut cache = PeakCache::new();
        cache.insert(&file.0, peaks(7));

        file.rewrite(b"aaaaaaaaaaaa");

        assert!(
            cache.get(&file.0).is_none(),
            "a resized file was served its old waveform"
        );
    }

    #[test]
    fn a_stale_entry_is_dropped_rather_than_left_to_rot() {
        // ⚠ A stale entry left in place is a slot that can never be hit and
        // never be evicted — it just makes the cache smaller for ever.
        let file = Scratch::new("dropped.wav", b"aaaa");
        let mut cache = PeakCache::new();
        cache.insert(&file.0, peaks(7));
        assert_eq!(cache.len(), 1);

        file.rewrite(b"aaaaaaaaaaaa");
        let _ = cache.get(&file.0);

        assert_eq!(cache.len(), 0, "the stale entry survived being missed");
    }

    /// ⛔⛔ **SEC-F1: A PATH THAT IS NOT A LOCAL FILE IS NEVER STAT'ED.**
    ///
    /// ▶ `arrangement_peaks` asks this cache first, with a path straight out of
    /// an untrusted `.wavelyne` or a peer's op. `SourceKey::of` used to call
    /// `fs::metadata` on it before anything looked at what it named — and on
    /// Windows a stat of `\\attacker\share\x.wav` is enough for the SMB
    /// redirector to hand over the producer's NetNTLMv2 exchange.
    ///
    /// ⚠ **Proved with the device namespace, which reaches a REAL local file.**
    /// `\\.\C:\…\x.wav` is refused by `peaks::local_file` exactly as UNC is, but
    /// unlike an attacker's share it answers — so a key coming back for it can
    /// only mean the metadata call was made, and `None` can only mean the guard
    /// stopped it first.
    #[cfg(windows)]
    #[test]
    fn a_path_that_is_not_a_local_file_is_never_stated() {
        let file = Scratch::new("device-namespace.wav", b"aaaa");
        let device = std::path::PathBuf::from(format!(r"\\.\{}", file.0.display()));
        assert!(
            std::fs::metadata(&device).is_ok(),
            "precondition: {} must reach the scratch file, or this test proves nothing",
            device.display()
        );

        assert!(
            SourceKey::of(&device).is_none(),
            "⛔ {} was stat'ed — a UNC path would have been too",
            device.display()
        );
        let mut cache = PeakCache::new();
        cache.insert(&device, peaks(3));
        assert_eq!(cache.len(), 0, "a non-local path was keyed and cached");
        assert!(cache.get(&device).is_none());

        // ⚠ And an attacker's share is refused the same way.
        assert!(SourceKey::of(r"\\attacker.example.com\share\take.wav").is_none());
    }

    /// ⛔ Gemini's review (2026-12-01), B-21: a hit added one to its own count while an insert
    /// took the highest count plus one, so the waveform just looked at could be the next evicted,
    /// ahead of files nobody had touched since.
    #[test]
    fn a_waveform_just_looked_at_is_the_most_recently_used() {
        let (a, b, c) = (
            Scratch::new("lru-a.wav", b"aaaa"),
            Scratch::new("lru-b.wav", b"bbbb"),
            Scratch::new("lru-c.wav", b"cccc"),
        );
        let mut cache = PeakCache::new();
        for (file, marker) in [(&a, 1), (&b, 2), (&c, 3)] {
            cache.insert(&file.0, peaks(marker));
        }
        assert!(cache.get(&a.0).is_some());
        let used = |file: &Scratch| {
            let key = SourceKey::of(&file.0)
                .map(|key| key.path)
                .unwrap_or_default();
            cache.entries.get(&key).map_or(0, |entry| entry.used)
        };
        assert!(
            used(&a) > used(&b) && used(&a) > used(&c),
            "the file just looked at is not the most recent: a {}, b {}, c {}",
            used(&a),
            used(&b),
            used(&c)
        );
    }

    #[test]
    fn a_file_that_is_gone_is_a_miss_rather_than_a_panic() {
        let mut cache = PeakCache::new();
        let path = std::env::temp_dir().join("wavelyne-index-never-existed.wav");
        cache.insert(&path, peaks(1));
        assert!(cache.get(&path).is_none());
    }

    #[test]
    fn the_cache_is_bounded_and_drops_the_least_used_first() {
        let mut cache = PeakCache::new();
        // ⚠ Synthetic entries: a real file per slot would be `MAX_CACHED` real
        // writes to prove a constant.
        for n in 0..MAX_CACHED + 16 {
            cache.entries.insert(
                format!("/library/{n}.wav"),
                Entry {
                    key: SourceKey {
                        path: format!("/library/{n}.wav"),
                        modified: 1,
                        size: 1,
                    },
                    peaks: peaks(1),
                    // ⚠ Ascending, so the LOWEST-numbered are the least used
                    // and must be the ones that go.
                    used: n as u64,
                },
            );
        }
        cache.evict();

        assert_eq!(cache.len(), MAX_CACHED);
        assert!(
            !cache.entries.contains_key("/library/0.wav"),
            "the least-used entry survived eviction"
        );
        assert!(
            cache
                .entries
                .contains_key(&format!("/library/{}.wav", MAX_CACHED + 15)),
            "the most-used entry was evicted"
        );
    }

    #[test]
    fn a_stored_cache_over_the_bound_is_clamped_on_read() {
        let mut over = PeakCache::new();
        for n in 0..MAX_CACHED + 50 {
            over.entries.insert(
                format!("/library/{n}.wav"),
                Entry {
                    key: SourceKey {
                        path: format!("/library/{n}.wav"),
                        modified: 1,
                        size: 1,
                    },
                    peaks: peaks(1),
                    used: n as u64,
                },
            );
        }

        assert_eq!(PeakCache::from_stored(over).len(), MAX_CACHED);
    }

    // ── The bar, and it is never a spinner ────────────────────────────────

    #[test]
    fn indexing_knows_its_total_before_it_starts() {
        // ⛔⛔ **The whole of TASK-092's progress rule.** A bar whose
        // denominator grows as it goes reads as one that keeps going backwards.
        let progress = Indexing::start(1_200);

        assert_eq!(progress.total, 1_200);
        assert_eq!(progress.done, 0);
        assert!((progress.progress() - 0.0).abs() < 1e-9);
        assert!(!progress.finished());
    }

    #[test]
    fn it_counts_files_and_names_the_one_it_is_on() {
        let mut progress = Indexing::start(3);
        progress.advance("kick_01.wav");

        assert_eq!(progress.done, 1);
        assert_eq!(progress.current, "kick_01.wav");
        assert!((progress.progress() - 1.0 / 3.0).abs() < 1e-9);
    }

    #[test]
    fn it_cannot_run_past_its_own_total() {
        // ⚠ A bar that reads 41 of 40 is a bar nobody believes again.
        let mut progress = Indexing::start(2);
        for _ in 0..10 {
            progress.advance("x.wav");
        }
        assert_eq!(progress.done, 2);
        assert!((progress.progress() - 1.0).abs() < 1e-9);
        assert!(progress.finished());
    }

    #[test]
    fn an_empty_pass_is_finished_rather_than_stuck_at_zero() {
        // ⚠ `0 / 0` drawn as an empty bar looks like a pass that never moved.
        let progress = Indexing::start(0);
        assert!((progress.progress() - 1.0).abs() < 1e-9);
        assert!(progress.finished());
    }
}
