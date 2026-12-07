//! `bake-starts` — the lessons' making-step starts, generated once by Freally MIDI Master's
//! engine and written as lesson data (TASK-401A). See the crate's `lib.rs` for what is baked
//! and why, and its `Cargo.toml` for how to run it.
//!
//! ```text
//! bake-starts [--check] [--days <dir>] [--out <dir>] [--data <dir> --commit <sha>]
//! ```
//!
//! - `--check` bakes everything in memory and fails unless every file under `--out`, and
//!   `index.json`, is byte for byte what it made, with nothing else there;
//! - `--days` is where the Day files are (`crates/wavelyne-score/data/lessons`);
//! - `--out` is where the starts go (`crates/wavelyne-score/data/lesson-starts`);
//! - `--data` and `--commit` name a style dataset and its commit by hand, in place of the
//!   one cargo checked out with this binary's `engine`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use wavelyne_bake_starts::{
    bake_all, checkout, entry, index_text, starts_in, styles, workspace_tag, Checkout, Dataset,
    Index, Start, INDEX_FORMAT, MADE_BY, TAG,
};

/// The index's file name, beside the starts.
const INDEX: &str = "index.json";

struct Args {
    check: bool,
    days: PathBuf,
    out: PathBuf,
    data: Option<PathBuf>,
    commit: Option<String>,
}

fn args() -> Result<Args, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut args = Args {
        check: false,
        days: root.join("crates/wavelyne-score/data/lessons"),
        out: root.join("crates/wavelyne-score/data/lesson-starts"),
        data: None,
        commit: None,
    };
    let mut given = std::env::args().skip(1);
    while let Some(arg) = given.next() {
        let mut value = || given.next().ok_or_else(|| format!("{arg} wants a value"));
        match arg.as_str() {
            "--check" => args.check = true,
            "--days" => args.days = PathBuf::from(value()?),
            "--out" => args.out = PathBuf::from(value()?),
            "--data" => args.data = Some(PathBuf::from(value()?)),
            "--commit" => args.commit = Some(value()?),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(args)
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("⛔ {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args = args()?;
    let root_manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
    let workspace = workspace_tag(&root_manifest)?;
    if workspace != TAG {
        return Err(format!(
            "the workspace is at {workspace} and this tool at {TAG}: move this crate's two \
             git dependencies and `TAG` together with the workspace's"
        ));
    }
    let Checkout { root, commit } = match (&args.data, &args.commit) {
        (Some(data), Some(commit)) => Checkout {
            root: data.join(".."),
            commit: commit.clone(),
        },
        (None, None) => checkout()?,
        _ => return Err("--data and --commit go together".to_owned()),
    };
    let data = args.data.clone().unwrap_or_else(|| root.join("data"));
    println!(
        "› the style dataset at {TAG} ({commit}): {}",
        data.display()
    );
    let models = Dataset::load(&data)?;

    let asked = starts_in(&args.days)?;
    let steps: usize = asked.values().map(Vec::len).sum();
    let starts: Vec<Start> = asked.keys().cloned().collect();
    println!(
        "› {steps} steps ask for {} starts in {} styles",
        starts.len(),
        styles(&starts).len()
    );
    let threads = std::thread::available_parallelism().map_or(4, std::num::NonZeroUsize::get);
    let baked = bake_all(&models, &starts, threads)?;

    let mut entries = Vec::with_capacity(starts.len());
    for (start, baked) in starts.iter().zip(&baked) {
        let found = entry(start, baked)?;
        let parts: Vec<&str> = found.parts.iter().map(|p| p.part.as_str()).collect();
        println!(
            "  ✓ {} · {} bars · {} · {} bytes{}",
            found.file,
            found.bars,
            parts.join(" "),
            found.bytes,
            if found.fallbacks.is_empty() {
                String::new()
            } else {
                format!(" · {}", found.fallbacks.join("; "))
            }
        );
        entries.push(found);
    }
    let total: usize = entries.iter().map(|e| e.bytes).sum();
    let index = Index {
        format: INDEX_FORMAT,
        tag: TAG.to_owned(),
        commit,
        made_by: MADE_BY.to_owned(),
        starts: entries,
    };
    let text = index_text(&index)?;

    if args.check {
        return check(&args.out, &starts, &baked, &text, total);
    }
    std::fs::create_dir_all(&args.out).map_err(|e| format!("{}: {e}", args.out.display()))?;
    let keep: BTreeSet<String> = starts.iter().map(Start::file_name).collect();
    for stale in mid_files(&args.out)?.difference(&keep) {
        std::fs::remove_file(args.out.join(stale)).map_err(|e| format!("{stale}: {e}"))?;
        println!("  − {stale} (no Day asks for it)");
    }
    for (start, baked) in starts.iter().zip(&baked) {
        let path = args.out.join(start.file_name());
        std::fs::write(&path, &baked.bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    std::fs::write(args.out.join(INDEX), &text).map_err(|e| format!("{INDEX}: {e}"))?;
    println!(
        "\n{} files, {total} bytes of MIDI and {} of index, written to {}",
        starts.len(),
        text.len(),
        args.out.display()
    );
    Ok(())
}

/// ⛔ Every file on disk byte for byte what this bake made, and nothing else there.
fn check(
    out: &Path,
    starts: &[Start],
    baked: &[wavelyne_bake_starts::Baked],
    index: &str,
    total: usize,
) -> Result<(), String> {
    let mut wrong = Vec::new();
    for (start, baked) in starts.iter().zip(baked) {
        let name = start.file_name();
        match std::fs::read(out.join(&name)) {
            Ok(bytes) if bytes == baked.bytes => {}
            Ok(_) => wrong.push(format!("{name} differs")),
            Err(_) => wrong.push(format!("{name} is missing")),
        }
    }
    match std::fs::read_to_string(out.join(INDEX)) {
        Ok(text) if text == index => {}
        Ok(_) => wrong.push(format!("{INDEX} differs")),
        Err(_) => wrong.push(format!("{INDEX} is missing")),
    }
    let keep: BTreeSet<String> = starts.iter().map(Start::file_name).collect();
    for extra in mid_files(out)?.difference(&keep) {
        wrong.push(format!("{extra} is there and no Day asks for it"));
    }
    if wrong.is_empty() {
        println!(
            "\n✓ reproducible: all {} files ({total} bytes) and {INDEX} are byte for byte this bake's",
            starts.len()
        );
        Ok(())
    } else {
        Err(format!(
            "the files on disk are not this bake's:\n  {}",
            wrong.join("\n  ")
        ))
    }
}

/// The `.mid` files in `dir`, by name (none when it does not exist yet).
fn mid_files(dir: &Path) -> Result<BTreeSet<String>, String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(BTreeSet::new());
    };
    let mut out = BTreeSet::new();
    for entry in entries {
        let name = entry.map_err(|e| e.to_string())?.file_name();
        let name = name.to_string_lossy();
        if name.ends_with(".mid") {
            out.insert(name.into_owned());
        }
    }
    Ok(out)
}
