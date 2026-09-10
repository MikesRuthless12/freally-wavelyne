//! ⛔ **Automation** — TASK-058, FR-021.
//!
//! ⛔ **One answer to "where is the fader at this tick".** Build Philosophy § 5:
//! the drawing and the audio thread must not each work it out. `value_at` is
//! that answer, and every assertion here is about it or about what the model
//! refuses on the way in.

use wavelyne_project::automation::{
    bend, value_at, AutomationLane, AutomationMode, AutomationPoint, AutomationTarget,
    MAX_AUTOMATION_POINTS, MAX_CURVE,
};
use wavelyne_project::op::{Target, Value};
use wavelyne_project::project::Project;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AuthorId, TrackId};

// ⚠ Workspace dependencies this test does not use.
use serde as _;
use serde_json as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

const BEAT: u64 = 960;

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
    let mut project = Project::new(AuthorId::nil(), "Moves", 0);
    let track = Track::new(TrackKind::Audio, "Vocal");
    let id = track.id;
    commit(&mut project, ops::add_track(track), 1);
    (project, id)
}

fn point(tick: u64, value: f32) -> AutomationPoint {
    AutomationPoint {
        tick,
        value,
        curve: 0.0,
    }
}

/// The lanes a track carries.
fn lanes(project: &Project, id: TrackId) -> Vec<AutomationLane> {
    match project.track(id) {
        Some(track) => track.automation.clone(),
        None => panic!("the track went away"),
    }
}

#[test]
fn a_lane_with_no_points_is_not_automated_at_all() {
    // ⛔ Different from being automated to zero — which is silence, and would be
    // a track that stopped working the moment a producer opened its lane.
    assert_eq!(value_at(&[], 0), None);
}

#[test]
fn a_curve_holds_its_first_value_before_it_starts_and_its_last_after_it_ends() {
    // ⚠ A curve does not fade in from zero; it is flat until it has something
    // to say, and flat again once it has said it.
    let points = [point(BEAT, 0.25), point(BEAT * 2, 0.75)];
    assert_eq!(value_at(&points, 0), Some(0.25));
    assert_eq!(value_at(&points, BEAT * 99), Some(0.75));
}

#[test]
fn a_straight_segment_is_exactly_straight() {
    // ⛔ The case that has to stay exact: a producer drawing a ramp must get a
    // ramp, not something a curve function nearly agrees with.
    let points = [point(0, 0.0), point(BEAT, 1.0)];
    assert_eq!(value_at(&points, BEAT / 2), Some(0.5));
    assert_eq!(value_at(&points, BEAT / 4), Some(0.25));
}

#[test]
fn a_curve_handle_bends_the_segment_it_leaves() {
    // ⛔ The handle belongs to the point it leaves FROM. Bending the segment
    // arriving at a point instead would make the last point's handle do
    // nothing, and a control that does nothing is one a producer keeps pulling.
    let late = [
        AutomationPoint {
            tick: 0,
            value: 0.0,
            curve: 2.0,
        },
        point(BEAT, 1.0),
    ];
    let straight = [point(0, 0.0), point(BEAT, 1.0)];
    let bent = value_at(&late, BEAT / 2).unwrap_or(0.0);
    let plain = value_at(&straight, BEAT / 2).unwrap_or(0.0);
    assert!(bent < plain, "a positive curve should hold, then move");

    let early = [
        AutomationPoint {
            tick: 0,
            value: 0.0,
            curve: -2.0,
        },
        point(BEAT, 1.0),
    ];
    assert!(value_at(&early, BEAT / 2).unwrap_or(0.0) > plain);
}

#[test]
fn a_bend_still_reaches_both_ends_exactly() {
    // ⚠ However bent, a segment starts where it starts and ends where it ends —
    // or a curve handle moves the points as well as the shape.
    for curve in [-MAX_CURVE, -1.0, 0.0, 1.0, MAX_CURVE] {
        assert!((bend(0.2, 0.8, 0.0, curve) - 0.2).abs() < 1e-6, "{curve}");
        assert!((bend(0.2, 0.8, 1.0, curve) - 0.8).abs() < 1e-6, "{curve}");
    }
}

#[test]
fn two_points_at_one_tick_are_a_step_and_the_later_one_wins() {
    // ⛔ How a producer writes an instant jump — a mute that snaps rather than
    // fades.
    let points = [
        point(0, 1.0),
        point(BEAT, 1.0),
        point(BEAT, 0.0),
        point(BEAT * 2, 0.0),
    ];
    assert_eq!(value_at(&points, BEAT), Some(0.0));
    assert_eq!(value_at(&points, BEAT - 1), Some(1.0));
}

#[test]
fn a_lane_is_written_whole_and_kept_in_target_order() {
    // ⚠ Two peers drawing two curves in either order must end up with the same
    // file — the rule a controller lane and a drum lane already follow.
    let (mut project, id) = session();
    let lane = ops::set_automation(&project, id, AutomationTarget::Pan, vec![point(0, 0.5)]);
    commit(&mut project, lane, 2);
    let lane = ops::set_automation(&project, id, AutomationTarget::Volume, vec![point(0, 1.0)]);
    commit(&mut project, lane, 3);
    let held = lanes(&project, id);
    assert_eq!(held.len(), 2);
    assert_eq!(held[0].target, AutomationTarget::Volume);
    assert_eq!(held[1].target, AutomationTarget::Pan);
}

#[test]
fn the_points_are_sorted_by_the_builder() {
    // ⚠ A drawing gesture produces them in whatever order the pointer moved,
    // and `check` refuses an unsorted lane because the audio thread searches it.
    let (mut project, id) = session();
    // ⚠ Built before the commit: `set_automation` reads the project to keep
    // the lane's Kata stamps, and a commit borrows it mutably.
    let lane = ops::set_automation(
        &project,
        id,
        AutomationTarget::Volume,
        vec![point(BEAT * 2, 0.2), point(0, 1.0), point(BEAT, 0.5)],
    );
    commit(&mut project, lane, 2);
    let ticks: Vec<u64> = lanes(&project, id)[0]
        .points
        .iter()
        .map(|each| each.tick)
        .collect();
    assert_eq!(ticks, vec![0, BEAT, BEAT * 2]);
}

#[test]
fn writing_the_same_parameter_twice_replaces_rather_than_stacking() {
    let (mut project, id) = session();
    let lane = ops::set_automation(&project, id, AutomationTarget::Volume, vec![point(0, 1.0)]);
    commit(&mut project, lane, 2);
    let lane = ops::set_automation(&project, id, AutomationTarget::Volume, vec![point(0, 0.1)]);
    commit(&mut project, lane, 3);
    let held = lanes(&project, id);
    assert_eq!(held.len(), 1, "one parameter is one lane");
    assert!((held[0].points[0].value - 0.1).abs() < 1e-6);
}

#[test]
fn removing_a_lane_stops_the_parameter_being_automated_and_twice_is_not_an_error() {
    let (mut project, id) = session();
    let lane = ops::set_automation(&project, id, AutomationTarget::Volume, vec![point(0, 0.5)]);
    commit(&mut project, lane, 2);
    commit(
        &mut project,
        ops::remove_automation(id, AutomationTarget::Volume),
        3,
    );
    assert!(lanes(&project, id).is_empty());

    match project.commit(ops::remove_automation(id, AutomationTarget::Volume), 4) {
        Ok(_) => {}
        Err(error) => panic!("clearing the same curve twice should not fail: {error}"),
    }
}

#[test]
fn a_drawn_curve_is_one_operation_and_one_undo_press() {
    // ⛔ FR-021: every item in its list is one undo step. A curve of a hundred
    // points must be ONE, and the count is the assertion.
    let (mut project, id) = session();
    let mut history = wavelyne_project::history::History::new();
    let drawn: Vec<AutomationPoint> = (0..100).map(|at| point(at * 30, 0.5)).collect();

    let lane = ops::set_automation(&project, id, AutomationTarget::Volume, drawn);
    let op = commit(&mut project, lane, 2);
    assert_eq!(op.edits.len(), 1, "one lane, one edit");
    history.observe(&op);

    match history.undo(&mut project, AuthorId::nil(), 3) {
        Ok(Some(_)) => {}
        other => panic!("one press of undo did not take it back: {other:?}"),
    }
    assert!(lanes(&project, id).is_empty());
}

#[test]
fn a_lane_out_of_tick_order_is_refused() {
    // ⛔ `value_at` binary-searches it. An unsorted lane makes the search answer
    // wrongly, on the audio thread, for the rest of the session.
    let (mut project, id) = session();
    let bad = AutomationLane {
        target: AutomationTarget::Volume,
        points: vec![point(BEAT, 0.5), point(0, 0.5)],
        stamps: Vec::new(),
    };
    let refused = project.commit(
        (
            wavelyne_project::OpKind::EditTrack,
            vec![ops::edit(
                Target::Automation {
                    track: id,
                    target: AutomationTarget::Volume,
                },
                Value::Automation(Box::new(bad)),
            )],
        ),
        2,
    );
    match refused {
        Err(error) => assert!(error.to_string().contains("order"), "{error}"),
        Ok(_) => panic!("an unsorted lane was accepted"),
    }
}

#[test]
fn a_value_outside_zero_to_one_is_refused() {
    let (mut project, id) = session();
    for value in [-0.1_f32, 1.1, f32::NAN, f32::INFINITY] {
        let bad = AutomationLane {
            target: AutomationTarget::Volume,
            points: vec![point(0, value)],
            stamps: Vec::new(),
        };
        let refused = project.commit(
            (
                wavelyne_project::OpKind::EditTrack,
                vec![ops::edit(
                    Target::Automation {
                        track: id,
                        target: AutomationTarget::Volume,
                    },
                    Value::Automation(Box::new(bad)),
                )],
            ),
            2,
        );
        assert!(refused.is_err(), "{value} was accepted");
    }
}

#[test]
fn a_curve_handle_past_the_bound_is_refused() {
    // ⛔ It is an exponent. An unbounded one is a `NaN` on the audio thread.
    let (mut project, id) = session();
    let bad = AutomationLane {
        target: AutomationTarget::Volume,
        points: vec![AutomationPoint {
            tick: 0,
            value: 0.5,
            curve: MAX_CURVE + 1.0,
        }],
        stamps: Vec::new(),
    };
    let refused = project.commit(
        (
            wavelyne_project::OpKind::EditTrack,
            vec![ops::edit(
                Target::Automation {
                    track: id,
                    target: AutomationTarget::Volume,
                },
                Value::Automation(Box::new(bad)),
            )],
        ),
        2,
    );
    assert!(refused.is_err());
}

#[test]
fn a_lane_with_more_points_than_the_bound_is_refused() {
    let (mut project, id) = session();
    let huge = AutomationLane {
        target: AutomationTarget::Volume,
        points: (0..=u64::try_from(MAX_AUTOMATION_POINTS).unwrap_or(u64::MAX))
            .map(|tick| point(tick, 0.5))
            .collect(),
        stamps: Vec::new(),
    };
    let refused = project.commit(
        (
            wavelyne_project::OpKind::EditTrack,
            vec![ops::edit(
                Target::Automation {
                    track: id,
                    target: AutomationTarget::Volume,
                },
                Value::Automation(Box::new(huge)),
            )],
        ),
        2,
    );
    assert!(refused.is_err());
}

#[test]
fn a_lane_whose_target_disagrees_with_where_it_lands_is_refused() {
    // ⛔ Otherwise a hostile file leaves a curve nothing can address, moving a
    // fader no control can take back.
    let (mut project, id) = session();
    let bad = AutomationLane {
        target: AutomationTarget::Pan,
        points: vec![point(0, 0.5)],
        stamps: Vec::new(),
    };
    let refused = project.commit(
        (
            wavelyne_project::OpKind::EditTrack,
            vec![ops::edit(
                Target::Automation {
                    track: id,
                    target: AutomationTarget::Volume,
                },
                Value::Automation(Box::new(bad)),
            )],
        ),
        2,
    );
    assert!(refused.is_err());
}

#[test]
fn a_track_reads_its_automation_until_it_is_told_otherwise() {
    let (mut project, id) = session();
    assert_eq!(
        project.track(id).map(|track| track.automation_mode),
        Some(AutomationMode::Read)
    );
    for mode in [
        AutomationMode::Write,
        AutomationMode::Latch,
        AutomationMode::Touch,
        AutomationMode::Off,
        AutomationMode::Read,
    ] {
        commit(&mut project, ops::set_automation_mode(id, mode), 2);
        assert_eq!(
            project.track(id).map(|track| track.automation_mode),
            Some(mode),
            "{mode:?} did not stick"
        );
    }
}

#[test]
fn a_project_written_before_automation_still_opens() {
    // ⛔ A `.wavelyne` is a document a producer may have made months ago.
    //  Built by taking the fields OFF a real track, so it cannot drift.
    let track = Track::new(TrackKind::Audio, "Vocal");
    let mut written = match serde_json::to_value(&track) {
        Ok(serde_json::Value::Object(map)) => map,
        other => panic!("a track should serialise to an object: {other:?}"),
    };
    assert!(
        written.remove("automation").is_some() && written.remove("automationMode").is_some(),
        "the fields this test is about should have been there to remove"
    );
    let older: Track = match serde_json::from_value(serde_json::Value::Object(written)) {
        Ok(track) => track,
        Err(error) => panic!("an older track should still parse: {error}"),
    };
    assert!(older.automation.is_empty());
    assert_eq!(older.automation_mode, AutomationMode::Read);
}
