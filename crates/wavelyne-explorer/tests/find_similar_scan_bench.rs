//! ⛔⛔ **`@perf.doppel-scan` — FIND SIMILAR'S SCAN, TIMED AND WEIGHED** (TASK-485's Verify;
//! Freally Doppel's NFR-001 and NFR-003).
//!
//! - **10,000 files under 60 s, cold**: the first 10,000 sounds of the corpus (TASK-486 —
//!   one-shots and loops at 44.1 kHz, 16-bit, most of them, about 0.7 s on average), scanned
//!   into an EMPTY index by the real scan on its pool. ⚠ *Cold* is the index's: nothing printed
//!   before. The files themselves were just written, so the operating system's cache is warm —
//!   a first scan off a spinning disk is slower, and says so in the panel's bar, not here.
//! - **Under 1.5 GB at 100,000**: those 10,000 prints carried ten times over (each under its own
//!   path), the inverted lists built, and every allocation the index owns counted
//!   ([`Index::heap_bytes`]) — what the index holds in memory when a search runs.
//!
//! ⚠ **A wall-clock benchmark**, so `#[ignore]`d from the lanes (it would time its neighbours)
//! and run alone, on half the machine (the owner's rule for every heavy run):
//! `cargo test -p wavelyne-explorer --test find_similar_scan_bench -- --ignored --nocapture`.

mod corpus;

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use std::time::Instant;

use wavelyne_explorer::index::{Indexing, SourceKey};
use wavelyne_explorer::similar::scan;
use wavelyne_explorer::similar::search::{self, Reference};
use wavelyne_explorer::similar::store::{Entry, Index};

// ⚠ Workspace dependencies this test binary does not use directly.
use serde as _;
use sha2 as _;
use ts_rs as _;

/// NFR-001.
const COLD_SECONDS: f64 = 60.0;
/// NFR-003.
const MOST_BYTES: usize = 1_500 * 1_000 * 1_000;
/// NFR-002: a warm search at 10,000, in ms.
const WARM_MS: f64 = 2_000.0;

#[test]
#[ignore = "a wall-clock benchmark, run alone (see the module note)"]
fn find_similar_scans_ten_thousand_cold_in_a_minute_and_holds_a_hundred_thousand_in_a_gigabyte_and_a_half(
) {
    let (dir, _) = corpus::on_disk();
    let never = AtomicBool::new(false);
    let files: Vec<PathBuf> = scan::walk(&[dir.join("audio")], &never)
        .into_iter()
        .take(10_000)
        .collect();
    assert_eq!(
        files.len(),
        10_000,
        "the corpus has fewer than 10,000 sounds"
    );
    let bytes: u64 = files
        .iter()
        .filter_map(|f| std::fs::metadata(f).ok())
        .map(|m| m.len())
        .sum();

    // ── Cold: 10,000 into an empty index ──
    let jobs = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).max(1));
    let index = Mutex::new(Index::new());
    let started = Instant::now();
    let report = scan::scan(
        &index,
        &files,
        jobs,
        &never,
        &Mutex::new(Indexing::default()),
        true,
    );
    let mut index = index.into_inner().expect("the index");
    index.prepare();
    let cold = started.elapsed().as_secs_f64();
    println!(
        "@perf.doppel-scan cold: {} files ({:.0} MB) in {cold:.1} s on {jobs} workers — {:.0} files/s",
        report.files,
        bytes as f64 / 1e6,
        report.files as f64 / cold
    );
    assert_eq!(report.read, 10_000);

    // ── A warm search, at 10,000 (NFR-002 asks under 2 s) ──
    // ⚠ Twenty-five references — the first sound of every family among the ten thousand, then
    // others spread through them, not one kick — each searched on this one thread, and the
    // slowest held to NFR-002.
    let family = |file: &PathBuf| {
        file.file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.split('-').next())
            .map(str::to_owned)
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut references: Vec<&PathBuf> = files
        .iter()
        .filter(|f| family(f).is_some_and(|k| seen.insert(k)))
        .collect();
    let more = 25_usize.saturating_sub(references.len()).max(1);
    references.extend(files.iter().step_by(files.len() / more).take(more));
    references.truncate(25);
    let mut took: Vec<f64> = Vec::new();
    let mut rows = 0;
    for file in references {
        let reference = Reference::of(file).expect("a print");
        let searched = Instant::now();
        rows += search::search(&index, &reference).len();
        took.push(searched.elapsed().as_secs_f64() * 1e3);
        println!(
            "@perf.doppel-scan   {:>6.0} ms  {}",
            took[took.len() - 1],
            file.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        );
    }
    took.sort_by(f64::total_cmp);
    let warm_slowest = took[took.len() - 1];
    println!(
        "@perf.doppel-scan warm search at 10,000: {} searches, median {:.0} ms, slowest {warm_slowest:.0} ms ({rows} rows)",
        took.len(),
        took[took.len() / 2]
    );
    let reference = Reference::of(&files[0]).expect("a print");

    // ── 100,000: the prints ten times over ──
    let prints: Vec<Entry> = index.entries().to_vec();
    drop(index);
    let mut big = Index::new();
    for copy in 0..10 {
        for entry in &prints {
            big.insert(Entry {
                key: SourceKey {
                    path: format!("{}#{copy}", entry.key.path),
                    ..entry.key.clone()
                },
                print: entry.print.clone(),
            });
        }
    }
    drop(prints);
    big.prepare();
    let held = big.heap_bytes();
    let on_disk = big.to_bytes().len();
    let searched = Instant::now();
    let found = search::search(&big, &reference);
    println!(
        "@perf.doppel-scan at {}: {:.0} MB held, {:.0} MB on disk; a search {:.0} ms ({} rows)",
        big.len(),
        held as f64 / 1e6,
        on_disk as f64 / 1e6,
        searched.elapsed().as_secs_f64() * 1e3,
        found.len()
    );
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for line in status
            .lines()
            .filter(|l| l.starts_with("VmHWM") || l.starts_with("VmRSS"))
        {
            println!("@perf.doppel-scan process {line}");
        }
    }

    assert!(
        cold < COLD_SECONDS,
        "⛔ 10,000 files took {cold:.1} s cold (NFR-001: under {COLD_SECONDS} s)"
    );
    assert!(
        warm_slowest < WARM_MS,
        "⛔ a warm search at 10,000 took {warm_slowest:.0} ms (NFR-002: under {WARM_MS} ms)"
    );
    assert_eq!(big.len(), 100_000);
    assert!(
        held < MOST_BYTES,
        "⛔ the index holds {:.0} MB at 100,000 (NFR-003: under 1,500 MB)",
        held as f64 / 1e6
    );
}
