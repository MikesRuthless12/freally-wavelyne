//! ⛔ **The two things the audio editor cannot answer without the samples** —
//! TASK-055A.
//!
//! DC offset removal and the sample-level waveform both read the file. Every
//! other audio edit is a field on the placement and is tested without one; these
//! two write a real `.wav` and read it back, because a test that stubbed the
//! read would assert the stub.

use std::path::PathBuf;

use wavelyne_app::editor::{audio_gesture, audio_view, transients, wave_window, AudioEditorEdit};
use wavelyne_audio::wav::TakeWriter;
use wavelyne_project::project::Project;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AudioSource, AudioSourceId, AuthorId, ClipId};

// ⚠ Workspace dependencies this test does not use.
use engine as _;
use freally_extract as _;
use freally_library as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use serde_json as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;

const BAR: u64 = 3840;
const RATE: u32 = 48_000;
const FRAMES: usize = 4_800;
/// ⚠ Big enough to be unmistakable and small enough to be legal.
const OFFSET: f32 = 0.25;

fn commit(
    project: &mut Project,
    gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
    at: i64,
) -> wavelyne_project::op::Operation {
    match project.commit(gesture, at) {
        Ok(Some(op)) => op,
        other => panic!("the gesture did not commit: {other:?}"),
    }
}

/// Writes a mono file whose samples average exactly `offset`.
///
/// ⚠ A sine plus a constant: the sine averages to nothing over whole cycles, so
/// what is left is the constant — which is what "DC offset" means and what the
/// measurement has to find under a signal rather than in silence.
fn write_wav(path: &PathBuf, offset: f32) {
    let mut writer = match TakeWriter::create(path, 1, RATE) {
        Ok(writer) => writer,
        Err(error) => panic!("the take file could not be created: {error}"),
    };
    // ⚠ Ten whole cycles over the file, so the sine's own mean really is zero.
    let samples: Vec<f32> = (0..FRAMES)
        .map(|frame| {
            #[allow(clippy::cast_precision_loss)]
            let phase = frame as f32 / FRAMES as f32;
            offset + 0.5 * (phase * 10.0 * std::f32::consts::TAU).sin()
        })
        .collect();
    if let Err(error) = writer.write(&samples) {
        panic!("the take file could not be written: {error}");
    }
    if let Err(error) = writer.finish() {
        panic!("the take file could not be finished: {error}");
    }
}

/// ⛔ **Writes a file with hits in it**, so the onset detector has something
/// to find: `count` short bursts of full scale, evenly spaced, in silence.
fn write_hits(path: &PathBuf, count: usize, frames: usize) {
    let mut writer = match TakeWriter::create(path, 1, RATE) {
        Ok(writer) => writer,
        Err(error) => panic!("the take file could not be created: {error}"),
    };
    let gap = frames / count.max(1);
    let samples: Vec<f32> = (0..frames)
        .map(|frame| {
            // ⚠ A short burst, not a step: an onset is a rise, and a level
            // that never came down again would be one hit however long it ran.
            if frame % gap < 512 {
                0.9
            } else {
                0.0
            }
        })
        .collect();
    if let Err(error) = writer.write(&samples) {
        panic!("the take file could not be written: {error}");
    }
    if let Err(error) = writer.finish() {
        panic!("the take file could not be finished: {error}");
    }
}

/// A project with one audio clip pointing at a real file.
///
/// ⚠ Named per test, like `an_arrangement_plays`: these run in parallel and
/// two of them writing one path is a flake nobody would find twice.
fn session(name: &str, offset: f32) -> (Project, ClipId) {
    session_with(name, &|path| write_wav(path, offset))
}

/// The same, with whatever file the caller writes.
///
/// ⚠ One fixture, two shapes: the DC tests want a signal with a mean and the
/// transient tests want hits. A second copy of the project-building half would
/// be a second place for the import to drift.
fn session_with(name: &str, write: &dyn Fn(&PathBuf)) -> (Project, ClipId) {
    let path = std::env::temp_dir().join(format!("wavelyne-audio-editor-{name}.wav"));
    let _ = std::fs::remove_file(&path);
    write(&path);

    let mut project = Project::new(AuthorId::nil(), "Waveform", 0);
    let track = Track::new(TrackKind::Audio, "Vocal");
    let track_id = track.id;
    commit(&mut project, ops::add_track(track), 1);

    let source = AudioSource {
        id: AudioSourceId::new(),
        name: "Take".to_owned(),
        path: Some(path.to_string_lossy().into_owned()),
        embedded: false,
        channels: 1,
        sample_rate: RATE,
        frames: FRAMES as u64,
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    };
    let source_id = source.id;
    let op = commit(
        &mut project,
        ops::import_audio(source, track_id, 0, BAR, "Take"),
        2,
    );
    let clip = op.edits.iter().find_map(|edit| match &edit.target {
        wavelyne_project::op::Target::Clip { id } => Some(*id),
        _ => None,
    });
    let Some(clip) = clip else {
        panic!("the import named no clip");
    };
    let _ = source_id;
    (project, clip)
}

/// The source one clip plays.
fn source_of(project: &Project, clip: ClipId) -> String {
    match project
        .clip(clip)
        .and_then(|found| found.content.audio_source())
    {
        Some(id) => id.to_string(),
        None => panic!("the clip has no source"),
    }
}

#[test]
fn removing_dc_measures_the_file_and_stores_what_it_found() {
    const NAME: &str = "dc-measured";
    // ⛔ A MEASURED number, not a flag — see `Clip::dc_offset`. The audio thread
    // subtracts a constant it was handed; it never computes one.
    let (mut project, clip) = session(NAME, OFFSET);
    let gesture = match audio_gesture(
        &project,
        &AudioEditorEdit::RemoveDc {
            clip: clip.to_string(),
            on: true,
        },
    ) {
        Ok(gesture) => gesture,
        Err(error) => panic!("the seam refused it: {error}"),
    };
    commit(&mut project, gesture, 3);

    let view = match audio_view(&project, &clip.to_string(), RATE) {
        Ok(view) => view,
        Err(error) => panic!("{error}"),
    };
    assert!(
        (view.dc_offset - OFFSET).abs() < 0.01,
        "the measured offset should be the one in the file, not {}",
        view.dc_offset
    );
}

#[test]
fn a_file_with_no_offset_measures_as_none() {
    const NAME: &str = "dc-none";
    // ⚠ The control. Without it, a measurement that always answered 0.25 would
    // pass the test above.
    let (mut project, clip) = session(NAME, 0.0);
    let gesture = match audio_gesture(
        &project,
        &AudioEditorEdit::RemoveDc {
            clip: clip.to_string(),
            on: true,
        },
    ) {
        Ok(gesture) => gesture,
        Err(error) => panic!("the seam refused it: {error}"),
    };
    commit(&mut project, gesture, 3);

    let view = match audio_view(&project, &clip.to_string(), RATE) {
        Ok(view) => view,
        Err(error) => panic!("{error}"),
    };
    assert!(view.dc_offset.abs() < 0.01, "{}", view.dc_offset);
}

#[test]
fn turning_dc_removal_off_puts_the_offset_back_to_zero() {
    const NAME: &str = "dc-off";
    let (mut project, clip) = session(NAME, OFFSET);
    for (at, on) in [(3, true), (4, false)] {
        let gesture = match audio_gesture(
            &project,
            &AudioEditorEdit::RemoveDc {
                clip: clip.to_string(),
                on,
            },
        ) {
            Ok(gesture) => gesture,
            Err(error) => panic!("the seam refused it: {error}"),
        };
        commit(&mut project, gesture, at);
    }
    let view = match audio_view(&project, &clip.to_string(), RATE) {
        Ok(view) => view,
        Err(error) => panic!("{error}"),
    };
    assert_eq!(view.dc_offset, 0.0);
}

#[test]
fn a_window_of_the_waveform_comes_back_bucketed_for_the_canvas() {
    const NAME: &str = "window";
    // ⛔ What the peak cache cannot answer: a window narrower than one of its
    // buckets. The columns asked for are the columns returned.
    let (project, clip) = session(NAME, 0.0);
    let source = source_of(&project, clip);
    let window = match wave_window(&project, &source, 0, 480, 120) {
        Ok(window) => window,
        Err(error) => panic!("{error}"),
    };
    assert_eq!(window.low.len(), 120);
    assert_eq!(window.high.len(), 120);
    assert!(
        window.high.iter().any(|value| *value > 0.1),
        "a sine window should have something in it"
    );
    assert!(window.low.iter().any(|value| *value < -0.1));
}

#[test]
fn every_column_of_a_window_narrower_than_the_canvas_is_filled() {
    const NAME: &str = "window-narrow";
    // ⛔ Ten frames across a hundred and twenty columns. Without the one-frame
    // floor per bucket, `first == last` for most of them, nothing is read, and
    // the waveform draws as a comb of gaps.
    //
    // ⚠ **The window starts at frame 100, not at zero.** An earlier version
    // of this test read from the start, where the sine is passing through zero —
    // so a gap and a genuine zero looked the same and the assertion was vacuous.
    // It went GREEN with the floor removed. Here the signal is near its peak,
    // and a gap is the only thing that can make a column empty.
    let (project, clip) = session(NAME, 0.0);
    let source = source_of(&project, clip);
    let window = match wave_window(&project, &source, 100, 10, 120) {
        Ok(window) => window,
        Err(error) => panic!("{error}"),
    };
    let empty = window.high.iter().filter(|value| value.abs() < 0.1).count();
    assert_eq!(
        empty, 0,
        "{empty} of 120 columns drew nothing over a signal that is near full scale"
    );
}

#[test]
fn a_window_past_the_end_of_the_file_is_silence_rather_than_an_error() {
    const NAME: &str = "window-past";
    // ⚠ A producer scrolled there. Silence is what is there.
    let (project, clip) = session(NAME, 0.0);
    let source = source_of(&project, clip);
    let window = match wave_window(&project, &source, 1_000_000, 480, 64) {
        Ok(window) => window,
        Err(error) => panic!("past the end is not an error: {error}"),
    };
    assert_eq!(window.frames, 0);
    assert!(window.low.iter().all(|value| *value == 0.0));
}

#[test]
fn a_window_asking_for_more_than_the_bounds_is_refused() {
    const NAME: &str = "window-bounds";
    // ⛔ Bounds, because a request that crossed the seam is untrusted input: a
    // window of ten million columns is an allocation, not a drawing.
    let (project, clip) = session(NAME, 0.0);
    let source = source_of(&project, clip);
    assert!(wave_window(&project, &source, 0, 480, 0).is_err());
    assert!(wave_window(&project, &source, 0, 480, 1_000_000).is_err());
    assert!(wave_window(&project, &source, 0, 0, 64).is_err());
    assert!(wave_window(&project, &source, 0, u64::MAX, 64).is_err());
}

#[test]
fn a_window_of_a_source_that_is_not_there_is_refused() {
    const NAME: &str = "window-missing";
    let (project, _) = session(NAME, 0.0);
    assert!(wave_window(&project, "not-a-source", 0, 480, 64).is_err());
    assert!(wave_window(&project, &AudioSourceId::new().to_string(), 0, 480, 64).is_err());
}

// ── ⛔ Transient markers — carried from TASK-055A ─────────────────────────

#[test]
fn the_hits_in_a_take_are_found() {
    // ⛔ **The claim.** The audio editor drew a waveform and left a producer to
    // find every hit by eye. TASK-055A carried this rather than write a second
    // onset detector; `wavelyne_explorer::onsets` is the one, and this is the seam
    // that asks it about a CLIP.
    // ⚠ A second of audio, not a tenth: four hits in 100 ms are 25 ms apart,
    // which is inside `MIN_GAP_HOPS` — that is a flam, and the detector is right
    // to call it one hit. A fixture has to be a thing a producer would play.
    let (project, clip) = session_with("hits", &|path| write_hits(path, 4, RATE as usize));
    let found = match transients(&project, &clip.to_string()) {
        Ok(found) => found,
        Err(error) => panic!("the scan refused: {error}"),
    };
    assert!(
        (3..=5).contains(&found.len()),
        "four hits came back as {}: {found:?}",
        found.len()
    );
    // ⚠ In frames from the start of the CLIP, so the panel draws them against
    // the same axis as its waveform.
    assert!(found.iter().all(|frame| *frame < u64::from(RATE)));
    // ⚠ And in order, because they are drawn left to right.
    assert!(found.windows(2).all(|pair| pair[0] < pair[1]));
}

#[test]
fn a_trimmed_clip_finds_the_hits_it_plays_and_measures_them_from_its_own_start() {
    // ⛔ **Two ways to get this wrong, and both look plausible.** A scan that
    // began at the FILE's start would find hits the producer trimmed away; one
    // that answered in the SOURCE's frames would draw every marker offset by the
    // trim. ⚠ The fixture puts a hit early and another late, then trims past
    // the first.
    let (mut project, clip) = session_with("trimmed", &|path| write_hits(path, 4, RATE as usize));
    // ⚠ Half a second in, which is past the first two hits.
    let gesture = match audio_gesture(
        &project,
        &AudioEditorEdit::MoveStart {
            clip: clip.to_string(),
            frame: u64::from(RATE) / 2,
        },
    ) {
        Ok(gesture) => gesture,
        Err(error) => panic!("the trim refused: {error}"),
    };
    let _ = commit(&mut project, gesture, 3);

    let found = match transients(&project, &clip.to_string()) {
        Ok(found) => found,
        Err(error) => panic!("the scan refused: {error}"),
    };
    assert!(!found.is_empty(), "a trimmed clip found no hits at all");
    // ⛔ **From the CLIP's start.** The remaining material is half a second
    // long, so every marker is inside that — an answer in source frames would
    // put them all past it.
    assert!(
        found.iter().all(|frame| *frame < u64::from(RATE) / 2),
        "the markers are in the source's frames, not the clip's: {found:?}"
    );
    // ⚠ And there are fewer than the whole file has: the trimmed-away hits
    // are gone rather than shifted.
    assert!(found.len() < 4, "the trimmed-away hits were still found");
}

/// ⛔⛔ **IA4 — THE RIGHT HALF OF A SPLIT SCANS ITS OWN HALF.** A split, a cut
/// and a trim from the left move `content_offset_ticks` and leave
/// `source_start_frame` alone. The scan read the bare field, so the tail of a
/// split take drew markers for the hits in its HEAD — hits it does not play.
#[test]
fn the_tail_of_a_split_take_finds_only_the_hits_it_plays() {
    // Four hits over the first second; the clip is two bars (4 s at 120 BPM).
    let (mut project, clip) = session_with("split", &|path| write_hits(path, 4, RATE as usize));
    // ⚠ Cut at half a second (960 ticks at 120 BPM): the right half plays the
    // file from 24 000 frames, past the first two hits.
    let Some(split) = ops::split_clip(&project, clip, 960) else {
        panic!("the split was refused");
    };
    let op = commit(&mut project, split, 3);
    let tail = op
        .edits
        .iter()
        .find_map(|edit| match &edit.target {
            wavelyne_project::op::Target::Clip { id } if *id != clip => Some(*id),
            _ => None,
        })
        .expect("the split made a right half");

    let found = match transients(&project, &tail.to_string()) {
        Ok(found) => found,
        Err(error) => panic!("the scan refused: {error}"),
    };
    assert!(!found.is_empty(), "the tail found no hits at all");
    assert!(
        found.len() < 4,
        "⛔ the tail of the split found {} hits — it scanned the head of the take: {found:?}",
        found.len()
    );
    assert!(
        found.iter().all(|frame| *frame < u64::from(RATE) / 2),
        "the markers are not measured from the tail's own start: {found:?}"
    );
}

#[test]
fn the_head_of_a_split_take_finds_only_the_hits_it_plays() {
    // ⛔⛔ Review of 2026-09-25 (item 7): the scan read from the clip's start to
    // the end of the FILE, so the HEAD of a split answered with the tail's hits
    // too — markers past its own end — and a short clip over a long take read
    // up to ten minutes it does not play.
    let (mut project, clip) =
        session_with("split-head", &|path| write_hits(path, 4, RATE as usize));
    let Some(split) = ops::split_clip(&project, clip, 960) else {
        panic!("the split was refused");
    };
    commit(&mut project, split, 3);
    // ⚠ The left half keeps the original id and plays the file's first half
    // second: 24 000 frames, two of the four hits.
    let played = u64::from(RATE) / 2;
    let found = match transients(&project, &clip.to_string()) {
        Ok(found) => found,
        Err(error) => panic!("the scan refused: {error}"),
    };
    assert!(!found.is_empty(), "the head found no hits at all");
    assert!(
        found.iter().all(|frame| *frame < played),
        "⛔ the head of the split found hits past its own end — it scanned the tail's: {found:?}"
    );
}

#[test]
fn a_take_with_no_hits_in_it_answers_with_none() {
    // ⚠ The other half: a detector that found hits in silence would put
    // markers all over a pad and a producer would stop trusting them.
    let (project, clip) = session_with("smooth", &|path| write_wav(path, 0.0));
    let found = match transients(&project, &clip.to_string()) {
        Ok(found) => found,
        Err(error) => panic!("the scan refused: {error}"),
    };
    assert!(
        found.len() <= 1,
        "a steady sine gave {} markers: {found:?}",
        found.len()
    );
}

#[test]
fn a_clip_of_notes_is_refused_with_a_sentence_that_says_which_editor() {
    // ⚠ The mirror of every other refusal in this seam.
    let mut project = Project::new(AuthorId::nil(), "Notes", 0);
    let track = Track::new(TrackKind::Midi, "Keys");
    let track_id = track.id;
    commit(&mut project, ops::add_track(track), 1);
    let source = wavelyne_project::source::MidiSource::empty("Verse", BAR);
    let source_id = source.id;
    commit(&mut project, ops::add_midi_source(source), 2);
    commit(
        &mut project,
        ops::place_pattern(track_id, source_id, 0, BAR, "Verse"),
        3,
    );
    let clip = project.clips_between(track_id, 0, u64::MAX)[0].id;

    match transients(&project, &clip.to_string()) {
        Err(error) => assert!(error.contains("notes"), "the sentence was {error}"),
        Ok(found) => panic!("a MIDI clip answered with {found:?}"),
    }
}

#[test]
fn a_source_whose_file_has_moved_says_so_rather_than_panicking() {
    let (project, clip) = session_with("moved-hits", &|path| write_hits(path, 2, FRAMES));
    // ⚠ The file is deleted out from under the project, which is exactly what
    // happens when somebody tidies their samples folder.
    let path = std::env::temp_dir().join("wavelyne-audio-editor-moved-hits.wav");
    let _ = std::fs::remove_file(&path);
    assert!(transients(&project, &clip.to_string()).is_err());
}
