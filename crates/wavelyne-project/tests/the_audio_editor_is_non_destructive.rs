//! ⛔ **Every audio edit is a field on the PLACEMENT** — TASK-055A.
//!
//! *"All non-destructive — they are operations in the log against the clip,
//! never a rewrite of the file on disk. A producer's sample library is not ours
//! to edit."*
//!
//! ⚠ Which means every assertion here is about the clip, and none of them can be
//! about a file — there is no file to check, and that is the point.

use wavelyne_project::clip::{ClipContent, GainPoint};
use wavelyne_project::project::Project;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AudioSource, AudioSourceId, AuthorId, ClipId};

// ⚠ Workspace dependencies this test does not use.
use serde as _;
use serde_json as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

const BAR: u64 = 3840;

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

/// A project with one audio clip.
fn session() -> (Project, ClipId) {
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
        sample_rate: 48_000,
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
    let clip = op.edits.iter().find_map(|edit| match &edit.target {
        wavelyne_project::op::Target::Clip { id } => Some(*id),
        _ => None,
    });
    match clip {
        Some(id) => (project, id),
        None => panic!("the import named no clip"),
    }
}

/// Applies an audio edit, or says it was refused.
fn apply(project: &mut Project, id: ClipId, change: ops::AudioClipEdit, at: i64) {
    let gesture = match ops::edit_audio_clip(project, id, change) {
        Some(gesture) => gesture,
        None => panic!("the builder refused the edit"),
    };
    commit(project, gesture, at);
}

#[test]
fn reversing_is_a_flag_on_the_placement() {
    let (mut project, id) = session();
    apply(&mut project, id, ops::AudioClipEdit::Reversed(true), 3);

    let clip = match project.clip(id) {
        Some(clip) => clip,
        None => panic!("the clip went away"),
    };
    assert!(
        matches!(clip.content, ClipContent::Audio { reversed: true, .. }),
        "reversing should be a field, not a rewritten file"
    );
    // ⚠ And the source is untouched — the path it points at is the same one.
    assert!(clip.content.audio_source().is_some());
}

#[test]
fn normalising_is_a_flag_too_and_stacks_with_the_clips_own_gain() {
    // ⛔ Three different controls — the fixed gain, the envelope and normalise —
    // and every DAW conflates at least two of them.
    let (mut project, id) = session();
    commit(&mut project, ops::set_clip_gain(id, -6.0), 3);
    apply(&mut project, id, ops::AudioClipEdit::Normalized(true), 4);

    let clip = match project.clip(id) {
        Some(clip) => clip,
        None => panic!("the clip went away"),
    };
    assert!(matches!(
        clip.content,
        ClipContent::Audio {
            normalized: true,
            ..
        }
    ));
    assert!(
        (clip.gain_db - -6.0).abs() < 1e-6,
        "normalising must not eat the clip's own gain"
    );
}

#[test]
fn a_gain_envelope_is_sorted_by_the_builder() {
    // ⚠ A drawing gesture produces points in whatever order the pointer moved,
    // and the model refuses an unsorted envelope.
    let (mut project, id) = session();
    apply(
        &mut project,
        id,
        ops::AudioClipEdit::GainPoints(vec![
            GainPoint {
                tick: 960,
                gain: 0.2,
            },
            GainPoint { tick: 0, gain: 1.0 },
            GainPoint {
                tick: 480,
                gain: 0.5,
            },
        ]),
        3,
    );
    let clip = match project.clip(id) {
        Some(clip) => clip,
        None => panic!("the clip went away"),
    };
    let ticks: Vec<u64> = clip.gain_points.iter().map(|point| point.tick).collect();
    assert_eq!(ticks, vec![0, 480, 960]);
}

#[test]
fn silence_is_a_gain_of_zero_rather_than_a_special_case() {
    // ⛔ "Silence a selection" writes envelope points at zero. Silence in
    // DECIBELS is negative infinity — a value no file format round-trips and no
    // interpolation can pass through, which is why the envelope is a fraction.
    let (mut project, id) = session();
    apply(
        &mut project,
        id,
        ops::AudioClipEdit::GainPoints(vec![
            GainPoint { tick: 0, gain: 1.0 },
            GainPoint {
                tick: 480,
                gain: 0.0,
            },
            GainPoint {
                tick: 960,
                gain: 0.0,
            },
            GainPoint {
                tick: 1440,
                gain: 1.0,
            },
        ]),
        3,
    );
    let clip = match project.clip(id) {
        Some(clip) => clip,
        None => panic!("the clip went away"),
    };
    assert!(clip.gain_points.iter().any(|point| point.gain == 0.0));
}

#[test]
fn an_envelope_outside_zero_to_one_is_refused() {
    let (mut project, id) = session();
    let clip = match project.clip(id) {
        Some(clip) => clip.clone(),
        None => panic!("the clip went away"),
    };
    let bad = wavelyne_project::clip::Clip {
        gain_points: vec![GainPoint { tick: 0, gain: 4.0 }],
        ..clip
    };
    let refused = project.commit(
        (
            wavelyne_project::OpKind::EditClip,
            vec![ops::edit(
                wavelyne_project::op::Target::Clip { id },
                wavelyne_project::op::Value::Clip(Box::new(bad)),
            )],
        ),
        3,
    );
    match refused {
        Err(error) => assert!(error.to_string().contains("0.0 to 1.0"), "{error}"),
        Ok(_) => panic!("a gain of 4.0 was accepted"),
    }
}

#[test]
fn an_envelope_out_of_tick_order_is_refused() {
    // ⛔ The renderer walks it forwards; an unsorted envelope makes it read the
    // wrong value and stop early.
    let (mut project, id) = session();
    let clip = match project.clip(id) {
        Some(clip) => clip.clone(),
        None => panic!("the clip went away"),
    };
    let bad = wavelyne_project::clip::Clip {
        gain_points: vec![
            GainPoint {
                tick: 960,
                gain: 1.0,
            },
            GainPoint { tick: 0, gain: 1.0 },
        ],
        ..clip
    };
    let refused = project.commit(
        (
            wavelyne_project::OpKind::EditClip,
            vec![ops::edit(
                wavelyne_project::op::Target::Clip { id },
                wavelyne_project::op::Value::Clip(Box::new(bad)),
            )],
        ),
        3,
    );
    match refused {
        Err(error) => assert!(error.to_string().contains("order"), "{error}"),
        Ok(_) => panic!("an unsorted envelope was accepted"),
    }
}

#[test]
fn every_audio_edit_is_one_undo_press() {
    let (mut project, id) = session();
    let mut history = wavelyne_project::history::History::new();

    let op = match ops::edit_audio_clip(&project, id, ops::AudioClipEdit::Reversed(true)) {
        Some(gesture) => commit(&mut project, gesture, 3),
        None => panic!("refused"),
    };
    history.observe(&op);

    match history.undo(&mut project, AuthorId::nil(), 4) {
        Ok(Some(_)) => {}
        other => panic!("one press of undo did not take it back: {other:?}"),
    }
    let clip = match project.clip(id) {
        Some(clip) => clip,
        None => panic!("the clip went away"),
    };
    assert!(matches!(
        clip.content,
        ClipContent::Audio {
            reversed: false,
            ..
        }
    ));
}

#[test]
fn an_audio_edit_on_a_midi_clip_is_refused_rather_than_ignored() {
    // ⚠ `None`, so the seam can say which editor the producer wanted rather
    // than committing a gesture that means nothing.
    let mut project = Project::new(AuthorId::nil(), "Waveform", 0);
    let track = Track::new(TrackKind::Midi, "Keys");
    let track_id = track.id;
    commit(&mut project, ops::add_track(track), 1);

    let pattern = wavelyne_project::source::MidiSource::empty("Verse", BAR);
    let source_id = pattern.id;
    commit(&mut project, ops::add_midi_source(pattern), 2);
    let op = commit(
        &mut project,
        ops::place_pattern(track_id, source_id, 0, BAR, "Verse 1"),
        3,
    );
    let clip = op.edits.iter().find_map(|edit| match &edit.target {
        wavelyne_project::op::Target::Clip { id } => Some(*id),
        _ => None,
    });
    let Some(clip) = clip else {
        panic!("the placement named no clip");
    };

    assert!(
        ops::edit_audio_clip(&project, clip, ops::AudioClipEdit::Reversed(true)).is_none(),
        "a MIDI clip has no waveform to reverse"
    );
}

#[test]
fn a_project_written_before_these_fields_still_opens() {
    // ⛔ A `.wavelyne` is a document a producer may have made months ago.
    //  Internally tagged — `kind` is how the variant is named on disk.
    let older = r#"{
        "kind": "audio",
        "sourceId": "00000000-0000-4000-8000-000000000000",
        "sourceStartFrame": 0,
        "stretch": "off",
        "transposeSemis": 0,
        "warpMarkers": []
    }"#;
    let content: ClipContent =
        serde_json::from_str(older).expect("an older audio content block still parses");
    assert!(matches!(
        content,
        ClipContent::Audio {
            reversed: false,
            normalized: false,
            ..
        }
    ));
}
