//! ⛔⛔ **A LANE THAT IS NOT MOVING BUILDS NO PLAN** — ST1 / SP24, part (b).
//!
//! ▶ The playback worker called `Projection::automate` every twenty
//! milliseconds while the transport rolled and then built and published a
//! whole render plan, unconditionally — whether or not one track in the
//! session had a lane. Every build reset every stock device: fifty resets a
//! second of every reverb tail, compressor envelope and held instrument voice,
//! for as long as the producer pressed Play.
//!
//! ⛔ `automate` now answers whether any strip's curve CHANGED, and the worker
//! republishes only when it did. This file holds that answer to the four
//! situations a session is actually in. ⚠ The carry (`wavelyne_audio::rack`)
//! makes a rebuild cheap and tail-preserving; this is the half that makes most
//! passes not rebuild at all.
//!
//! ⚠ **Watched red** (2026-09-24): with `automate` answering `true` on every
//! pass — what the worker used to act on, unconditionally — three of the four
//! fail, first with *"beat 9: a lane holding silence asked for a new plan
//! because the playhead moved"*. The moving lane passes either way, which is
//! why it is here: it is the direction a too-quiet answer would break.

use wavelyne_app::mixer::Projection;
use wavelyne_audio::mixer::Mixer;
use wavelyne_audio::transport::SUBTICKS_PER_TICK;
use wavelyne_project::automation::{AutomationPoint, AutomationTarget};
use wavelyne_project::project::Project;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AuthorId, TrackId};

// ⚠ Workspace dependencies this test does not use.
use engine as _;
use freally_extract as _;
use freally_library as _;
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

const PPQ: u64 = 960;

fn commit(
    project: &mut Project,
    gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
    at: i64,
) {
    match project.commit(gesture, at) {
        Ok(Some(_)) => {}
        Ok(None) => panic!("the gesture changed nothing"),
        Err(error) => panic!("the project refused the gesture: {error}"),
    }
}

/// A project with one audio track, and — when `ramp` — a volume lane that
/// falls from full to silence over the first four beats and holds there.
fn session(ramp: bool) -> (Project, TrackId) {
    let mut project = Project::new(AuthorId::nil(), "Still", 0);
    let track = Track::new(TrackKind::Audio, "Pad");
    let id = track.id;
    commit(&mut project, ops::add_track(track), 1);
    if ramp {
        let points = vec![
            AutomationPoint {
                tick: 0,
                value: 1.0,
                curve: 0.0,
            },
            AutomationPoint {
                tick: PPQ * 4,
                value: 0.0,
                curve: 0.0,
            },
        ];
        let gesture = ops::set_automation(&project, id, AutomationTarget::Volume, points);
        commit(&mut project, gesture, 2);
    }
    (project, id)
}

/// One worker pass over `[from_beat, from_beat + 1)`, as `main.rs` makes it.
fn pass(project: &Project, projection: &Projection, mixer: &mut Mixer, from_beat: u64) -> bool {
    projection.automate(
        project,
        mixer,
        from_beat * PPQ * SUBTICKS_PER_TICK,
        (from_beat + 1) * PPQ * SUBTICKS_PER_TICK,
    )
}

#[test]
fn a_lane_past_its_last_point_builds_no_plan_as_the_playhead_moves() {
    // ⛔⛔ **The ordinary case, and the one that cost the most.** Past its last
    // point a lane holds one value; the worker re-anchors that flat curve at
    // the playhead on every pass, and judged by equality every pass was a new
    // curve — so every pass was a new plan and every device reset.
    let (project, _) = session(true);
    let mut mixer = Mixer::new();
    let mut projection = Projection::new();
    projection.apply(&project, &mut mixer);

    assert!(
        pass(&project, &projection, &mut mixer, 8),
        "the first curve a strip is given is a change"
    );
    for beat in 9..20 {
        assert!(
            !pass(&project, &projection, &mut mixer, beat),
            "beat {beat}: a lane holding silence asked for a new plan because the playhead moved"
        );
    }
}

#[test]
fn a_session_with_no_lanes_builds_no_plan() {
    // ⛔ Most sessions. The worker used to build a plan fifty times a second
    // for them anyway.
    let (project, _) = session(false);
    let mut mixer = Mixer::new();
    let mut projection = Projection::new();
    projection.apply(&project, &mut mixer);
    for beat in 0..8 {
        assert!(
            !pass(&project, &projection, &mut mixer, beat),
            "beat {beat}: a session with no automation asked for a new plan"
        );
    }
}

#[test]
fn a_moving_lane_builds_a_plan_every_pass() {
    // ⚠ The other direction, so the answer cannot be "never": a fader that is
    // sweeping needs each span's curve, or it steps once and holds.
    let (project, _) = session(true);
    let mut mixer = Mixer::new();
    let mut projection = Projection::new();
    projection.apply(&project, &mut mixer);
    for beat in 0..3 {
        assert!(
            pass(&project, &projection, &mut mixer, beat),
            "beat {beat}: a moving lane did not ask for the plan that carries it"
        );
    }
}

#[test]
fn a_deleted_lane_builds_one_plan_and_then_none() {
    // ⚠ The fader must stop following a lane the producer removed on the very
    // next pass — and then stop asking.
    let (mut project, id) = session(true);
    let mut mixer = Mixer::new();
    let mut projection = Projection::new();
    projection.apply(&project, &mut mixer);
    assert!(pass(&project, &projection, &mut mixer, 8));

    commit(
        &mut project,
        ops::remove_automation(id, AutomationTarget::Volume),
        3,
    );
    projection.apply(&project, &mut mixer);
    assert!(
        pass(&project, &projection, &mut mixer, 9),
        "removing the lane did not ask for a plan without it"
    );
    assert!(
        !pass(&project, &projection, &mut mixer, 10),
        "a strip with no lane kept asking for plans"
    );
}

#[test]
fn a_held_value_that_changes_builds_a_plan() {
    // ⛔ R1: the other side of `sounds_like`. Past its last point a lane holds
    // one value; moving that point changes the value the fader holds, and a
    // flat curve compared only by its anchor would say nothing had moved.
    let (mut project, id) = session(true);
    let mut mixer = Mixer::new();
    let mut projection = Projection::new();
    projection.apply(&project, &mut mixer);
    assert!(pass(&project, &projection, &mut mixer, 8));
    assert!(!pass(&project, &projection, &mut mixer, 9));

    let points = vec![
        AutomationPoint {
            tick: 0,
            value: 1.0,
            curve: 0.0,
        },
        AutomationPoint {
            tick: PPQ * 4,
            value: 0.5,
            curve: 0.0,
        },
    ];
    let gesture = ops::set_automation(&project, id, AutomationTarget::Volume, points);
    commit(&mut project, gesture, 3);
    projection.apply(&project, &mut mixer);
    assert!(
        pass(&project, &projection, &mut mixer, 10),
        "the held value moved from silence to half and no plan was asked for"
    );
    assert!(
        !pass(&project, &projection, &mut mixer, 11),
        "the new held value kept asking for plans"
    );
}
