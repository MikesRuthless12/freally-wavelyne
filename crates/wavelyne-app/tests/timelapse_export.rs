//! ⛔⛔ **THE OUTPUT IS A VALID, PLAYABLE CONTAINER** — TASK-120, FR-060,
//! § F-25's `timelapse_export.rs`.
//!
//! ⛔ **The file is DECODED, not merely written.** "The write returned `Ok`" is
//! the assertion this project has been burned by more than any other: a header
//! with no frames behind it, a frame count that disagrees with the frames, an
//! `acTL` nobody wrote — every one of those returns `Ok` and produces a file a
//! producer posts once and never again. So every test here reads the bytes back
//! through `png`'s own decoder and asks what is actually in them.
//!
//! ⚠ **The defaults are pinned against the front end's copy.** `DEFAULT_OPTIONS`
//! in `src/state/timelapse.ts` names the same four values, which is trap 30 —
//! two places naming one thing. This reads the TypeScript and compares.

use std::path::Path;

use wavelyne_app::timelapse::{
    chapter_list_path, plan, write, FrameSize, TimelapseError, TimelapseOptions, MAX_FPS,
    MAX_FRAMES, MAX_SECONDS,
};
use wavelyne_project::id::AuthorId;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, Project};

// ⚠ Named rather than the lint weakened.
use engine as _;
use freally_extract as _;
use freally_library as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use serde_json as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;

/// A session with enough in it to have a span and something to draw.
fn session() -> (Project, AuthorId) {
    let author = AuthorId::new();
    let mut project = Project::new(author, "Exported", 0);
    let mut now = 0_i64;
    let mut commit = |project: &mut Project, gesture: ops::Gesture| {
        now += 5_000;
        let _ = project.commit_as(author, gesture, now);
    };

    let audio = Track::new(TrackKind::Audio, "Drums");
    let audio_id = audio.id;
    commit(&mut project, ops::add_track(audio));
    let midi = Track::new(TrackKind::Midi, "Bass");
    let midi_id = midi.id;
    commit(&mut project, ops::add_track(midi));

    for bar in 0..8_u64 {
        commit(
            &mut project,
            ops::add_clip(ops::blank_clip(audio_id, bar * 1_920, 1_920, "Loop")),
        );
    }
    for bar in 0..4_u64 {
        commit(
            &mut project,
            ops::add_clip(ops::blank_clip(midi_id, bar * 3_840, 3_840, "Line")),
        );
    }
    commit(&mut project, ops::set_track_gain(audio_id, -4.5));
    (project, author)
}

/// A temporary file that takes itself away.
struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "wavelyne-timelapse-{}-{name}.png",
            std::process::id()
        ));
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        let _ = std::fs::remove_file(chapter_list_path(&self.0));
    }
}

/// What the decoder says is actually in the file.
struct Decoded {
    width: u32,
    height: u32,
    frames: u32,
    /// How many frames were really readable, not how many the header claims.
    read: u32,
    delay: (u16, u16),
}

fn decode(path: &Path) -> Decoded {
    let Ok(file) = std::fs::File::open(path) else {
        panic!("{} could not be opened", path.display())
    };
    let decoder = png::Decoder::new(std::io::BufReader::new(file));
    let mut reader = match decoder.read_info() {
        Ok(reader) => reader,
        Err(error) => panic!("{} is not a PNG: {error}", path.display()),
    };
    let info = reader.info();
    let animation = info
        .animation_control
        .unwrap_or_else(|| panic!("{} carries no acTL, so it is a still", path.display()));
    let frames = animation.num_frames;
    let delay = info
        .frame_control
        .map_or((0, 0), |fctl| (fctl.delay_num, fctl.delay_den));
    let width = info.width;
    let height = info.height;

    // ⛔ **Every frame is read.** A declared `num_frames` with nothing behind it
    // is exactly the shape of a file that opens and then stops.
    let mut buffer = vec![0_u8; reader.output_buffer_size().unwrap_or(0)];
    let mut read = 0_u32;
    while reader.next_frame(&mut buffer).is_ok() {
        read += 1;
        if read > frames {
            break;
        }
    }

    Decoded {
        width,
        height,
        frames,
        read,
        delay,
    }
}

#[test]
fn the_written_file_is_an_apng_whose_frames_are_all_really_there() {
    let (project, _) = session();
    let scratch = Scratch::new("valid");
    let options = TimelapseOptions {
        seconds: 5,
        fps: 6,
        size: FrameSize::Small,
        include_chapters: false,
    };
    let report = write(&project, options, &[], scratch.path()).expect("the timelapse was written");

    let decoded = decode(scratch.path());
    assert_eq!(decoded.width, 640, "the small frame is 640 wide");
    assert_eq!(decoded.height, 360, "the small frame is 360 tall");
    assert_eq!(decoded.frames, 30, "5 seconds at 6 fps is 30 frames");
    assert_eq!(
        decoded.read, decoded.frames,
        "the header claimed {} frames and only {} could be read",
        decoded.frames, decoded.read
    );
    assert_eq!(
        decoded.delay,
        (1, 6),
        "the frame delay must be 1/fps seconds, or it plays at the wrong speed"
    );
    assert_eq!(report.frames, decoded.frames, "the report must not lie");
    assert!(report.bytes > 0, "an empty file is not a timelapse");
    assert!(
        report.chapters_path.is_none(),
        "no chapter list was asked for, so none may be written"
    );
}

#[test]
fn the_large_size_really_is_the_large_size() {
    let (project, _) = session();
    let scratch = Scratch::new("large");
    let options = TimelapseOptions {
        seconds: 1,
        fps: 2,
        size: FrameSize::Large,
        include_chapters: false,
    };
    let _ = write(&project, options, &[], scratch.path()).expect("the timelapse was written");
    let decoded = decode(scratch.path());
    assert_eq!((decoded.width, decoded.height), (1_280, 720));
}

#[test]
fn the_chapter_list_is_written_beside_it_with_the_labels_it_was_given() {
    let (project, _) = session();
    let scratch = Scratch::new("chapters");
    let options = TimelapseOptions {
        seconds: 10,
        fps: 2,
        size: FrameSize::Small,
        include_chapters: true,
    };
    let plan = plan(&project, options);
    // ⚠ Distinct, so a list that repeated one label or dropped one is visible.
    let labels: Vec<String> = (0..plan.chapters.len())
        .map(|at| format!("Chapter number {at}"))
        .collect();
    let report = write(&project, options, &labels, scratch.path()).expect("written");

    let path = report
        .chapters_path
        .expect("a chapter list was asked for and must be reported");
    let text = std::fs::read_to_string(&path).expect("the chapter list can be read");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines.len(),
        plan.chapters.len(),
        "one line per chapter, and no more"
    );
    for (at, line) in lines.iter().enumerate() {
        assert!(
            line.contains(&format!("Chapter number {at}")),
            "line {at} lost its label: {line}"
        );
        // ⛔ **The stamp is in the OUTPUT's time, not the session's.** The
        // session below spans about a minute of wall clock and the export is
        // ten seconds; a list that carried session stamps would run past the
        // file it sits beside. ⚠ The first draft of this asserted
        // `starts_with("0")`, which is true of every stamp under ten minutes
        // either way — an un-failable assertion, which is trap 17.
        let (minutes, seconds) = line
            .split_once(' ')
            .and_then(|(stamp, _)| stamp.split_once(':'))
            .and_then(|(m, s)| Some((m.parse::<u32>().ok()?, s.parse::<u32>().ok()?)))
            .unwrap_or_else(|| panic!("line {at} has no mm:ss stamp: {line}"));
        assert!(
            seconds < 60,
            "a stamp's seconds field must be a clock: {line}"
        );
        assert!(
            minutes * 60 + seconds <= options.seconds,
            "chapter {at} is stamped past the end of a {}-second file: {line}",
            options.seconds
        );
    }
}

#[test]
fn a_session_too_short_to_sample_is_refused_rather_than_written() {
    let author = AuthorId::new();
    let project = Project::new(author, "Nothing", 0);
    let scratch = Scratch::new("short");
    let refused = write(&project, TimelapseOptions::default(), &[], scratch.path());
    assert!(
        matches!(refused, Err(TimelapseError::TooShort)),
        "an empty log has no span, and a one-frame animation is a lie about what happened"
    );
    assert!(
        !plan(&project, TimelapseOptions::default()).exportable,
        "and the dialog must be told so before the button is offered"
    );
}

#[test]
fn absurd_options_are_clamped_rather_than_allocated() {
    let asked = TimelapseOptions {
        seconds: u32::MAX,
        fps: u32::MAX,
        size: FrameSize::Large,
        include_chapters: false,
    };
    let clamped = asked.clamped();
    assert_eq!(clamped.seconds, MAX_SECONDS);
    assert_eq!(clamped.fps, MAX_FPS);
    assert_eq!(
        asked.frames(),
        MAX_FRAMES,
        "120 s x 30 fps is 3 600 frames, and each bound alone lets that through"
    );
}

#[test]
fn what_is_planned_is_what_is_written() {
    let (project, _) = session();
    let scratch = Scratch::new("agree");
    let options = TimelapseOptions {
        seconds: 5,
        fps: 15,
        size: FrameSize::Small,
        include_chapters: false,
    };
    let planned = plan(&project, options);
    let report = write(&project, options, &[], scratch.path()).expect("written");
    let decoded = decode(scratch.path());
    // ⛔ **Against the DECODED file, not against the report.** The first draft
    // compared `planned.frames` to `report.frames` — two values that come from
    // the same `options.frames()` call and therefore cannot disagree. Sabotage
    // found it: writing three fewer frames than the header declares left this
    // green while three other tests went red. What the dialog promises has to be
    // checked against what is in the bytes.
    assert_eq!(
        (planned.frames, planned.width, planned.height),
        (decoded.read, decoded.width, decoded.height),
        "the dialog promised one thing and the file holds another"
    );
    assert_eq!(
        report.frames, decoded.read,
        "and the report must name the frames that are really there"
    );
}

#[test]
fn the_timelapse_defaults_agree_with_the_front_end() {
    // ⛔ Trap 30: two places may name a value only if one derives from the
    // other or something holds them together. This is that something.
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/state/timelapse.ts");
    let Ok(source) = std::fs::read_to_string(&path) else {
        panic!("{} could not be read", path.display())
    };
    let Some(block) = source.split("DEFAULT_OPTIONS: TimelapseOptions = {").nth(1) else {
        panic!("{} no longer declares DEFAULT_OPTIONS", path.display())
    };
    let Some(block) = block.split("};").next() else {
        panic!(
            "{} declares an unterminated DEFAULT_OPTIONS",
            path.display()
        )
    };

    let rust = TimelapseOptions::default();
    for (field, expected) in [
        ("seconds", rust.seconds.to_string()),
        ("fps", rust.fps.to_string()),
        (
            "size",
            match rust.size {
                FrameSize::Small => "'small'".to_owned(),
                FrameSize::Large => "'large'".to_owned(),
            },
        ),
        ("includeChapters", rust.include_chapters.to_string()),
    ] {
        let wanted = format!("{field}: {expected}");
        assert!(
            block.contains(&wanted),
            "src/state/timelapse.ts must say `{wanted}` — Rust's default says so and the two must not drift.\nIt says:{block}"
        );
    }
}
