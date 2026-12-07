//! ⛔⛔ **THE SCAN** — every sound and loop under the explorer's folders printed on a pool of
//! its own threads, never the window's or the audio thread's (TASK-485).
//!
//! 1. **The walk** finds every file first, so the bar is a number from its first frame
//!    (TASK-092's rule: a determinate bar, never a spinner). It does not follow links or
//!    junctions — a folder that points back at its parent would never end — and it is bounded
//!    ([`MAX_FILES`], [`MAX_DEPTH`]).
//! 2. **The workers** (named `find-similar-N`) take files off one cursor, skip any the index
//!    already holds as they are now, and print the rest. ⚠ One file in hand per worker, and
//!    a bounded channel to the writer: memory is bounded by the pool, not the library.
//! 3. **The writer** (the thread that called [`scan`]) puts each print in the index, in
//!    batches, and moves the bar.
//! 4. **When the walk is done** the index drops every file it did not find again — deleted,
//!    or under a folder the producer took away. One index, kept fresh.
//!
//! ⛔ **Cancel stops it within a file** per worker (NFR-007's 250 ms on one-shots).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Mutex};

use serde::Serialize;
use ts_rs::TS;

use super::store::{Entry, Index};
use super::{print_path, FileKind, Print};
use crate::index::{Indexing, SourceKey};

/// ⛔ The most files one walk collects.
pub const MAX_FILES: usize = 1_000_000;

/// ⛔ The deepest a walk goes below a root.
pub const MAX_DEPTH: usize = 24;

/// How many prints the writer takes per lock of the index.
const BATCH: usize = 64;

/// ⛔⛔ **WALK THE ROOTS** for every file Find Similar reads, sorted. ⚠ Links are not followed
/// and a root that is not a local folder is not walked at all (SEC-F1).
#[must_use]
pub fn walk(roots: &[PathBuf], cancel: &AtomicBool) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut stack: Vec<(PathBuf, usize)> = roots
        .iter()
        .filter(|root| crate::peaks::is_local_file(root))
        .map(|root| (root.clone(), 0))
        .collect();
    while let Some((folder, depth)) = stack.pop() {
        if cancel.load(Ordering::Relaxed) || files.len() >= MAX_FILES {
            break;
        }
        // ⚠ Two roots that overlap are walked once.
        if !seen.insert(folder.clone()) {
            continue;
        }
        let Ok(listing) = std::fs::read_dir(&folder) else {
            continue;
        };
        for item in listing.flatten() {
            let Ok(kind) = item.file_type() else {
                continue;
            };
            // ⛔ Never a link or a junction: `is_symlink` is true for both on Windows.
            if kind.is_symlink() {
                continue;
            }
            let path = item.path();
            if kind.is_dir() {
                if depth < MAX_DEPTH {
                    stack.push((path, depth + 1));
                }
            } else if kind.is_file() && FileKind::of(&path).is_some() {
                files.push(path);
                if files.len() >= MAX_FILES {
                    break;
                }
            }
        }
    }
    files.sort();
    files.dedup();
    files
}

/// ⛔⛔ **WHAT THE INDEX HOLDS, AND WHETHER A SCAN IS RUNNING** — the panel's line and bar.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct SimilarIndexState {
    /// The bar, while a scan runs (a number, never a spinner); `None` when none is.
    pub scanning: Option<Indexing>,
    /// Sounds with a print.
    pub sounds: u32,
    /// Loops with a print.
    pub loops: u32,
    /// Files with none (unreadable, silent, empty).
    pub unprinted: u32,
}

impl SimilarIndexState {
    /// The counts of an index, and the bar if one is running.
    #[must_use]
    pub fn of(index: &Index, scanning: Option<Indexing>) -> Self {
        let mut state = Self {
            scanning,
            ..Self::default()
        };
        for entry in index.entries() {
            let slot = match entry.print {
                Print::Audio(_) => &mut state.sounds,
                Print::Midi(_) => &mut state.loops,
                Print::Unprinted(_) => &mut state.unprinted,
            };
            *slot = slot.saturating_add(1);
        }
        state
    }
}

/// ⛔ **What a scan did.**
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScanReport {
    /// Files the walk found.
    pub files: usize,
    /// Files printed (new or changed).
    pub read: usize,
    /// Files the index already held as they are.
    pub fresh: usize,
    /// Files with no print (unreadable, silent, empty).
    pub unprinted: usize,
    /// Files dropped from the index because the walk no longer found them.
    pub dropped: usize,
    /// ⚠ The names of the threads that printed — every one a worker's.
    pub threads: Vec<String>,
    /// Whether it was cancelled before the end.
    pub cancelled: bool,
}

/// ⛔⛔ **PRINT `files` INTO THE INDEX ON `jobs` WORKERS**, the bar moved as each is done.
///
/// ⚠ Blocks until the pool is done: call it from a thread of its own (the app's scan thread),
/// never the window's. ⚠ `forget_missing` drops the entries the walk did not find — true for
/// a walk of every root, false for a scan of a chosen list.
pub fn scan(
    index: &Mutex<Index>,
    files: &[PathBuf],
    jobs: usize,
    cancel: &AtomicBool,
    progress: &Mutex<Indexing>,
    forget_missing: bool,
) -> ScanReport {
    if let Ok(mut bar) = progress.lock() {
        *bar = Indexing::start(files.len());
    }
    let cursor = AtomicUsize::new(0);
    let (send, receive) = mpsc::sync_channel::<Worked>(256);
    let jobs = jobs.clamp(1, files.len().max(1));
    let mut report = ScanReport {
        files: files.len(),
        ..ScanReport::default()
    };
    std::thread::scope(|scope| {
        for worker in 0..jobs {
            let send = send.clone();
            let cursor = &cursor;
            // ⚠ A thread the system would not give is one fewer worker, not a failure: the
            // others take its files.
            let _ = std::thread::Builder::new()
                .name(format!("find-similar-{worker}"))
                .spawn_scoped(scope, move || work(index, files, cursor, cancel, &send));
        }
        drop(send);
        write(index, &receive, progress, &mut report);
    });
    report.cancelled = cancel.load(Ordering::Relaxed);
    if forget_missing && !report.cancelled {
        let found: HashSet<String> = files
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        if let Ok(mut held) = index.lock() {
            let before = held.len();
            held.retain(|entry| found.contains(&entry.key.path));
            report.dropped = before - held.len();
        }
    }
    report.threads.sort();
    report.threads.dedup();
    report
}

/// What a worker hands the writer.
enum Worked {
    /// A file printed.
    Printed(Entry, String),
    /// A file the index already held as it is, or one that vanished between the walk and now.
    Passed(String),
}

/// One worker: files off the cursor until there are none, or the scan is cancelled.
fn work(
    index: &Mutex<Index>,
    files: &[PathBuf],
    cursor: &AtomicUsize,
    cancel: &AtomicBool,
    send: &mpsc::SyncSender<Worked>,
) {
    let name = std::thread::current().name().unwrap_or("").to_owned();
    loop {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        let at = cursor.fetch_add(1, Ordering::Relaxed);
        let Some(path) = files.get(at) else {
            return;
        };
        let worked = match SourceKey::of(path) {
            Some(key) if !index.lock().is_ok_and(|held| held.is_fresh(&key)) => {
                let print = print_path(path);
                Worked::Printed(Entry { key, print }, name.clone())
            }
            _ => Worked::Passed(file_name(path)),
        };
        if send.send(worked).is_err() {
            return;
        }
    }
}

/// The writer: prints into the index in batches, the bar moved per file.
fn write(
    index: &Mutex<Index>,
    receive: &mpsc::Receiver<Worked>,
    progress: &Mutex<Indexing>,
    report: &mut ScanReport,
) {
    let mut batch: Vec<Entry> = Vec::with_capacity(BATCH);
    let flush = |batch: &mut Vec<Entry>| {
        if batch.is_empty() {
            return;
        }
        if let Ok(mut held) = index.lock() {
            for entry in batch.drain(..) {
                held.insert(entry);
            }
        }
    };
    for worked in receive {
        let name = match worked {
            Worked::Printed(entry, thread) => {
                report.read += 1;
                if matches!(entry.print, Print::Unprinted(_)) {
                    report.unprinted += 1;
                }
                if !report.threads.contains(&thread) {
                    report.threads.push(thread);
                }
                let name = file_name(Path::new(&entry.key.path));
                batch.push(entry);
                if batch.len() >= BATCH {
                    flush(&mut batch);
                }
                name
            }
            Worked::Passed(name) => {
                report.fresh += 1;
                name
            }
        };
        if let Ok(mut bar) = progress.lock() {
            bar.advance(&name);
        }
    }
    flush(&mut batch);
}

/// A path's file name, for the bar.
fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join("wavelyne-find-similar-scan")
            .join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A float `.wav` of a decaying tone.
    fn wave(path: &Path, hz: f32) {
        let frames = 11_025_u32;
        let mut data = Vec::new();
        for n in 0..frames {
            #[allow(clippy::cast_precision_loss)]
            let t = n as f32 / 22_050.0;
            let s = 0.5 * (std::f32::consts::TAU * hz * t).sin() * (-t * 6.0).exp();
            data.extend_from_slice(&s.to_le_bytes());
        }
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16_u32.to_le_bytes());
        out.extend_from_slice(&3_u16.to_le_bytes());
        out.extend_from_slice(&1_u16.to_le_bytes());
        out.extend_from_slice(&22_050_u32.to_le_bytes());
        out.extend_from_slice(&(22_050_u32 * 4).to_le_bytes());
        out.extend_from_slice(&4_u16.to_le_bytes());
        out.extend_from_slice(&32_u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&data);
        std::fs::write(path, out).unwrap();
    }

    #[test]
    fn the_walk_finds_sounds_and_loops_and_nothing_else() {
        let root = scratch("walk");
        std::fs::create_dir_all(root.join("deep/deeper")).unwrap();
        std::fs::write(root.join("a.wav"), b"x").unwrap();
        std::fs::write(root.join("deep/b.mid"), b"x").unwrap();
        std::fs::write(root.join("deep/deeper/c.WAV"), b"x").unwrap();
        std::fs::write(root.join("deep/notes.txt"), b"x").unwrap();
        let files = walk(&[root.clone(), root.join("deep")], &AtomicBool::new(false));
        let names: Vec<String> = files.iter().map(|p| file_name(p)).collect();
        assert_eq!(names.len(), 3, "{names:?}");
        assert!(names.iter().all(|n| n != "notes.txt"));
    }

    #[test]
    fn a_scan_prints_on_its_workers_and_skips_what_it_holds() {
        let root = scratch("pool");
        for (n, hz) in [220.0, 330.0, 440.0, 550.0].iter().enumerate() {
            wave(&root.join(format!("tone-{n}.wav")), *hz);
        }
        let index = Mutex::new(Index::new());
        let bar = Mutex::new(Indexing::default());
        let files = walk(std::slice::from_ref(&root), &AtomicBool::new(false));
        let caller = std::thread::current().name().map(str::to_owned);

        let first = scan(&index, &files, 2, &AtomicBool::new(false), &bar, true);
        assert_eq!((first.files, first.read, first.fresh), (4, 4, 0));
        assert!(
            first.threads.iter().all(|t| t.starts_with("find-similar-")),
            "a file was printed off the pool: {:?}",
            first.threads
        );
        assert!(caller.is_none_or(|c| !first.threads.contains(&c)));
        let held = bar.lock().unwrap().clone();
        assert_eq!((held.done, held.total), (4, 4), "the bar did not finish");

        // ⛔ Nothing changed: nothing is read again.
        let second = scan(&index, &files, 2, &AtomicBool::new(false), &bar, true);
        assert_eq!((second.read, second.fresh), (0, 4));

        // ⛔ A file gone is dropped from the index.
        std::fs::remove_file(root.join("tone-0.wav")).unwrap();
        let files = walk(&[root], &AtomicBool::new(false));
        let third = scan(&index, &files, 2, &AtomicBool::new(false), &bar, true);
        assert_eq!(third.dropped, 1);
        assert_eq!(index.lock().unwrap().len(), 3);
    }

    #[test]
    fn a_cancelled_scan_stops_and_forgets_nothing() {
        let root = scratch("cancel");
        for n in 0..6 {
            wave(&root.join(format!("tone-{n}.wav")), 200.0 + 50.0 * n as f32);
        }
        let index = Mutex::new(Index::new());
        let files = walk(&[root], &AtomicBool::new(false));
        let report = scan(
            &index,
            &files,
            2,
            &AtomicBool::new(true),
            &Mutex::new(Indexing::default()),
            true,
        );
        assert!(report.cancelled);
        assert_eq!(report.read, 0);
    }
}
