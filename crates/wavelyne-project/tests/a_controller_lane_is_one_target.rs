//! ⛔ **Controller lanes** — TASK-055, FR-021.
//!
//! ⛔ **The conflict grain is the CONTROLLER.** Two producers shaping the
//! modwheel and the expression of the same phrase must not contend, and a target
//! per point would make a swept curve hundreds of targets — one of which a peer
//! could win in the middle of somebody else's line.

use wavelyne_project::op::{Target, Value};
use wavelyne_project::project::Project;
use wavelyne_project::source::{CcLane, CcPoint, MidiSource};
use wavelyne_project::{ops, AuthorId, MidiSourceId};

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

/// A project with one empty pattern.
fn session() -> (Project, MidiSourceId) {
    let mut project = Project::new(AuthorId::nil(), "Curves", 0);
    let pattern = MidiSource::empty("Verse", BAR);
    let id = pattern.id;
    commit(&mut project, ops::add_midi_source(pattern), 1);
    (project, id)
}

/// The lanes on a pattern.
fn lanes(project: &Project, source: MidiSourceId) -> Vec<CcLane> {
    match project.midi_source(source) {
        Some(pattern) => pattern.cc_lanes.clone(),
        None => panic!("the pattern went away"),
    }
}

fn points(values: &[(u64, u8)]) -> Vec<CcPoint> {
    values
        .iter()
        .map(|(tick, value)| CcPoint {
            tick: *tick,
            value: *value,
        })
        .collect()
}

#[test]
fn a_lane_is_written_whole_and_kept_in_controller_order() {
    let (mut project, source) = session();
    // ⚠ Added out of order on purpose: two peers who add two lanes in either
    // order must end up with the same file.
    commit(
        &mut project,
        ops::set_cc_lane(source, 11, points(&[(0, 64)])),
        2,
    );
    commit(
        &mut project,
        ops::set_cc_lane(source, 1, points(&[(0, 0)])),
        3,
    );

    let held = lanes(&project, source);
    assert_eq!(held.len(), 2);
    assert_eq!(held[0].controller, 1);
    assert_eq!(held[1].controller, 11);
}

#[test]
fn the_points_are_sorted_by_the_builder() {
    // ⚠ A drawing gesture produces them in whatever order the pointer moved, and
    // the model refuses an unsorted lane — so the builder sorts rather than
    // every caller remembering to.
    let (mut project, source) = session();
    commit(
        &mut project,
        ops::set_cc_lane(source, 1, points(&[(960, 100), (0, 20), (480, 60)])),
        2,
    );
    let held = lanes(&project, source);
    let ticks: Vec<u64> = held[0].points.iter().map(|point| point.tick).collect();
    assert_eq!(ticks, vec![0, 480, 960]);
}

#[test]
fn writing_the_same_controller_twice_replaces_rather_than_stacking() {
    let (mut project, source) = session();
    commit(
        &mut project,
        ops::set_cc_lane(source, 1, points(&[(0, 10)])),
        2,
    );
    commit(
        &mut project,
        ops::set_cc_lane(source, 1, points(&[(0, 99)])),
        3,
    );

    let held = lanes(&project, source);
    assert_eq!(held.len(), 1, "one controller is one lane");
    assert_eq!(held[0].points[0].value, 99);
}

#[test]
fn removing_a_lane_takes_it_out_and_removing_a_missing_one_is_not_an_error() {
    // ⚠ Two peers deleting the same curve must not make one of them fail.
    let (mut project, source) = session();
    commit(
        &mut project,
        ops::set_cc_lane(source, 1, points(&[(0, 10)])),
        2,
    );
    commit(&mut project, ops::remove_cc_lane(source, 1), 3);
    assert!(lanes(&project, source).is_empty());

    match project.commit(ops::remove_cc_lane(source, 1), 4) {
        Ok(_) => {}
        Err(error) => panic!("removing a lane that is gone should not fail: {error}"),
    }
}

#[test]
fn undo_puts_back_the_lane_that_was_there_and_removes_a_first_one() {
    let (mut project, source) = session();
    let mut history = wavelyne_project::history::History::new();

    let first = commit(
        &mut project,
        ops::set_cc_lane(source, 1, points(&[(0, 10)])),
        2,
    );
    history.observe(&first);
    let second = commit(
        &mut project,
        ops::set_cc_lane(source, 1, points(&[(0, 90)])),
        3,
    );
    history.observe(&second);

    match history.undo(&mut project, AuthorId::nil(), 4) {
        Ok(Some(_)) => {}
        other => panic!("undo did not run: {other:?}"),
    }
    assert_eq!(lanes(&project, source)[0].points[0].value, 10);

    // ⛔ And undoing the FIRST write takes the lane away again, rather than
    // leaving an empty one behind.
    match history.undo(&mut project, AuthorId::nil(), 5) {
        Ok(Some(_)) => {}
        other => panic!("undo did not run: {other:?}"),
    }
    assert!(
        lanes(&project, source).is_empty(),
        "undoing the first curve should leave no lane at all"
    );
}

#[test]
fn a_lane_out_of_tick_order_is_refused() {
    // ⛔ The scheduler walks a lane forwards and stops at the first point past
    // the playhead. An unsorted lane makes it emit the wrong value and then stop
    // early — so the model refuses one rather than playing it wrongly.
    let (mut project, source) = session();
    let bad = CcLane {
        controller: 1,
        points: points(&[(960, 10), (0, 20)]),
    };
    let refused = project.commit(
        (
            wavelyne_project::OpKind::EditNotes,
            vec![ops::edit(
                Target::CcLane {
                    source,
                    controller: 1,
                },
                Value::CcLane(Box::new(bad)),
            )],
        ),
        2,
    );
    match refused {
        Err(error) => assert!(
            error.to_string().contains("order"),
            "the sentence says what is wrong: {error}"
        ),
        Ok(_) => panic!("an unsorted lane was accepted"),
    }
}

#[test]
fn a_controller_value_past_127_is_refused() {
    let (mut project, source) = session();
    let bad = CcLane {
        controller: 1,
        points: points(&[(0, 200)]),
    };
    let refused = project.commit(
        (
            wavelyne_project::OpKind::EditNotes,
            vec![ops::edit(
                Target::CcLane {
                    source,
                    controller: 1,
                },
                Value::CcLane(Box::new(bad)),
            )],
        ),
        2,
    );
    assert!(
        refused.is_err(),
        "a value past 127 is not a controller value"
    );
}

#[test]
fn a_lane_with_more_points_than_the_bound_is_refused() {
    // ⛔ A `.wavelyne` is untrusted input. A lane of ten million points is a file
    // that makes the editor unusable, and the bound has to be a number rather
    // than a hope.
    let (mut project, source) = session();
    let huge = CcLane {
        controller: 1,
        points: (0..=u64::try_from(wavelyne_project::project::MAX_CC_POINTS).unwrap_or(u64::MAX))
            .map(|tick| CcPoint { tick, value: 1 })
            .collect(),
    };
    let refused = project.commit(
        (
            wavelyne_project::OpKind::EditNotes,
            vec![ops::edit(
                Target::CcLane {
                    source,
                    controller: 1,
                },
                Value::CcLane(Box::new(huge)),
            )],
        ),
        2,
    );
    match refused {
        Err(error) => assert!(error.to_string().contains("point"), "{error}"),
        Ok(_) => panic!("an unbounded lane was accepted"),
    }
}

#[test]
fn a_lane_on_a_pattern_that_does_not_exist_is_refused() {
    let (mut project, _) = session();
    let refused = project.commit(
        ops::set_cc_lane(MidiSourceId::new(), 1, points(&[(0, 10)])),
        2,
    );
    assert!(refused.is_err(), "there is no such pattern");
}
