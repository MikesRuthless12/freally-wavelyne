//! The authors' check (PRD FR-122): a course's Day files read from disk, as they stand, and
//! checked the way the build checks the compiled-in course — so a Day can be written and
//! checked without building again.
//!
//! `cargo run -p wavelyne-score --example lessons_check -- <course> [first] [last]`
//!
//! Says every problem (with its Day), how many Days there are, and the first gap; exits 1 when
//! anything is wrong. `first` and `last` limit the report to a range of Days (the numbering is
//! still checked from Day 1).

use std::path::PathBuf;
use std::process::ExitCode;

use wavelyne_score::lessons::{self, check};

// ⚠ The workspace denies `unused_crate_dependencies`, and an example links every
// dependency of its package, dev ones included (Phase M1, TASK-315; Handscore's
// crate had no such lint). These are the library's and its tests'.
use engine as _;
use freally_library as _;
use include_dir as _;
use midly as _;
use serde as _;
use serde_json as _;
use sha2 as _;
use toml as _;
use ts_rs as _;
use wavelyne_audio as _;
use wavelyne_listensynth as _;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(id) = args.first() else {
        eprintln!("usage: lessons_check <course> [first] [last]");
        return ExitCode::FAILURE;
    };
    let Some(course) = lessons::course(id) else {
        eprintln!("no course {id:?}");
        return ExitCode::FAILURE;
    };
    let first: u16 = args.get(1).and_then(|a| a.parse().ok()).unwrap_or(1);
    let last: u16 = args.get(2).and_then(|a| a.parse().ok()).unwrap_or(u16::MAX);
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("data/lessons")
        .join(course.id);
    let days = match lessons::read_folder(&folder) {
        Ok(days) => days,
        Err(errors) => {
            for e in &errors {
                println!("UNREADABLE {e}");
            }
            println!("{} file(s) do not read", errors.len());
            return ExitCode::FAILURE;
        }
    };
    let problems: Vec<_> = check::days(course, &days)
        .into_iter()
        .filter(|p| (first..=last).contains(&p.day) || p.what.contains("missing"))
        .collect();
    for p in &problems {
        println!("Day {}: {}", p.day, p.what);
    }
    println!(
        "{}: {} Days read (sections to Day {}), {} problem(s)",
        course.id,
        days.len(),
        course.last_day(),
        problems.len()
    );
    if problems.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
