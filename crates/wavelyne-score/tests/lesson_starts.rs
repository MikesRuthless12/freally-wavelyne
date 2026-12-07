//! ⛔⛔ **EVERY MAKING STEP'S START IS A BAKED FILE, AND EVERY BAKED FILE IS A SONG OF ITS
//! PARTS ON THEIR SOUNDS** (TASK-401A; the owner, 2026-11-04: *baked once, shipped as MIDI*).
//!
//! Handscore generated a making step's start on the spot; Wavelyne has no generator, so
//! `tools/bake-starts` made each one once with MIDI Master's engine at the shared tag and wrote
//! it to `data/lesson-starts/<style>-<seed>-<song|bars4|bars8|bars16>.mid`, listed in
//! `index.json`. Held here:
//!
//! - every Day's making step with a `start`, and every `chart` step (its Nashville chart is of
//!   the same whole song), resolves through `lessons::starts` — the loader the lessons use — to
//!   a file the index lists;
//! - the index lists exactly those files, and the folder holds exactly them and the index;
//! - each file is what the index says, to its SHA-256, and reads back as MIDI Master's Song Mode
//!   drag writes a song: type 1, a conductor (tempo, metre, a marker per section), then a track
//!   per part, each carrying its preset at the workspace's library tag;
//! - the bake's tag is the workspace's: a tag bump re-bakes the starts, or this says why.

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, and the helpers here
// read the tree a test reads.
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde_json::Value;
use sha2::{Digest, Sha256};
use wavelyne_score::lessons::day::Step;
use wavelyne_score::lessons::{starts, COURSES};

/// The baked starts' folder.
fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lesson-starts")
}

/// `index.json`, as written.
fn index() -> Value {
    let text = std::fs::read_to_string(dir().join("index.json")).expect("index.json");
    serde_json::from_str(&text).expect("index.json is JSON")
}

/// The index's entries, by file name.
fn listed() -> BTreeMap<String, Value> {
    index()["starts"]
        .as_array()
        .expect("index.json has its `starts`")
        .iter()
        .map(|entry| {
            let file = entry["file"].as_str().expect("an entry names its file");
            (file.to_owned(), entry.clone())
        })
        .collect()
}

/// ⛔ **The tag the workspace's engine was taken at.** Since the fold (2026-12-04/05) MIDI
/// Master's crates are the workspace's own copies (`crates/midi-master/`), taken at this tag —
/// `wavelyne_app::smf_import::LIBRARY_TAG` says the same. A bake at another tag is another engine.
const FOLDED_AT: &str = "shared-v35";

/// The workspace's engine tag: its own copy's, held to the root manifest building that copy.
fn workspace_tag() -> String {
    let manifest =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml"))
            .expect("the root Cargo.toml");
    let line = manifest
        .lines()
        .find(|l| l.starts_with("engine = {"))
        .expect("the workspace builds `engine`");
    assert!(
        line.contains("path = \"crates/midi-master/engine\""),
        "⛔ the workspace builds engine from {line:?}, not its own copy taken at {FOLDED_AT}"
    );
    FOLDED_AT.to_owned()
}

/// Every step that opens a start, as `(where, style, seed, shape)`, through the lessons' own
/// rule (`starts::Shape::for_tool`).
fn asked() -> Vec<(String, String, u64, starts::Shape)> {
    let mut out = Vec::new();
    for course in &COURSES {
        for day in course.days() {
            for step in &day.steps {
                let (id, style, seed, shape) = match step {
                    Step::Make {
                        id,
                        tool,
                        start: Some(start),
                        ..
                    } => (
                        id.as_str(),
                        &start.style,
                        start.seed,
                        starts::Shape::for_tool(*tool, start.bars),
                    ),
                    Step::Chart { style, seed, .. } => ("chart", style, *seed, starts::Shape::Song),
                    _ => continue,
                };
                out.push((
                    format!("{}/day-{:03}#{id}", course.id, day.day),
                    style.clone(),
                    seed,
                    shape,
                ));
            }
        }
    }
    out
}

/// ⛔⛔ **Every start a Day asks for is baked**, and the lessons' loader finds it.
#[test]
fn every_start_a_day_asks_for_is_baked() {
    let asked = asked();
    let makes = asked
        .iter()
        .filter(|(at, ..)| !at.ends_with("#chart"))
        .count();
    // Handscore's lessons at `7949472`: 866 making steps start from a song or a loop, and
    // 67 charts chart a song.
    assert!(
        makes >= 866,
        "only {makes} making steps with a start were read"
    );
    let listed = listed();
    let mut missing = Vec::new();
    for (at, style, seed, shape) in &asked {
        let file = format!("{}.mid", starts::stem(style, *seed, *shape));
        if starts::bytes(style, *seed, *shape).is_none() || !listed.contains_key(&file) {
            missing.push(format!("{at}: {file}"));
        }
    }
    assert!(
        missing.is_empty(),
        "⛔ {} steps ask for a start that is not baked — run `tools/bake-starts` (its Cargo.toml \
         says how):\n  {}",
        missing.len(),
        missing.join("\n  ")
    );
}

/// ⛔ **The index lists exactly what the Days ask for, and the folder holds exactly that.**
#[test]
fn the_index_and_the_folder_hold_only_what_the_days_ask_for() {
    let asked: BTreeSet<String> = asked()
        .iter()
        .map(|(_, style, seed, shape)| format!("{}.mid", starts::stem(style, *seed, *shape)))
        .collect();
    let listed: BTreeSet<String> = listed().into_keys().collect();
    let on_disk: BTreeSet<String> = std::fs::read_dir(dir())
        .expect("data/lesson-starts")
        .map(|e| {
            e.expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    let unasked: Vec<_> = listed.difference(&asked).collect();
    assert!(
        unasked.is_empty(),
        "listed and no Day asks for them: {unasked:?}"
    );
    let mut expected = listed.clone();
    expected.insert("index.json".to_owned());
    assert_eq!(
        on_disk, expected,
        "the folder holds the listed files and index.json, nothing else"
    );
    // ⚠ And the lessons' own reading of the index agrees with this one.
    let theirs: BTreeSet<String> = starts::index().iter().map(|e| e.file.clone()).collect();
    assert_eq!(theirs, listed);
}

/// ⛔ **The bake ran at the workspace's tag** — a preset carried at another may be another
/// sound in this build's library.
#[test]
fn the_starts_were_baked_at_the_workspace_s_tag() {
    let tag = workspace_tag();
    assert_eq!(
        index()["tag"].as_str(),
        Some(tag.as_str()),
        "the starts were baked at another tag than the workspace's: re-bake them"
    );
}

/// The meta events and the notes of a track, as read.
#[derive(Default)]
struct Read {
    name: Option<String>,
    notes: usize,
    tempo: bool,
    metre: Option<(u8, u8)>,
    markers: Vec<(u64, String)>,
}

fn read(track: &[midly::TrackEvent<'_>]) -> Read {
    let mut out = Read::default();
    let mut tick = 0u64;
    for event in track {
        tick += u64::from(event.delta.as_int());
        match event.kind {
            midly::TrackEventKind::Meta(midly::MetaMessage::TrackName(text)) => {
                out.name = Some(String::from_utf8_lossy(text).into_owned());
            }
            midly::TrackEventKind::Meta(midly::MetaMessage::Tempo(_)) => out.tempo = true,
            midly::TrackEventKind::Meta(midly::MetaMessage::TimeSignature(num, den, ..)) => {
                out.metre = Some((num, 1u8 << den));
            }
            midly::TrackEventKind::Meta(midly::MetaMessage::Marker(text)) => {
                out.markers
                    .push((tick, String::from_utf8_lossy(text).into_owned()));
            }
            midly::TrackEventKind::Midi {
                message: midly::MidiMessage::NoteOn { vel, .. },
                ..
            } if vel.as_int() > 0 => out.notes += 1,
            _ => {}
        }
    }
    out
}

fn sha256(bytes: &[u8]) -> String {
    let mut out = String::new();
    for byte in Sha256::digest(bytes) {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// ⛔⛔ **Every baked file is what the index says, and lands as a song**: its SHA-256; type 1
/// at 960 to the quarter; a conductor with the tempo, the metre and a marker on each section's
/// first bar; then a track per part, two or more, with its notes and its preset at this tag.
#[test]
fn every_baked_start_is_a_song_of_its_parts_on_their_sounds() {
    let tag = workspace_tag();
    let mut wrong = Vec::new();
    let mut total = 0usize;
    for (file, entry) in listed() {
        let bytes = std::fs::read(dir().join(&file)).expect("a listed start is on disk");
        total += bytes.len();
        let mut fault = |what: String| wrong.push(format!("{file}: {what}"));
        if entry["sha256"].as_str() != Some(sha256(&bytes).as_str()) {
            fault("its SHA-256 is not the index's".to_owned());
            continue;
        }
        let shape = if file.ends_with("-song.mid") {
            "song"
        } else {
            "loop"
        };
        if entry["kind"].as_str() != Some(shape) {
            fault(format!("named a {shape}, listed as {}", entry["kind"]));
        }
        let smf = match midly::Smf::parse(&bytes) {
            Ok(smf) => smf,
            Err(e) => {
                fault(format!("does not read: {e}"));
                continue;
            }
        };
        if smf.header.format != midly::Format::Parallel {
            fault("not a type-1 file".to_owned());
        }
        if smf.header.timing != midly::Timing::Metrical(midly::num::u15::new(960)) {
            fault(format!(
                "timed {:?}, not 960 to the quarter",
                smf.header.timing
            ));
        }
        // The conductor.
        let conductor = read(&smf.tracks[0]);
        let metre = (
            u8::try_from(entry["time_sig"][0].as_u64().unwrap_or(0)).unwrap_or(0),
            u8::try_from(entry["time_sig"][1].as_u64().unwrap_or(0)).unwrap_or(0),
        );
        if conductor.notes != 0 || !conductor.tempo || conductor.metre != Some(metre) {
            fault(format!(
                "the conductor is not a tempo and a {metre:?} metre"
            ));
        }
        let bar = 960 * 4 * u64::from(metre.0) / u64::from(metre.1.max(1));
        let sections: Vec<(u64, String)> = entry["sections"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|s| {
                (
                    s["start_bar"].as_u64().unwrap_or(0) * bar,
                    s["marker"].as_str().unwrap_or_default().to_owned(),
                )
            })
            .collect();
        // ⚠ Each section's marker on its first bar; a section's own extra markers (Song Mode
        // writes them on the same tick) may sit beside it, never anywhere else.
        let starts_at: BTreeSet<u64> = sections.iter().map(|(tick, _)| *tick).collect();
        if sections.is_empty()
            || sections.iter().any(|s| !conductor.markers.contains(s))
            || conductor
                .markers
                .iter()
                .any(|(tick, _)| !starts_at.contains(tick))
        {
            fault(format!(
                "its markers {:?} are not its sections",
                conductor.markers
            ));
        }
        // The parts.
        let carried: BTreeMap<String, String> = engine::midi::read_part_carriers(&bytes)
            .into_iter()
            .collect();
        let parts = entry["parts"].as_array().cloned().unwrap_or_default();
        if parts.len() < 2 || parts.len() + 1 != smf.tracks.len() {
            fault(format!(
                "{} parts listed, {} tracks: a start lands as a song of two parts or more",
                parts.len(),
                smf.tracks.len()
            ));
            continue;
        }
        for (part, track) in parts.iter().zip(&smf.tracks[1..]) {
            let read = read(track);
            let name = part["track"].as_str().unwrap_or_default();
            if read.name.as_deref() != Some(name) {
                fault(format!("a track is {:?}, listed as {name}", read.name));
            }
            if read.notes == 0 || Some(read.notes as u64) != part["notes"].as_u64() {
                fault(format!(
                    "{name} plays {} notes, listed as {}",
                    read.notes, part["notes"]
                ));
            }
            let preset = part["preset"].as_str();
            let carrier = carried
                .get(name)
                .map(|json| serde_json::from_str::<Value>(json).expect("a carrier is JSON"));
            match (preset, carrier) {
                (None, None) => {}
                (Some(preset), Some(carrier)) => {
                    if carrier["preset"].as_str() != Some(preset)
                        || carrier["library"].as_str() != Some(tag.as_str())
                    {
                        fault(format!("{name} carries {carrier}, not {preset} at {tag}"));
                    }
                }
                (preset, carrier) => {
                    fault(format!("{name}: listed {preset:?}, carries {carrier:?}"))
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "⛔ the baked starts:\n  {}",
        wrong.join("\n  ")
    );
    assert!(total > 0, "no start is baked");
}

/// ⚠ **No baked loop is one Handscore would have redrawn.** Handscore checked every loop it
/// generated against its shelf of classics and MIDI Master's table of well-known melodies
/// (`matching::check`) and drew a locked part again; the bake writes the engine's take as it
/// came. Read back as the stage reads a `.mid` (`import::from_midi`), each loop is checked the
/// same way here: nothing in it is locked, so the take Handscore kept is the take baked.
#[test]
fn no_baked_loop_is_one_handscore_would_have_redrawn() {
    let mut locked = Vec::new();
    for (file, entry) in listed() {
        if entry["kind"].as_str() != Some("loop") {
            continue;
        }
        let bytes = std::fs::read(dir().join(&file)).expect("a listed start is on disk");
        let imported = wavelyne_score::import::from_midi(&bytes, &file)
            .unwrap_or_else(|e| panic!("{file} does not read as a loop: {e:?}"));
        let report = wavelyne_score::matching::check(&imported.arrangement);
        if !report.locked.is_empty() {
            locked.push(format!(
                "{file}: {:?} ({:?})",
                report.locked, report.matches
            ));
        }
    }
    assert!(
        locked.is_empty(),
        "⛔ loops Handscore would have drawn again:\n  {}",
        locked.join("\n  ")
    );
}
