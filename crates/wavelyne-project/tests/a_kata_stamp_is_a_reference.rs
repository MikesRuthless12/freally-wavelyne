//! ⛔ **Kata** — TASK-062, FR-023, § F-12.
//!
//! ⛔ **A STAMP IS A REFERENCE, NOT A COPY.** § F-12: *"A copy-on-stamp
//! implementation looks identical until the first edit to the Kata, and then
//! quietly does nothing — which is the exact bug the test below exists to
//! catch."* That test is the first one here.
//!
//! The other three § F-12 names are here too: determinism, detach, and the
//! delete guard.

use wavelyne_project::automation::{
    value_at_with, AutomationLane, AutomationPoint, AutomationTarget,
};
use wavelyne_project::kata::{
    detach, is_valid, noise, shape_at, Kata, KataPoint, KataSync, Stamp,
};
use wavelyne_project::project::Project;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AuthorId, KataId, TrackId};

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

fn session() -> (Project, TrackId) {
    let mut project = Project::new(AuthorId::nil(), "Kata", 0);
    let track = Track::new(TrackKind::Audio, "Vocal");
    let id = track.id;
    commit(&mut project, ops::add_track(track), 1);
    (project, id)
}

/// A ramp from bottom to top.
fn ramp(id: KataId, name: &str) -> Kata {
    Kata {
        id,
        name: name.to_owned(),
        points: vec![
            KataPoint {
                t: 0.0,
                v: 0.0,
                curve: 0.0,
            },
            KataPoint {
                t: 1.0,
                v: 1.0,
                curve: 0.0,
            },
        ],
        length_beats: 4.0,
        sync: KataSync::Beats,
    }
}

fn stamp(kata: KataId) -> Stamp {
    Stamp {
        kata,
        start_tick: 0,
        length_ticks: BAR,
        amount: 1.0,
        offset: 0.0,
        variance: 0.0,
        seed: 7,
        reach: None,
    }
}

/// The lane on a track.
fn lane_of(project: &Project, id: TrackId) -> AutomationLane {
    match project
        .track(id)
        .and_then(|track| track.automation.first().cloned())
    {
        Some(lane) => lane,
        None => panic!("the track has no automation lane"),
    }
}

#[test]
fn editing_a_kata_changes_every_stamp() {
    // ⛔ *"kata_reference.rs — editing a Kata changes every stamp's rendered
    // output."* THE test § F-12 exists for: a copy-on-stamp implementation
    // passes every other test in this file and fails this one.
    let (mut project, track) = session();
    let id = KataId::new();
    commit(&mut project, ops::set_kata(ramp(id, "Rise")), 2);

    let placed = ops::stamp_kata(&project, track, AutomationTarget::Volume, stamp(id));
    commit(&mut project, placed, 3);

    let before = value_at_with(&lane_of(&project, track), project.katas(), BAR / 2);
    assert_eq!(before, Some(0.5), "a ramp is halfway up at halfway through");

    // ⚠ The shape is edited; NOTHING touches the stamp.
    let mut flipped = ramp(id, "Rise");
    flipped.points[0].v = 1.0;
    flipped.points[1].v = 0.0;
    commit(&mut project, ops::set_kata(flipped), 4);

    let after = value_at_with(&lane_of(&project, track), project.katas(), BAR / 2);
    assert_eq!(after, Some(0.5), "halfway is halfway either way");
    let quarter = value_at_with(&lane_of(&project, track), project.katas(), BAR / 4);
    assert_eq!(
        quarter,
        Some(0.75),
        "the stamp did not follow the edit — it is a COPY"
    );
}

#[test]
fn a_stamp_renders_nothing_outside_its_own_span() {
    // ⚠ A stamp is not a curve over the whole timeline; pretending otherwise
    // would make one stamp silence the rest of the lane.
    let kata = ramp(KataId::new(), "Rise");
    let placed = stamp(kata.id);
    assert!(wavelyne_project::kata::stamp_at(&kata, &placed, BAR).is_none());
    assert!(wavelyne_project::kata::stamp_at(&kata, &placed, BAR * 2).is_none());
    assert!(wavelyne_project::kata::stamp_at(&kata, &placed, 0).is_some());
}

#[test]
fn the_same_project_renders_identical_automation_twice() {
    // ⛔ *"kata_determinism.rs — the same project renders identical automation
    // twice."* Variance is seeded per stamp: a global generator would give a
    // mix that changed each time it was opened.
    let kata = ramp(KataId::new(), "Rise");
    let wandering = Stamp {
        variance: 0.5,
        ..stamp(kata.id)
    };
    let once: Vec<Option<f32>> = (0..BAR)
        .step_by(97)
        .map(|tick| wavelyne_project::kata::stamp_at(&kata, &wandering, tick))
        .collect();
    let twice: Vec<Option<f32>> = (0..BAR)
        .step_by(97)
        .map(|tick| wavelyne_project::kata::stamp_at(&kata, &wandering, tick))
        .collect();
    assert_eq!(once, twice);
}

#[test]
fn two_stamps_with_different_seeds_wander_differently() {
    // ⚠ The control. Without it, a variance that did nothing at all would pass
    // the determinism test above.
    let kata = ramp(KataId::new(), "Rise");
    let one = Stamp {
        variance: 0.5,
        seed: 1,
        ..stamp(kata.id)
    };
    let two = Stamp { seed: 2, ..one };
    let a: Vec<Option<f32>> = (0..BAR)
        .step_by(97)
        .map(|tick| wavelyne_project::kata::stamp_at(&kata, &one, tick))
        .collect();
    let b: Vec<Option<f32>> = (0..BAR)
        .step_by(97)
        .map(|tick| wavelyne_project::kata::stamp_at(&kata, &two, tick))
        .collect();
    assert_ne!(a, b);
}

#[test]
fn the_noise_is_the_same_on_every_call() {
    assert_eq!(noise(7, 100), noise(7, 100));
    assert_ne!(noise(7, 100), noise(8, 100));
    assert_ne!(noise(7, 100), noise(7, 101));
    // ⚠ And it stays inside its own range, or a variance of 1.0 would push a
    // parameter further than the whole shape does.
    for at in 0..2_000 {
        let value = noise(3, at);
        assert!((-0.5..=0.5).contains(&value), "{value} at {at}");
    }
}

#[test]
fn a_value_can_never_leave_zero_to_one() {
    // ⛔ § F-12: *"Never let a Kata's value escape the parameter's range after
    // amount and variance are applied."* A fader driven past its own range is
    // one that pins — or a `NaN` on the audio thread.
    let kata = ramp(KataId::new(), "Rise");
    let extreme = Stamp {
        amount: 1.0,
        offset: 1.0,
        variance: 1.0,
        ..stamp(kata.id)
    };
    for tick in (0..BAR).step_by(31) {
        let Some(value) = wavelyne_project::kata::stamp_at(&kata, &extreme, tick) else {
            continue;
        };
        assert!((0.0..=1.0).contains(&value), "{value} at {tick}");
    }
}

#[test]
fn a_stamp_s_reach_holds_it_where_it_always_held() {
    // ⛔ The lane migration of 2026-11-14 narrows a stamp on a widened control to the old
    // range's place in the new travel: a ramp offset past the top holds at that ceiling.
    let kata = ramp(KataId::new(), "Rise");
    let held = Stamp {
        offset: 0.5,
        reach: Some((0.1, 0.6)),
        ..stamp(kata.id)
    };
    let values: Vec<f32> = (0..BAR)
        .step_by(31)
        .filter_map(|tick| wavelyne_project::kata::stamp_at(&kata, &held, tick))
        .collect();
    assert!(values.iter().all(|value| (0.1..=0.6).contains(value)));
    assert!(values
        .iter()
        .any(|value| (*value - 0.6).abs() < f32::EPSILON));
    // ⚠ A reach that is no range inside the travel is the whole of it, never a panic.
    let wild = Stamp {
        reach: Some((0.9, 0.2)),
        ..held
    };
    assert_eq!(wild.reach(), (0.0, 1.0));
    assert!(wavelyne_project::kata::stamp_at(&kata, &wild, BAR / 2).is_some());
}

#[test]
fn a_stamp_whose_reach_is_no_range_is_refused() {
    let (mut project, track) = session();
    let id = KataId::new();
    commit(&mut project, ops::set_kata(ramp(id, "Rise")), 2);
    let wild = Stamp {
        reach: Some((0.7, 0.2)),
        ..stamp(id)
    };
    let gesture = ops::stamp_kata(&project, track, AutomationTarget::Volume, wild);
    assert!(
        project.commit(gesture, 3).is_err(),
        "a reach high before low was taken"
    );
    let fine = Stamp {
        reach: Some((0.2, 0.7)),
        ..stamp(id)
    };
    let gesture = ops::stamp_kata(&project, track, AutomationTarget::Volume, fine);
    commit(&mut project, gesture, 4);
    assert_eq!(lane_of(&project, track).stamps[0].reach, Some((0.2, 0.7)));
}

#[test]
fn detaching_produces_points_that_render_the_same() {
    // ⛔ *"kata_detach.rs — detaching produces points that render identically."*
    // A producer who wants the shape without the link keeps the sound.
    let kata = ramp(KataId::new(), "Rise");
    let placed = stamp(kata.id);
    let points = detach(&kata, &placed, 128);
    assert!(points.len() > 1);

    let plain = AutomationLane {
        target: AutomationTarget::Volume,
        points,
        stamps: Vec::new(),
    };
    let stamped = AutomationLane {
        target: AutomationTarget::Volume,
        points: Vec::new(),
        stamps: vec![placed],
    };
    let katas = [kata];
    for tick in (0..BAR).step_by(53) {
        let a = value_at_with(&plain, &katas, tick).unwrap_or(0.0);
        let b = value_at_with(&stamped, &katas, tick).unwrap_or(0.0);
        assert!((a - b).abs() < 0.02, "{a} vs {b} at {tick}");
    }
}

#[test]
fn detaching_a_lane_leaves_no_stamps_behind() {
    let (mut project, track) = session();
    let id = KataId::new();
    commit(&mut project, ops::set_kata(ramp(id, "Rise")), 2);
    let placed = ops::stamp_kata(&project, track, AutomationTarget::Volume, stamp(id));
    commit(&mut project, placed, 3);

    let Some(gesture) = ops::detach_stamps(&project, track, AutomationTarget::Volume, 64) else {
        panic!("the detach was refused");
    };
    commit(&mut project, gesture, 4);

    let lane = lane_of(&project, track);
    assert!(lane.stamps.is_empty(), "a stamp survived the detach");
    assert!(!lane.points.is_empty(), "the detach left no points");
}

#[test]
fn deleting_a_kata_with_live_stamps_is_something_the_project_can_report() {
    // ⛔ *"kata_delete_guard.rs — deleting with live stamps requires a choice."*
    // The model's part is telling the surface how many there are; the choice is
    // the surface's, and it cannot offer one it does not know about.
    let (mut project, track) = session();
    let id = KataId::new();
    commit(&mut project, ops::set_kata(ramp(id, "Rise")), 2);
    assert_eq!(project.stamps_of(id), 0);

    let placed = ops::stamp_kata(&project, track, AutomationTarget::Volume, stamp(id));
    commit(&mut project, placed, 3);
    assert_eq!(project.stamps_of(id), 1);
}

#[test]
fn a_stamp_whose_kata_is_gone_renders_nothing_rather_than_silence() {
    // ⛔ A missing shape must not silence a fader. Rendering zero would make a
    // deleted Kata sound like a mute a producer cannot find.
    let (mut project, track) = session();
    let id = KataId::new();
    commit(&mut project, ops::set_kata(ramp(id, "Rise")), 2);
    let placed = ops::stamp_kata(&project, track, AutomationTarget::Volume, stamp(id));
    commit(&mut project, placed, 3);
    commit(&mut project, ops::remove_kata(id), 4);

    assert_eq!(
        value_at_with(&lane_of(&project, track), project.katas(), BAR / 2),
        None
    );
}

#[test]
fn a_stamp_wins_over_the_lanes_own_points_where_it_covers_them() {
    // ⚠ A producer who dropped a shape onto a span meant that span to be the
    // shape. Falling back underneath would make a stamp a suggestion.
    let kata = ramp(KataId::new(), "Rise");
    let lane = AutomationLane {
        target: AutomationTarget::Volume,
        points: vec![AutomationPoint {
            tick: 0,
            value: 0.25,
            curve: 0.0,
        }],
        stamps: vec![stamp(kata.id)],
    };
    let katas = [kata];
    assert_eq!(value_at_with(&lane, &katas, BAR / 2), Some(0.5));
    // ⚠ And OUTSIDE the stamp, the lane's own points are what is heard.
    assert_eq!(value_at_with(&lane, &katas, BAR * 2), Some(0.25));
}

#[test]
fn a_shape_holds_its_ends_and_bends_between_them() {
    let points = [
        KataPoint {
            t: 0.0,
            v: 0.2,
            curve: 0.0,
        },
        KataPoint {
            t: 1.0,
            v: 0.8,
            curve: 0.0,
        },
    ];
    assert_eq!(shape_at(&points, -1.0), Some(0.2));
    assert_eq!(shape_at(&points, 2.0), Some(0.8));
    assert_eq!(shape_at(&points, 0.5), Some(0.5));
    assert_eq!(shape_at(&[], 0.5), None);
}

#[test]
fn a_shape_out_of_order_or_out_of_range_is_refused() {
    let id = KataId::new();
    let mut backwards = ramp(id, "Rise");
    backwards.points.reverse();
    assert!(!is_valid(&backwards));

    let mut past_the_top = ramp(id, "Rise");
    past_the_top.points[1].v = 1.5;
    assert!(!is_valid(&past_the_top));

    let mut empty = ramp(id, "Rise");
    empty.points.clear();
    assert!(!is_valid(&empty));

    let mut no_length = ramp(id, "Rise");
    no_length.length_beats = 0.0;
    assert!(!is_valid(&no_length));

    assert!(is_valid(&ramp(id, "Rise")));
}

#[test]
fn the_model_refuses_a_shape_the_validator_refuses() {
    let (mut project, _) = session();
    let id = KataId::new();
    let mut bad = ramp(id, "Rise");
    bad.points[1].v = 9.0;
    assert!(project.commit(ops::set_kata(bad), 2).is_err());
}

#[test]
fn a_shape_whose_id_disagrees_with_where_it_lands_is_refused() {
    let (mut project, _) = session();
    let refused = project.commit(
        (
            wavelyne_project::OpKind::EditTrack,
            vec![ops::edit(
                wavelyne_project::op::Target::Kata { id: KataId::new() },
                wavelyne_project::op::Value::Kata(Box::new(ramp(KataId::new(), "Rise"))),
            )],
        ),
        2,
    );
    assert!(refused.is_err());
}

#[test]
fn saving_a_span_of_a_lane_normalises_it_onto_both_axes() {
    // ⚠ A shape is a PROPORTION, which is what lets one Kata stamp onto a
    // fader, a filter and a send without meaning three different things.
    let points = vec![
        AutomationPoint {
            tick: BAR,
            value: 0.25,
            curve: 0.0,
        },
        AutomationPoint {
            tick: BAR * 2,
            value: 0.75,
            curve: 0.0,
        },
    ];
    let Some(made) = ops::kata_from(&points, BAR, BAR * 2, "Swell", 4.0) else {
        panic!("the span held no points");
    };
    assert_eq!(made.points.len(), 2);
    assert!((made.points[0].t - 0.0).abs() < 1e-6);
    assert!((made.points[1].t - 1.0).abs() < 1e-6);
    assert!((made.points[0].v - 0.25).abs() < 1e-6);
}

#[test]
fn saving_an_empty_span_is_refused() {
    assert!(ops::kata_from(&[], 0, BAR, "Empty", 4.0).is_none());
    let points = vec![AutomationPoint {
        tick: BAR * 9,
        value: 0.5,
        curve: 0.0,
    }];
    assert!(ops::kata_from(&points, 0, BAR, "Nothing here", 4.0).is_none());
    assert!(ops::kata_from(&points, BAR, BAR, "No span", 4.0).is_none());
}

#[test]
fn a_lane_redrawn_keeps_its_stamps() {
    // ⛔ Drawing over a lane must not silently unstamp the shapes on it — that
    // is the copy-versus-reference bug wearing a different hat.
    let (mut project, track) = session();
    let id = KataId::new();
    commit(&mut project, ops::set_kata(ramp(id, "Rise")), 2);
    let placed = ops::stamp_kata(&project, track, AutomationTarget::Volume, stamp(id));
    commit(&mut project, placed, 3);

    let redrawn = ops::set_automation(
        &project,
        track,
        AutomationTarget::Volume,
        vec![AutomationPoint {
            tick: 0,
            value: 0.5,
            curve: 0.0,
        }],
    );
    commit(&mut project, redrawn, 4);
    assert_eq!(lane_of(&project, track).stamps.len(), 1);
}

#[test]
fn a_project_written_before_katas_still_opens() {
    // ⛔ A `.wavelyne` is a document a producer may have made months ago.
    let project = Project::new(AuthorId::nil(), "Older", 0);
    let mut written = match serde_json::to_value(&project) {
        Ok(serde_json::Value::Object(map)) => map,
        other => panic!("a project should serialise to an object: {other:?}"),
    };
    assert!(
        written.remove("katas").is_some(),
        "the field this test is about should have been there to remove"
    );
    let older: Project = match serde_json::from_value(serde_json::Value::Object(written)) {
        Ok(project) => project,
        Err(error) => panic!("an older project should still parse: {error}"),
    };
    assert!(older.katas().is_empty());
}
