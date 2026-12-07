//! ⛔⛔ **A CLIP'S GAIN ENVELOPE STAYS ON ITS MATERIAL WHEN ITS START MOVES** —
//! CRPA13, RC review of 2026-09-24.
//!
//! ▶ `Clip::gain_points` are ticks **from the start of the clip**. ⚠ Every edit
//! that moves the clip's start against its material — the right half of a split,
//! a blade stroke, the tail `clear_span` keeps, a trim from the left — advanced
//! `content_offset_ticks` and left the envelope's ticks alone. So the duck a
//! producer drew under one word slid along with the new edge and landed on a
//! different word, and the doc on the field claimed the opposite: *"so it moves
//! with the clip and survives a trim from the left"*.
//!
//! ⛔ **The rule:** when the start moves by `moved` against the material, every
//! point moves by `-moved`; points that fall before the new start are dropped,
//! and a point is interpolated AT the new start so the level there is exactly
//! what it was.

use wavelyne_project::clip::{ClipContent, GainPoint};
use wavelyne_project::id::{AudioSourceId, ClipId};
use wavelyne_project::op::{Edit, OpKind, Operation};
use wavelyne_project::ops::{self, AudioClipEdit};
use wavelyne_project::project::Project;
use wavelyne_project::source::AudioSource;
use wavelyne_project::track::Track;
use wavelyne_project::{AuthorId, TrackId, TrackKind, Value};

// ⚠ Workspace dependencies this test does not use directly.
use serde as _;
use serde_json as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

fn commit(project: &mut Project, gesture: (OpKind, Vec<Edit>), at: i64) -> Operation {
    match project.commit(gesture, at) {
        Ok(Some(operation)) => operation,
        other => panic!("the gesture did not land: {other:?}"),
    }
}

/// A two-bar audio clip with a duck drawn from tick 1000 to tick 3000.
fn a_ducked_clip() -> (Project, TrackId, ClipId) {
    let mut project = Project::new(AuthorId::new(), "Envelope", 0);
    let track = Track::new(TrackKind::Audio, "Vocal");
    let track_id = track.id;
    let _ = commit(&mut project, ops::add_track(track), 1);

    let source = AudioSource {
        id: AudioSourceId::new(),
        name: "Vocal".to_owned(),
        path: Some("vocal.wav".to_owned()),
        embedded: false,
        channels: 1,
        sample_rate: 48_000,
        frames: 480_000,
        peaks_chunk: None,
        sha256: [2; 32],
        need: None,
        recorded: false,
    };
    let dropped = commit(
        &mut project,
        ops::import_audio(source, track_id, 0, 7680, "Vocal"),
        2,
    );
    let Some(id) = dropped.edits.iter().find_map(|edit| match &edit.after {
        Value::Clip(clip) => Some(clip.id),
        _ => None,
    }) else {
        panic!("the drop placed a clip");
    };
    let duck = vec![
        GainPoint {
            tick: 1000,
            gain: 1.0,
        },
        GainPoint {
            tick: 3000,
            gain: 0.0,
        },
        GainPoint {
            tick: 5000,
            gain: 1.0,
        },
    ];
    let Some(gesture) = ops::edit_audio_clip(&project, id, AudioClipEdit::GainPoints(duck)) else {
        panic!("the clip is audio");
    };
    let _ = commit(&mut project, gesture, 3);
    (project, track_id, id)
}

fn points(project: &Project, id: ClipId) -> Vec<(u64, f32)> {
    project
        .clip(id)
        .map(|clip| {
            clip.gain_points
                .iter()
                .map(|point| (point.tick, point.gain))
                .collect()
        })
        .unwrap_or_default()
}

/// ⛔⛔ **THE RIGHT HALF OF A SPLIT KEEPS THE DUCK ON THE SAME WORD.**
#[test]
fn the_right_half_of_a_split_keeps_its_envelope_on_its_material() {
    let (mut project, _, id) = a_ducked_clip();
    let Some(gesture) = ops::split_clip(&project, id, 2000) else {
        panic!("2000 is inside the clip");
    };
    let split = commit(&mut project, gesture, 4);
    let Some(right) = split.edits.iter().find_map(|edit| match &edit.after {
        Value::Clip(clip) if clip.id != id => Some(clip.id),
        _ => None,
    }) else {
        panic!("the split made a right half");
    };

    // ⚠ The material at clip tick 2000 was half way down the duck (0.5); the
    // right half starts there, so its tick 0 is 0.5 and the bottom of the duck
    // — clip tick 3000 — is now its tick 1000.
    assert_eq!(
        points(&project, right),
        vec![(0, 0.5), (1000, 0.0), (3000, 1.0)],
        "⛔⛔ the right half's envelope slid with the new edge instead of \
         staying on the material it was drawn on"
    );
}

/// ⛔ **A TRIM FROM THE LEFT KEEPS THE DUCK ON THE SAME WORD.**
#[test]
fn a_trim_from_the_left_keeps_the_envelope_on_its_material() {
    let (mut project, _, id) = a_ducked_clip();
    // ⚠ Start 1500 ticks later, 1500 ticks shorter, 1500 ticks into the source.
    let trim = ops::trim_clip(&project, id, 1500, 6180, 1500);
    let _ = commit(&mut project, trim, 4);
    let Some(clip) = project.clip(id) else {
        panic!("the clip is there");
    };
    assert_eq!(clip.content_offset_ticks, 1500);
    assert!(matches!(clip.content, ClipContent::Audio { .. }));
    assert_eq!(
        points(&project, id),
        vec![(0, 0.75), (1500, 0.0), (3500, 1.0)],
        "⛔⛔ a left trim left the envelope where it was, so the duck moved onto \
         a different word"
    );
}

/// ⚠ **THE NEGATIVE CONTROL.** A MOVE is not a trim: the whole clip travels
/// with its material, so the envelope must not shift at all.
#[test]
fn moving_a_clip_does_not_move_its_envelope_against_it() {
    let (mut project, _, id) = a_ducked_clip();
    let before = points(&project, id);
    let _ = commit(&mut project, ops::move_clips(&[(id, 9600)]), 4);
    assert_eq!(points(&project, id), before);
}
