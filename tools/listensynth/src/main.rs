//! `listensynth` — every listening fixture, checked, as its manifest (and WAV
//! and truth files).
//!
//! ```text
//! listensynth manifest [--jobs N]
//! listensynth render <out-dir> [--jobs N]
//! ```
//!
//! Renders every fixture at 48 kHz ([`fixture`]), holds each to its checks
//! ([`checks`]), encodes it as a 24-bit WAV and prints the manifest — each
//! file's name → its `bytes`, `peak_dbfs`, `samples` and `sha256`, sorted —
//! in exactly `recipes/manifest.json`'s form. `manifest` writes nothing
//! (Handscore's `listen:check` gate compared what it prints with the
//! committed manifest); `render` also writes `<name>.wav` and its truth as
//! `<name>.json` under `<out-dir>`, to listen to. Either lists every failure
//! on stderr and exits non-zero if there is one.
//!
//! The fixtures render side by side on `--jobs` threads (4 by default, fewer
//! on a smaller machine): each is its own render, so the order they finish in
//! changes nothing.

#![forbid(unsafe_code)]

use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use sha2::{Digest, Sha256};
use wavelyne_drumsynth::{each, jobs};
use wavelyne_listensynth::{checks, fixture, names, truth_json, wav, RATE};

// ⚠ The workspace denies `unused_crate_dependencies`, and a binary links every
// dependency of its package: these two are the library's.
use serde as _;
use toml as _;

const USAGE: &str =
    "usage: listensynth manifest [--jobs N] | listensynth render <out-dir> [--jobs N]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(jobs) = jobs(&args) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match args.first().map(String::as_str) {
        Some("manifest") => run(None, jobs),
        Some("render") if args.len() >= 2 && !args[1].starts_with("--") => {
            run(Some(Path::new(&args[1])), jobs)
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

/// One file of the manifest: its name, size in bytes, peak (dBFS, to a
/// hundredth), length in samples and SHA-256.
type Entry = (String, usize, f64, usize, String);

/// One fixture's file and its checks' problems — or why it could not be
/// rendered or written.
type Outcome = Result<(Entry, Vec<String>), String>;

/// One fixture: rendered, checked, encoded and hashed (and written under
/// `out`, with its truth, when there is one).
fn one(out: Option<&Path>, name: &str) -> Outcome {
    let f = fixture(name, RATE as f32).ok_or_else(|| format!("{name}: no render"))?;
    let data = wav(&f);
    let file = format!("{name}.wav");
    if let Some(out) = out {
        let write = |path: &Path, bytes: &[u8]| {
            std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
        };
        write(&out.join(&file), &data)?;
        write(&out.join(format!("{name}.json")), truth_json(&f).as_bytes())?;
    }
    let peak = libm::round(f.peak_dbfs() * 100.0) / 100.0;
    let sha = format!("{:x}", Sha256::digest(&data));
    Ok(((file, data.len(), peak, f.samples.len(), sha), checks(&f)))
}

fn run(out: Option<&Path>, jobs: usize) -> ExitCode {
    let started = Instant::now();
    if let Some(out) = out {
        if let Err(e) = std::fs::create_dir_all(out) {
            eprintln!("listensynth: {}: {e}", out.display());
            return ExitCode::FAILURE;
        }
    }
    let mut files = Vec::new();
    let mut failures = Vec::new();
    for outcome in each(names(), jobs, |name| one(out, name)) {
        match outcome {
            Ok((entry, problems)) => {
                files.push(entry);
                failures.extend(problems);
            }
            Err(e) => failures.push(e),
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    // `JSON.stringify(manifest, null, 2)`'s form, byte for byte (a float
    // prints as its shortest exact form in both).
    let entries: Vec<String> = files
        .iter()
        .map(|(file, bytes, peak, samples, sha)| {
            format!(
                "  \"{file}\": {{\n    \"bytes\": {bytes},\n    \"peak_dbfs\": {peak},\n    \"samples\": {samples},\n    \"sha256\": \"{sha}\"\n  }}"
            )
        })
        .collect();
    println!("{{\n{}\n}}", entries.join(",\n"));
    let bytes: usize = files.iter().map(|f| f.1).sum();
    eprintln!(
        "listensynth: {} fixtures, {:.1} MB, in {:.1} s on {jobs} thread{}",
        files.len(),
        bytes as f64 / 1e6,
        started.elapsed().as_secs_f64(),
        if jobs == 1 { "" } else { "s" },
    );
    if failures.is_empty() {
        eprintln!("listensynth: every fixture passes its checks");
        ExitCode::SUCCESS
    } else {
        eprintln!("listensynth: {} problem(s):", failures.len());
        for f in &failures {
            eprintln!("  - {f}");
        }
        ExitCode::FAILURE
    }
}
