//! ⛔ **The audio editor's seam** — TASK-055A, FR-021.
//!
//! ⚠ These are about the SEAM, not the model: `the_audio_editor_is_non_destructive`
//! already asserts that reverse and the envelope are fields on the placement.
//! What is asserted here is what the panel is handed and what its gestures turn
//! into — including the two things a producer finds out by being told rather
//! than by hearing something wrong.

use wavelyne_app::editor::{audio_gesture, audio_view, AudioEditorEdit, EditorGainPoint};
use wavelyne_project::project::Project;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AudioSource, AudioSourceId, AuthorId, ClipId};

// ⚠ Workspace dependencies this test does not use.
use engine as _;
use freally_extract as _;
use freally_library as _;
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;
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

const BAR: u64 = 3840;
const SESSION_RATE: u32 = 48_000;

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

fn clip_of(op: &wavelyne_project::op::Operation) -> ClipId {
    let found = op.edits.iter().find_map(|edit| match &edit.target {
        wavelyne_project::op::Target::Clip { id } => Some(*id),
        _ => None,
    });
    match found {
        Some(id) => id,
        None => panic!("the operation named no clip"),
    }
}

/// A project with one audio clip, at `rate`.
fn session(rate: u32) -> (Project, ClipId) {
    let mut project = Project::new(AuthorId::nil(), "Waveform", 0);
    let track = Track::new(TrackKind::Audio, "Vocal");
    let track_id = track.id;
    commit(&mut project, ops::add_track(track), 1);

    let source = AudioSource {
        id: AudioSourceId::new(),
        name: "Take".to_owned(),
        path: Some("/takes/one.wav".to_owned()),
        embedded: false,
        channels: 1,
        sample_rate: rate,
        frames: 96_000,
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    };
    let op = commit(
        &mut project,
        ops::import_audio(source, track_id, 0, BAR, "Take"),
        2,
    );
    let id = clip_of(&op);
    (project, id)
}

/// Applies one editor edit, or says it was refused.
fn apply(project: &mut Project, edit: &AudioEditorEdit, at: i64) {
    match audio_gesture(project, edit) {
        Ok(gesture) => {
            commit(project, gesture, at);
        }
        Err(error) => panic!("the seam refused the edit: {error}"),
    }
}

#[test]
fn the_view_carries_what_the_panel_draws() {
    let (project, id) = session(SESSION_RATE);
    let view = match audio_view(&project, &id.to_string(), SESSION_RATE) {
        Ok(view) => view,
        Err(error) => panic!("the seam refused the clip: {error}"),
    };
    assert_eq!(view.clip, id.to_string());
    assert_eq!(view.length_ticks, BAR);
    assert_eq!(view.source_frames, 96_000);
    assert!(!view.reversed);
    assert!(view.gain_points.is_empty());
}

#[test]
fn a_rate_mismatch_is_reported_rather_than_left_to_be_heard() {
    // ⛔ Sample-rate conversion is not built (carried from TASK-053A), so a
    // 44.1 kHz file in a 48 kHz session plays sharp. A producer wondering why
    // their vocal is a semitone high deserves the sentence, and the sentence
    // needs BOTH numbers — which means the view has to carry both.
    let (project, id) = session(44_100);
    let view = match audio_view(&project, &id.to_string(), SESSION_RATE) {
        Ok(view) => view,
        Err(error) => panic!("the seam refused the clip: {error}"),
    };
    assert_eq!(view.source_rate, 44_100);
    assert_eq!(view.session_rate, SESSION_RATE);
    assert_ne!(
        view.source_rate, view.session_rate,
        "the panel can only warn about a mismatch it can see"
    );
}

#[test]
fn a_midi_clip_is_refused_with_the_editor_that_would_open_it() {
    // ⚠ The mirror of the roll's refusal. A producer who reached the wrong panel
    // is told which one is right, rather than shown an empty waveform.
    let mut project = Project::new(AuthorId::nil(), "Waveform", 0);
    let track = Track::new(TrackKind::Midi, "Keys");
    let track_id = track.id;
    commit(&mut project, ops::add_track(track), 1);

    let pattern = wavelyne_project::source::MidiSource::empty("Verse", BAR);
    let source = pattern.id;
    commit(&mut project, ops::add_midi_source(pattern), 2);
    let op = commit(
        &mut project,
        ops::place_pattern(track_id, source, 0, BAR, "Verse 1"),
        3,
    );
    let id = clip_of(&op);

    match audio_view(&project, &id.to_string(), SESSION_RATE) {
        Err(error) => assert!(
            error.contains("notes"),
            "the sentence should name what the clip holds: {error}"
        ),
        Ok(_) => panic!("a MIDI clip has no waveform"),
    }
}

#[test]
fn a_clip_that_is_not_there_is_refused_rather_than_drawn_empty() {
    let (project, _) = session(SESSION_RATE);
    assert!(audio_view(&project, &ClipId::new().to_string(), SESSION_RATE).is_err());
    assert!(audio_view(&project, "not-an-identifier", SESSION_RATE).is_err());
}

#[test]
fn reversing_and_normalising_go_through_as_one_operation_each() {
    let (mut project, id) = session(SESSION_RATE);
    apply(
        &mut project,
        &AudioEditorEdit::Reverse {
            clip: id.to_string(),
            on: true,
        },
        3,
    );
    apply(
        &mut project,
        &AudioEditorEdit::Normalize {
            clip: id.to_string(),
            on: true,
        },
        4,
    );
    let view = match audio_view(&project, &id.to_string(), SESSION_RATE) {
        Ok(view) => view,
        Err(error) => panic!("{error}"),
    };
    assert!(view.reversed);
    assert!(view.normalized);
}

#[test]
fn an_envelope_drawn_past_the_top_of_the_lane_is_clamped_not_refused() {
    // ⛔ A pointer dragged past the top of its own lane asked for the top —
    // exactly like a note's velocity. Refusing the gesture would make the last
    // pixel of a sweep throw the whole sweep away.
    let (mut project, id) = session(SESSION_RATE);
    apply(
        &mut project,
        &AudioEditorEdit::DrawEnvelope {
            clip: id.to_string(),
            points: vec![
                EditorGainPoint { tick: 0, gain: 1.9 },
                EditorGainPoint {
                    tick: 480,
                    gain: -0.4,
                },
            ],
        },
        3,
    );
    let view = match audio_view(&project, &id.to_string(), SESSION_RATE) {
        Ok(view) => view,
        Err(error) => panic!("{error}"),
    };
    let gains: Vec<f32> = view.gain_points.iter().map(|point| point.gain).collect();
    assert_eq!(gains, vec![1.0, 0.0]);
}

#[test]
fn an_envelope_drawn_out_of_order_still_commits() {
    // ⚠ A pointer moving left writes its points backwards, and the model refuses
    // an unsorted envelope — so the builder underneath has to sort. If it did
    // not, drawing right-to-left would be a gesture that silently did nothing.
    let (mut project, id) = session(SESSION_RATE);
    apply(
        &mut project,
        &AudioEditorEdit::DrawEnvelope {
            clip: id.to_string(),
            points: vec![
                EditorGainPoint {
                    tick: 960,
                    gain: 0.2,
                },
                EditorGainPoint { tick: 0, gain: 1.0 },
            ],
        },
        3,
    );
    let view = match audio_view(&project, &id.to_string(), SESSION_RATE) {
        Ok(view) => view,
        Err(error) => panic!("{error}"),
    };
    let ticks: Vec<u64> = view.gain_points.iter().map(|point| point.tick).collect();
    assert_eq!(ticks, vec![0, 960]);
}

#[test]
fn an_audio_gesture_on_a_midi_clip_is_refused_by_the_seam() {
    let mut project = Project::new(AuthorId::nil(), "Waveform", 0);
    let track = Track::new(TrackKind::Midi, "Keys");
    let track_id = track.id;
    commit(&mut project, ops::add_track(track), 1);
    let pattern = wavelyne_project::source::MidiSource::empty("Verse", BAR);
    let source = pattern.id;
    commit(&mut project, ops::add_midi_source(pattern), 2);
    let op = commit(
        &mut project,
        ops::place_pattern(track_id, source, 0, BAR, "Verse 1"),
        3,
    );
    let id = clip_of(&op);

    let refused = audio_gesture(
        &project,
        &AudioEditorEdit::Reverse {
            clip: id.to_string(),
            on: true,
        },
    );
    assert!(refused.is_err(), "a MIDI clip has no waveform to reverse");
}

#[test]
fn silencing_a_span_writes_four_points_rather_than_two() {
    // ⛔ Two points would ramp the whole clip down into the silence and back
    // out — a fade, not a silence. The two extra points hold unity at the edges.
    let (mut project, id) = session(SESSION_RATE);
    apply(
        &mut project,
        &AudioEditorEdit::Silence {
            clip: id.to_string(),
            from_tick: 960,
            to_tick: 1920,
        },
        3,
    );
    let view = match audio_view(&project, &id.to_string(), SESSION_RATE) {
        Ok(view) => view,
        Err(error) => panic!("{error}"),
    };
    let drawn: Vec<(u64, f32)> = view
        .gain_points
        .iter()
        .map(|point| (point.tick, point.gain))
        .collect();
    assert_eq!(
        drawn,
        vec![(959, 1.0), (960, 0.0), (1920, 0.0), (1921, 1.0)],
        "a silence needs an edge on each side"
    );
}

/// ⛔⛔ **CRAPP9 — THE EDGES OF A SILENCE HOLD THE ENVELOPE THAT WAS THERE.**
///
/// ▶ Both edge points were written at unity, so silencing one word of a take
/// whose envelope sat at 0.3 swelled the audio either side of it up to full
/// level — about +10 dB — and back down.
#[test]
fn a_silence_inside_a_quiet_envelope_does_not_swell_the_audio_around_it() {
    let (mut project, id) = session(SESSION_RATE);
    apply(
        &mut project,
        &AudioEditorEdit::DrawEnvelope {
            clip: id.to_string(),
            points: vec![
                EditorGainPoint { tick: 0, gain: 0.3 },
                EditorGainPoint {
                    tick: 3840,
                    gain: 0.3,
                },
            ],
        },
        3,
    );
    apply(
        &mut project,
        &AudioEditorEdit::Silence {
            clip: id.to_string(),
            from_tick: 960,
            to_tick: 1920,
        },
        4,
    );
    let view = match audio_view(&project, &id.to_string(), SESSION_RATE) {
        Ok(view) => view,
        Err(error) => panic!("{error}"),
    };
    let at = |tick: u64| {
        view.gain_points
            .iter()
            .find(|point| point.tick == tick)
            .map(|point| point.gain)
    };
    assert_eq!(
        at(959),
        Some(0.3),
        "the edge before the silence was written at {:?}, not the envelope's 0.3",
        at(959)
    );
    assert_eq!(at(1921), Some(0.3), "the edge after it was {:?}", at(1921));
    // ⚠ And the envelope's own ends survive.
    assert_eq!(at(0), Some(0.3));
    assert_eq!(at(3840), Some(0.3));
}

/// ⚠ A ramp is read AT the edge, not rounded to either end of it.
#[test]
fn a_silence_on_a_ramp_holds_the_ramp_at_its_edges() {
    let (mut project, id) = session(SESSION_RATE);
    apply(
        &mut project,
        &AudioEditorEdit::DrawEnvelope {
            clip: id.to_string(),
            points: vec![
                EditorGainPoint { tick: 0, gain: 0.0 },
                EditorGainPoint {
                    tick: 4000,
                    gain: 1.0,
                },
            ],
        },
        3,
    );
    apply(
        &mut project,
        &AudioEditorEdit::Silence {
            clip: id.to_string(),
            from_tick: 1001,
            to_tick: 1999,
        },
        4,
    );
    let view = match audio_view(&project, &id.to_string(), SESSION_RATE) {
        Ok(view) => view,
        Err(error) => panic!("{error}"),
    };
    let edge = |tick: u64| {
        view.gain_points
            .iter()
            .find(|point| point.tick == tick)
            .map_or(f32::NAN, |point| point.gain)
    };
    assert!((edge(1000) - 0.25).abs() < 1e-6, "before: {}", edge(1000));
    assert!((edge(2000) - 0.5).abs() < 1e-6, "after: {}", edge(2000));
}

#[test]
fn a_second_silence_keeps_the_first_rather_than_replacing_it() {
    // ⚠ Silencing two words of a vocal is two gestures, and the second must
    // not undo the first.
    let (mut project, id) = session(SESSION_RATE);
    apply(
        &mut project,
        &AudioEditorEdit::Silence {
            clip: id.to_string(),
            from_tick: 480,
            to_tick: 960,
        },
        3,
    );
    apply(
        &mut project,
        &AudioEditorEdit::Silence {
            clip: id.to_string(),
            from_tick: 2880,
            to_tick: 3360,
        },
        4,
    );
    let view = match audio_view(&project, &id.to_string(), SESSION_RATE) {
        Ok(view) => view,
        Err(error) => panic!("{error}"),
    };
    assert_eq!(
        view.gain_points.len(),
        8,
        "both silences should still be there"
    );
    assert!(view
        .gain_points
        .iter()
        .any(|point| point.tick == 480 && point.gain == 0.0));
    assert!(view
        .gain_points
        .iter()
        .any(|point| point.tick == 2880 && point.gain == 0.0));
}

#[test]
fn silencing_the_same_span_twice_does_not_stack_up_points() {
    // ⛔ An envelope has a bound, and a producer pressing the same button
    // twice must not walk towards it. The points inside the span are replaced,
    // not added to.
    //
    // ⚠ And the SECOND press writes no operation at all — `Ok(None)` — so it
    // leaves no undo step for a gesture that changed nothing. That is the
    // project's rule for every edit, and this is where it shows up for silence.
    let (mut project, id) = session(SESSION_RATE);
    let silence = AudioEditorEdit::Silence {
        clip: id.to_string(),
        from_tick: 960,
        to_tick: 1920,
    };
    apply(&mut project, &silence, 3);

    let again = match audio_gesture(&project, &silence) {
        Ok(gesture) => gesture,
        Err(error) => panic!("the seam refused it: {error}"),
    };
    match project.commit(again, 4) {
        Ok(None) => {}
        other => panic!("a second identical silence should change nothing: {other:?}"),
    }

    let view = match audio_view(&project, &id.to_string(), SESSION_RATE) {
        Ok(view) => view,
        Err(error) => panic!("{error}"),
    };
    assert_eq!(view.gain_points.len(), 4);
}

#[test]
fn a_silence_that_overlaps_an_older_one_replaces_its_edges() {
    // ⚠ Two overlapping silences must not leave the first one's unity point
    // stranded INSIDE the second — a pinhole of full level in the middle of what
    // a producer asked to be quiet.
    let (mut project, id) = session(SESSION_RATE);
    apply(
        &mut project,
        &AudioEditorEdit::Silence {
            clip: id.to_string(),
            from_tick: 960,
            to_tick: 1920,
        },
        3,
    );
    apply(
        &mut project,
        &AudioEditorEdit::Silence {
            clip: id.to_string(),
            from_tick: 1440,
            to_tick: 2880,
        },
        4,
    );
    let view = match audio_view(&project, &id.to_string(), SESSION_RATE) {
        Ok(view) => view,
        Err(error) => panic!("{error}"),
    };
    let loud: Vec<u64> = view
        .gain_points
        .iter()
        .filter(|point| point.gain > 0.5 && point.tick > 1440 && point.tick < 2880)
        .map(|point| point.tick)
        .collect();
    assert!(
        loud.is_empty(),
        "a full-level point survived inside the second silence: {loud:?}"
    );
}

#[test]
fn a_silence_with_no_span_in_it_is_refused() {
    // ⚠ A click rather than a drag selects nothing, and a silence of nothing
    // is a gesture that would write four points and change no sound.
    let (project, id) = session(SESSION_RATE);
    assert!(audio_gesture(
        &project,
        &AudioEditorEdit::Silence {
            clip: id.to_string(),
            from_tick: 960,
            to_tick: 960,
        },
    )
    .is_err());
    assert!(audio_gesture(
        &project,
        &AudioEditorEdit::Silence {
            clip: id.to_string(),
            from_tick: 1920,
            to_tick: 960,
        },
    )
    .is_err());
}
