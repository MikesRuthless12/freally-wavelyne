//! ⛔ **The Cut** — TASK-061, FR-020, § F-09.
//!
//! *"A blade stroke across the arrangement splits every clip it crosses at the
//! exact intersection, and the stroke's angle sets the crossfade slope."*
//!
//! ⛔ **The whole stroke is ONE undo step**, however many clips it crossed. That
//! is the claim § F-09 puts first and the one asserted first here.

use wavelyne_project::cut::{
    angle_of, crossfade_ms, crossing_x, supportable, CutAt, MAX_ANGLE, MAX_CROSSFADE_MS,
};
use wavelyne_project::project::Project;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AudioSource, AudioSourceId, AuthorId, ClipId, TrackId};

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

fn source(name: &str) -> AudioSource {
    AudioSource {
        id: AudioSourceId::new(),
        name: name.to_owned(),
        path: Some(format!("/takes/{name}.wav")),
        embedded: false,
        channels: 1,
        sample_rate: 48_000,
        frames: 480_000,
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    }
}

/// A project with `tracks` tracks, each carrying one four-bar clip.
fn session(tracks: usize) -> (Project, Vec<TrackId>, Vec<ClipId>) {
    let mut project = Project::new(AuthorId::nil(), "Blade", 0);
    let mut ids = Vec::new();
    let mut clips = Vec::new();
    for at in 0..tracks {
        let track = Track::new(TrackKind::Audio, format!("Track {at}"));
        let id = track.id;
        commit(&mut project, ops::add_track(track), 1 + at as i64);
        ids.push(id);

        let op = commit(
            &mut project,
            ops::import_audio(source(&format!("s{at}")), id, 0, BAR * 4, "Clip"),
            100 + at as i64,
        );
        let made = op.edits.iter().find_map(|edit| match &edit.target {
            wavelyne_project::op::Target::Clip { id } => Some(*id),
            _ => None,
        });
        match made {
            Some(clip) => clips.push(clip),
            None => panic!("the import named no clip"),
        }
    }
    (project, ids, clips)
}

#[test]
fn a_crossfade_longer_than_any_stroke_could_ask_for_is_clamped() {
    // ⛔ **The page is untrusted, and so is a `.wavelyne`.** The stroke's
    // geometry is worked out on the page — it is the surface that knows where
    // the pointer went — so this side cannot re-derive it. What it can do is
    // refuse a length no stroke could have produced: `crossfade_ms` itself
    // never answers above `MAX_CROSSFADE_MS`. Named by the Phase Gate 5 review.
    let (mut project, tracks, clips) = session(1);
    let clip = clips[0];
    let track = tracks[0];

    let cuts = vec![wavelyne_project::cut::CutAt {
        clip,
        tick: BAR,
        // ⚠ An hour, from a page that has been asked for two seconds at most.
        crossfade_ms: 3_600_000,
    }];
    let gesture = wavelyne_project::ops::cut(&project, &cuts);
    match project.commit(gesture, 9) {
        Ok(Some(_)) => {}
        other => panic!("the cut did not commit: {other:?}"),
    }

    // ⛔ A fade is at most half the clip either side; what must not happen is
    // an hour of it. `supportable` clamps to the room, and the clamp above is
    // what stops the arithmetic that feeds it running away first.
    let fades: Vec<u64> = project
        .clips_between(track, 0, u64::MAX)
        .into_iter()
        .map(|clip| clip.fade_out.length_ticks.max(clip.fade_in.length_ticks))
        .collect();
    assert!(
        fades.iter().all(|length| *length <= BAR),
        "a fade longer than the clip survived: {fades:?}"
    );
}

#[test]
fn a_vertical_stroke_is_a_hard_cut() {
    // ⛔ § F-09's whole feel: *"a steep stroke is a hard cut."*
    assert_eq!(crossfade_ms(0.0), 0.0);
}

#[test]
fn the_angle_curve_is_not_linear() {
    // ⛔ *"The exponent is what makes near-vertical strokes feel like hard cuts —
    // a linear mapping makes every slightly-tilted stroke produce an unwanted
    // 200 ms fade."* At a tenth of the way up, a linear map would give 200 ms.
    let tilted = crossfade_ms(MAX_ANGLE / 10.0);
    assert!(
        tilted < 100.0,
        "a slightly tilted stroke asked for {tilted} ms"
    );
    assert!(tilted > 0.0, "and it is not zero either");
}

#[test]
fn the_angle_curve_is_clamped_at_both_ends() {
    assert_eq!(crossfade_ms(MAX_ANGLE), MAX_CROSSFADE_MS);
    assert_eq!(crossfade_ms(MAX_ANGLE * 4.0), MAX_CROSSFADE_MS);
    assert_eq!(crossfade_ms(-MAX_ANGLE * 4.0), MAX_CROSSFADE_MS);
    assert_eq!(crossfade_ms(f64::NAN), 0.0);
}

#[test]
fn the_angle_is_measured_from_vertical() {
    // ⚠ Vertical is zero and horizontal is ninety. Measuring from horizontal
    // instead would make every hard cut the longest fade there is.
    assert!(angle_of(0.0, 100.0).abs() < 1e-9);
    assert!((angle_of(100.0, 100.0) - 45.0).abs() < 1e-6);
    assert!((angle_of(100.0, 0.0) - 90.0).abs() < 1e-6);
    // ⚠ Upwards is the same angle as downwards: a stroke drawn bottom-to-top is
    // the same stroke.
    assert!((angle_of(100.0, -100.0) - 45.0).abs() < 1e-6);
}

#[test]
fn a_stroke_crosses_a_lane_it_passes_through() {
    // ⚠ Halfway down a stroke from lane 0 to lane 2 is lane 1, and its x is
    // halfway across.
    let at = crossing_x(0.0, 0.0, 100.0, 2.0, 1.0);
    assert!(
        at.map(|x| (x - 50.0).abs() < 1e-9).unwrap_or(false),
        "{at:?}"
    );
}

#[test]
fn a_stroke_that_only_touches_a_lane_does_not_cut_it() {
    // ⛔ § F-09: *"Never cut a clip the line only touched at an endpoint —
    // require a genuine crossing."*
    assert_eq!(crossing_x(0.0, 1.0, 100.0, 2.0, 1.0), None);
    assert_eq!(crossing_x(0.0, 0.0, 100.0, 1.0, 1.0), None);
}

#[test]
fn a_horizontal_stroke_crosses_nothing() {
    // ⚠ It runs ALONG one lane rather than across any. Answering with its start
    // would cut every clip it happened to begin over.
    assert_eq!(crossing_x(0.0, 1.0, 100.0, 1.0, 1.0), None);
}

#[test]
fn a_crossfade_is_clamped_to_the_shorter_half() {
    // ⛔ § F-09: *"Never create a fade longer than either side of the split can
    // support."* Halved, because the fade is centred on the split.
    assert_eq!(supportable(1_000, 100, 5_000), 200);
    assert_eq!(supportable(1_000, 5_000, 100), 200);
    assert_eq!(supportable(50, 5_000, 5_000), 50);
    assert_eq!(supportable(1_000, 0, 5_000), 0);
}

#[test]
fn a_stroke_across_four_tracks_is_one_operation_with_eight_edits() {
    // ⛔ *"cut_geometry.rs — a stroke across N tracks produces exactly N splits
    // at the computed ticks"* and *"cut_single_undo.rs — one operation, N
    // targets"*, together.
    let (mut project, _, clips) = session(4);
    let cuts: Vec<CutAt> = clips
        .iter()
        .map(|clip| CutAt {
            clip: *clip,
            tick: BAR * 2,
            crossfade_ms: 0,
        })
        .collect();

    // ⚠ The gesture is built BEFORE the commit: `cut` reads the project to
    // clamp each fade, and a commit borrows it mutably.
    let stroke = ops::cut(&project, &cuts);
    let op = commit(&mut project, stroke, 200);
    // ⚠ Two edits per clip: the head it becomes and the tail that is new.
    assert_eq!(op.edits.len(), 8, "one operation, eight targets");

    for track in project
        .tracks()
        .iter()
        .map(|track| track.id)
        .collect::<Vec<_>>()
    {
        let on = project.clips_on(track);
        assert_eq!(on.len(), 2, "the stroke did not split every track");
        assert!(on.iter().any(|clip| clip.start_tick == BAR * 2));
    }
}

#[test]
fn one_press_of_undo_puts_the_whole_stroke_back() {
    // ⛔ *"Ctrl+Z puts it all back at once."*
    let (mut project, _, clips) = session(4);
    let mut history = wavelyne_project::history::History::new();
    let cuts: Vec<CutAt> = clips
        .iter()
        .map(|clip| CutAt {
            clip: *clip,
            tick: BAR * 2,
            crossfade_ms: 0,
        })
        .collect();

    // ⚠ The gesture is built BEFORE the commit: `cut` reads the project to
    // clamp each fade, and a commit borrows it mutably.
    let stroke = ops::cut(&project, &cuts);
    let op = commit(&mut project, stroke, 200);
    history.observe(&op);
    match history.undo(&mut project, AuthorId::nil(), 201) {
        Ok(Some(_)) => {}
        other => panic!("one press of undo did not put it back: {other:?}"),
    }
    for track in project
        .tracks()
        .iter()
        .map(|track| track.id)
        .collect::<Vec<_>>()
    {
        assert_eq!(
            project.clips_on(track).len(),
            1,
            "a split survived the undo"
        );
    }
}

#[test]
fn the_two_halves_carry_the_crossfade_between_them() {
    // ⛔ Centred on the split: the head ends with a fade out and the tail begins
    // with a fade in, each of half the length. An equal-power pair is what stops
    // the join dipping.
    let (mut project, tracks, clips) = session(1);
    let stroke = ops::cut(
        &project,
        &[CutAt {
            clip: clips[0],
            tick: BAR * 2,
            crossfade_ms: 500,
        }],
    );
    commit(&mut project, stroke, 200);
    let on = project.clips_on(tracks[0]);
    let head = on.iter().find(|clip| clip.start_tick == 0);
    let tail = on.iter().find(|clip| clip.start_tick == BAR * 2);
    let (Some(head), Some(tail)) = (head, tail) else {
        panic!("the split did not produce two halves");
    };
    assert!(head.fade_out.length_ticks > 0, "the head has no fade out");
    assert_eq!(head.fade_out.length_ticks, tail.fade_in.length_ticks);
    assert_eq!(
        head.fade_out.curve,
        wavelyne_project::clip::FadeCurve::EqualPower
    );
}

#[test]
fn a_cut_on_a_clips_own_edge_does_nothing() {
    // ⚠ A split at a boundary is not a split. Committing two edits that changed
    // nothing would give a producer an undo step for a gesture that did nothing.
    let (project, _, clips) = session(1);
    let (_, edits) = ops::cut(
        &project,
        &[
            CutAt {
                clip: clips[0],
                tick: 0,
                crossfade_ms: 0,
            },
            CutAt {
                clip: clips[0],
                tick: BAR * 4,
                crossfade_ms: 0,
            },
        ],
    );
    assert!(edits.is_empty());
}

#[test]
fn a_muted_clip_is_skipped() {
    // ⛔ § F-09: *"Locked or muted clips are skipped."* A clip a producer has set
    // aside must not be sliced by a stroke passing over it.
    let (mut project, _, clips) = session(1);
    commit(&mut project, ops::set_clip_muted(clips[0], true), 150);
    let (_, edits) = ops::cut(
        &project,
        &[CutAt {
            clip: clips[0],
            tick: BAR * 2,
            crossfade_ms: 0,
        }],
    );
    assert!(edits.is_empty());
}

#[test]
fn a_clip_that_is_not_there_is_skipped_rather_than_panicking() {
    let (project, _, _) = session(1);
    let (_, edits) = ops::cut(
        &project,
        &[CutAt {
            clip: ClipId::new(),
            tick: BAR,
            crossfade_ms: 0,
        }],
    );
    assert!(edits.is_empty());
}

#[test]
fn a_fade_longer_than_the_clip_is_clamped_rather_than_refused() {
    // ⛔ *"A fade longer than the material available is clamped, per clip."*
    let (mut project, tracks, clips) = session(1);
    let stroke = ops::cut(
        &project,
        &[CutAt {
            clip: clips[0],
            // ⚠ A tick from the very start: the head has almost nothing to
            // fade with, so the fade has to shrink to fit it.
            tick: 10,
            crossfade_ms: 2_000,
        }],
    );
    commit(&mut project, stroke, 200);
    let on = project.clips_on(tracks[0]);
    let head = on.iter().find(|clip| clip.start_tick == 0);
    let Some(head) = head else {
        panic!("the split did not produce a head");
    };
    assert!(
        head.fade_out.length_ticks <= head.length_ticks,
        "the fade is longer than the half it sits in"
    );
}
