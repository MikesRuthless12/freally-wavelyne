//! `drumsynth` — every kit's sounds, checked, as their manifest (and WAV
//! files).
//!
//! ```text
//! drumsynth manifest [--jobs N]
//! drumsynth render <out-dir> [--jobs N]
//! ```
//!
//! Renders every sound ([`render_sound`]), holds each to its checks
//! (`checks`), encodes every render as a 48 kHz / 24-bit WAV and prints the
//! manifest — each file's path → its `bytes` and `sha256`, sorted — in
//! exactly `kits/manifest.json`'s form. `manifest` writes nothing (Handscore's
//! `drums:check` gate compared what it prints with the committed manifest);
//! `render` also writes every file under `<out-dir>`, to listen to:
//! `<kit>/<sound>_v<1..3>_rr<1..2>.wav` from the Close microphone,
//! `…_oh.wav` from the Overheads and `…_room.wav` from the Room (the acoustic
//! kit's). Either lists every failure on stderr and exits non-zero if there
//! is one.
//!
//! The sounds render side by side on `--jobs` threads (4 by default, fewer on
//! a smaller machine): each file is its own render, so the order they finish
//! in changes nothing, and the failures are listed in the kits' order.

#![forbid(unsafe_code)]

use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use wavelyne_drumsynth::{each_sound, jobs, kits, render_sound, wav};
use sha2::{Digest, Sha256};

// ⚠ The workspace denies `unused_crate_dependencies`, and a binary links every
// dependency of its package: these three are the library's.
use libm as _;
use serde as _;
use toml as _;

const USAGE: &str = "usage: drumsynth manifest [--jobs N] | drumsynth render <out-dir> [--jobs N]";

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

/// One file of the manifest: its path, its size in bytes and its SHA-256.
type Entry = (String, usize, String);

/// One sound's files and its checks' problems — or why it could not be
/// rendered or written.
type Outcome = Result<(Vec<Entry>, Vec<String>), String>;

/// One sound: rendered, checked, every render encoded and hashed (and written
/// under `out` when there is one).
fn one(out: Option<&Path>, kit: &str, sound: &str) -> Outcome {
    let rendered = render_sound(kit, sound).ok_or_else(|| format!("{kit}/{sound}: no render"))?;
    let mut files = Vec::new();
    for (p, set) in &rendered.heard {
        for (l, robins) in set.iter().enumerate() {
            for (r, render) in robins.iter().enumerate() {
                let path = format!("{kit}/{sound}_v{}_rr{}{}.wav", l + 1, r + 1, p.suffix());
                let data = wav::encode_24(render);
                if let Some(out) = out {
                    let file = out.join(&path);
                    std::fs::write(&file, &data).map_err(|e| format!("{}: {e}", file.display()))?;
                }
                files.push((path, data.len(), format!("{:x}", Sha256::digest(&data))));
            }
        }
    }
    Ok((files, rendered.problems))
}

fn run(out: Option<&Path>, jobs: usize) -> ExitCode {
    let started = Instant::now();
    if let Some(out) = out {
        for k in kits() {
            let dir = out.join(&k.id);
            if let Err(e) = std::fs::create_dir_all(&dir) {
                eprintln!("drumsynth: {}: {e}", dir.display());
                return ExitCode::FAILURE;
            }
        }
    }
    let outcomes = each_sound(jobs, |kit, sound| one(out, kit, sound));
    let sounds = outcomes.len();
    let mut files = Vec::new();
    let mut failures = Vec::new();
    for outcome in outcomes {
        match outcome {
            Ok((f, problems)) => {
                files.extend(f);
                failures.extend(problems);
            }
            Err(e) => failures.push(e),
        }
    }
    files.sort();
    // `JSON.stringify(manifest, null, 2)`'s form, byte for byte.
    let entries: Vec<String> = files
        .iter()
        .map(|(path, bytes, sha)| {
            format!("  \"{path}\": {{\n    \"bytes\": {bytes},\n    \"sha256\": \"{sha}\"\n  }}")
        })
        .collect();
    println!("{{\n{}\n}}", entries.join(",\n"));
    let bytes: usize = files.iter().map(|(_, b, _)| b).sum();
    eprintln!(
        "drumsynth: {sounds} sounds, {} files, {:.1} MB, in {:.1} s on {jobs} thread{}",
        files.len(),
        bytes as f64 / 1e6,
        started.elapsed().as_secs_f64(),
        if jobs == 1 { "" } else { "s" },
    );
    if failures.is_empty() {
        eprintln!("drumsynth: every sound passes its checks");
        ExitCode::SUCCESS
    } else {
        eprintln!("drumsynth: {} problem(s):", failures.len());
        for f in &failures {
            eprintln!("  - {f}");
        }
        ExitCode::FAILURE
    }
}
