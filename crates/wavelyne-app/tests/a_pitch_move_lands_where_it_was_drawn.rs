//! ⛔⛔ **A PITCH MOVE LANDS ON THE MATERIAL IT WAS DRAWN OVER** — TASK-412.
//!
//! A span is chosen on the waveform in TICKS from the clip's start; the move is
//! kept in the SOURCE's frames, so a trim, a split or a tempo change cannot slide
//! it off the word it was put on. `editor::pitch_move_gesture` turns one into the
//! other through the window playback reads (`clipwindow::source_start_of`, the
//! warp rate), and `editor::audio_view` turns it back to draw it. These pin that
//! mapping for every way a clip reads its file: plain, trimmed, reversed,
//! repeating and stretched — and the refusals.

use wavelyne_app::editor::{audio_gesture, audio_view, pitch_move_gesture, AudioEditorEdit};
use wavelyne_project::clip::{ClipContent, PitchMove, StretchMode, WarpMarker};
use wavelyne_project::project::Project;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AudioSource, AudioSourceId, AuthorId, ClipId};

// ⚠ Workspace dependencies this test binary does not use directly.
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
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;

const RATE: u32 = 48_000;
/// One second at 120 BPM, 960 PPQ.
const SECOND: u64 = 1_920;

fn commit(project: &mut Project, gesture: ops::Gesture) {
    match project.commit(gesture, 1) {
        Ok(Some(_)) => {}
        other => panic!("the gesture did not land: {other:?}"),
    }
}

/// A project with one audio clip of a `seconds`-long source, `ticks` long.
fn session(seconds: u64, ticks: u64) -> (Project, ClipId) {
    session_of(seconds, ticks, RATE, None)
}

/// [`session`] of a source at `rate`, kept at `path`.
fn session_of(seconds: u64, ticks: u64, rate: u32, path: Option<String>) -> (Project, ClipId) {
    let mut project = Project::new(AuthorId::nil(), "Drawn", 0);
    let track = Track::new(TrackKind::Audio, "Vocal");
    let id = track.id;
    commit(&mut project, ops::add_track(track));
    let source = AudioSource {
        id: AudioSourceId::new(),
        name: "take".to_owned(),
        path,
        embedded: false,
        channels: 2,
        sample_rate: rate,
        frames: seconds * u64::from(rate),
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    };
    commit(
        &mut project,
        ops::import_audio(source, id, 0, ticks, "take"),
    );
    let clip = project.clips_on(id)[0].id;
    (project, clip)
}

fn change(project: &mut Project, clip: ClipId, edit: ops::AudioClipEdit) {
    let Some(gesture) = ops::edit_audio_clip(project, clip, edit) else {
        panic!("the edit was refused");
    };
    commit(project, gesture);
}

/// Moves `from..to` ticks by `semitones`, and answers the clip's moves.
fn moved(
    project: &mut Project,
    clip: ClipId,
    from: u64,
    to: u64,
    semitones: i32,
) -> Vec<PitchMove> {
    let gesture = match pitch_move_gesture(project, &clip.to_string(), from, to, semitones, 0) {
        Ok((gesture, _)) => gesture,
        Err(why) => panic!("the move was refused: {why}"),
    };
    commit(project, gesture);
    match project.clip(clip).map(|held| &held.content) {
        Some(ClipContent::Audio { pitch_moves, .. }) => pitch_moves.clone(),
        other => panic!("not an audio clip: {other:?}"),
    }
}

/// The spans the editor draws, in ticks.
fn drawn(project: &Project, clip: ClipId) -> Vec<(u64, u64, i8)> {
    match audio_view(project, &clip.to_string(), RATE) {
        Ok(view) => view
            .pitch_moves
            .iter()
            .map(|step| (step.from_tick, step.to_tick, step.semitones))
            .collect(),
        Err(why) => panic!("the view was refused: {why}"),
    }
}

fn frames(moves: &[PitchMove]) -> Vec<(u64, u64)> {
    moves
        .iter()
        .map(|step| (step.start_frame, step.end_frame))
        .collect()
}

#[test]
fn a_plain_clip_moves_the_frames_under_the_span_and_draws_it_back_there() {
    let (mut project, clip) = session(2, 2 * SECOND);
    let moves = moved(&mut project, clip, SECOND / 2, SECOND, 4);
    assert_eq!(frames(&moves), vec![(24_000, 48_000)]);
    assert_eq!(moves[0].semitones, 4);
    assert_eq!(drawn(&project, clip), vec![(SECOND / 2, SECOND, 4)]);
    // ⚠ A second move goes AFTER the first: where two overlap, the later wins.
    let moves = moved(&mut project, clip, 0, SECOND, -2);
    assert_eq!(frames(&moves), vec![(24_000, 48_000), (0, 48_000)]);
}

#[test]
fn a_trimmed_clip_moves_the_material_it_shows_and_a_later_trim_keeps_it_there() {
    let (mut project, clip) = session(3, 3 * SECOND);
    // A second off the front: the clip now starts one second into its take.
    let trim = ops::trim_clip(&project, clip, SECOND, 2 * SECOND, SECOND);
    commit(&mut project, trim);
    let moves = moved(&mut project, clip, 0, SECOND / 2, 3);
    assert_eq!(frames(&moves), vec![(48_000, 72_000)]);
    assert_eq!(drawn(&project, clip), vec![(0, SECOND / 2, 3)]);
    // ⛔ A quarter of a second more off the front: the move stays on its
    // material — its frames do not change — so what is left of it is drawn
    // from the clip's new start, a quarter of a second long, never slid on.
    let trim = ops::trim_clip(
        &project,
        clip,
        SECOND * 5 / 4,
        SECOND * 7 / 4,
        SECOND * 5 / 4,
    );
    commit(&mut project, trim);
    let Some(ClipContent::Audio { pitch_moves, .. }) = project.clip(clip).map(|c| &c.content)
    else {
        panic!("not audio");
    };
    assert_eq!(frames(pitch_moves), vec![(48_000, 72_000)]);
    assert_eq!(drawn(&project, clip), vec![(0, SECOND / 4, 3)]);
}

#[test]
fn a_reversed_clip_moves_what_it_plays_there_from_the_far_end() {
    let (mut project, clip) = session(2, 2 * SECOND);
    change(&mut project, clip, ops::AudioClipEdit::Reversed(true));
    // The first half-second HEARD is the take's last half-second.
    let moves = moved(&mut project, clip, 0, SECOND / 2, 5);
    assert_eq!(frames(&moves), vec![(72_000, 96_000)]);
    assert_eq!(drawn(&project, clip), vec![(0, SECOND / 2, 5)]);
}

#[test]
fn a_repeating_clip_moves_its_material_in_every_repeat_split_where_it_wraps() {
    let (mut project, clip) = session(1, 2 * SECOND);
    commit(&mut project, ops::set_clip_loop(clip, true));
    // 0.75 s to 1.25 s crosses the wrap at 1 s.
    let moves = moved(&mut project, clip, SECOND * 3 / 4, SECOND * 5 / 4, 2);
    assert_eq!(frames(&moves), vec![(36_000, 48_000), (0, 12_000)]);
}

#[test]
fn a_span_shorter_than_a_frame_on_a_repeating_clip_moves_nothing_rather_than_everything() {
    // ⛔ 425.2: a span whose two ends fall on the same frame wrapped as a whole
    // repeat — its start and end the same place in the material — and moved
    // every frame of it. 999 BPM over an 8 kHz take: a tick is half a frame.
    let (mut project, clip) = session_of(1, 1_000, 8_000, None);
    commit(&mut project, ops::set_tempo(999.0));
    commit(&mut project, ops::set_clip_loop(clip, true));
    if let Ok((gesture, _)) = pitch_move_gesture(&project, &clip.to_string(), 0, 1, 3, 0) {
        commit(&mut project, gesture);
    }
    let moves = match project.clip(clip).map(|held| &held.content) {
        Some(ClipContent::Audio { pitch_moves, .. }) => frames(pitch_moves),
        other => panic!("not an audio clip: {other:?}"),
    };
    assert!(
        moves.iter().all(|(from, to)| to - from <= 1),
        "⛔ a tick's span moved {moves:?} of an 8 000-frame take"
    );
}

#[test]
fn the_moved_audio_made_first_is_what_the_committed_move_plays_even_past_the_most_moves() {
    // ⛔ 425.2: `audio_pitch_move` makes the rendition BEFORE it commits, from
    // the plan this answers. Past `MAX_PITCH_MOVES` the builder lets the oldest
    // move go — and the plan was named from every move as asked, so the bar made
    // a rendition of a clip that never existed while the committed move played
    // unmoved until the background worker reached the real one.
    let path = std::env::temp_dir().join("wavelyne-drawn-take.wav");
    let (mut project, clip) = session_of(2, 2 * SECOND, RATE, Some(path.display().to_string()));
    let most = u64::try_from(wavelyne_project::clip::MAX_PITCH_MOVES).unwrap_or(u64::MAX);
    let full: Vec<PitchMove> = (0..most)
        .map(|i| PitchMove {
            start_frame: i * 100,
            end_frame: i * 100 + 50,
            semitones: 1,
            cents: 0,
        })
        .collect();
    change(&mut project, clip, ops::AudioClipEdit::PitchMoves(full));
    let (gesture, planned) = match pitch_move_gesture(&project, &clip.to_string(), 0, SECOND, -3, 0)
    {
        Ok(answer) => answer,
        Err(why) => panic!("the move was refused: {why}"),
    };
    commit(&mut project, gesture);
    let committed = project
        .clip(clip)
        .and_then(|held| wavelyne_app::rendition::plan(&project, held));
    assert_eq!(
        planned.map(|plan| plan.key),
        committed.map(|plan| plan.key),
        "⛔ the rendition made first is not the one the committed clip plays"
    );
}

#[test]
fn a_stretched_clip_moves_the_material_its_span_walks_over() {
    // Two seconds of take tied to three seconds of grid: two thirds of a frame
    // of take per frame of timeline.
    let (mut project, clip) = session(2, 3 * SECOND);
    change(
        &mut project,
        clip,
        ops::AudioClipEdit::WarpMarkers(vec![
            WarpMarker {
                source_frame: 0,
                tick: 0,
            },
            WarpMarker {
                source_frame: 96_000,
                tick: 3 * SECOND,
            },
        ]),
    );
    change(
        &mut project,
        clip,
        ops::AudioClipEdit::Stretch(StretchMode::Stretch),
    );
    let moves = moved(&mut project, clip, SECOND, 2 * SECOND, 7);
    assert_eq!(frames(&moves), vec![(32_000, 64_000)]);
    assert_eq!(drawn(&project, clip), vec![(SECOND, 2 * SECOND, 7)]);
}

#[test]
fn a_move_of_nothing_or_over_nothing_is_refused_with_a_sentence() {
    let (project, clip) = session(1, SECOND);
    let id = clip.to_string();
    for (from, to, semitones, cents, says) in [
        (0, SECOND, 0, 0, "changes nothing"),
        (500, 500, 3, 0, "span with something"),
        (900, 100, 3, 0, "span with something"),
        (SECOND * 2, SECOND * 3, 3, 0, "span with something"),
    ] {
        match pitch_move_gesture(&project, &id, from, to, semitones, cents) {
            Err(why) => assert!(why.contains(says), "{why}"),
            Ok(_) => panic!("{from}..{to} by {semitones}/{cents} was accepted"),
        }
    }
    assert!(pitch_move_gesture(&project, "not a clip", 0, 10, 1, 0).is_err());
    // ⚠ Past the travel is held to it, not refused: the knob asked for the top.
    let Ok(((_, edits), _)) = pitch_move_gesture(&project, &id, 0, SECOND, 40, -90) else {
        panic!("a move past the travel was refused");
    };
    let Some(wavelyne_project::Value::Clip(held)) = edits.first().map(|edit| &edit.after) else {
        panic!("the move wrote no clip");
    };
    let ClipContent::Audio { pitch_moves, .. } = &held.content else {
        panic!("not audio");
    };
    assert_eq!((pitch_moves[0].semitones, pitch_moves[0].cents), (12, -50));
}

#[test]
fn clear_takes_every_move_off_in_one_operation() {
    let (mut project, clip) = session(2, 2 * SECOND);
    let _ = moved(&mut project, clip, 0, SECOND, 3);
    let _ = moved(&mut project, clip, SECOND, 2 * SECOND, -3);
    let gesture = match audio_gesture(
        &project,
        &AudioEditorEdit::ClearPitchMoves {
            clip: clip.to_string(),
        },
    ) {
        Ok(gesture) => gesture,
        Err(why) => panic!("clear was refused: {why}"),
    };
    assert_eq!(gesture.1.len(), 1, "one edit, so one press of undo");
    commit(&mut project, gesture);
    assert!(drawn(&project, clip).is_empty());
}
