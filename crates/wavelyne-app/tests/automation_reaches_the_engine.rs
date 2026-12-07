//! ⛔ **The curve the audio thread is handed is the curve the project drew** —
//! TASK-058, and the half of it that had no test.
//!
//! `automation_moves_within_a_block.rs` tests `Curve` directly: given
//! breakpoints, does `at` interpolate. This tests the thing that BUILDS the
//! breakpoints — `Projection::automate` — because that is where the span, the
//! tick-to-subtick conversion and the anchoring live, and none of them were
//! covered.
//!
//! ⚠ **Every test here uses a span that does NOT start at zero**, deliberately.
//! The defect this file was written for was invisible at zero: the curve was
//! anchored at subtick 0 whatever the span, so the first segment ran from the
//! beginning of the session and every sample of the block read a value from
//! almost the end of it. At bar 100 the fader ran a whole beat ahead of the
//! playhead and stepped once per publish instead of sweeping — and a lane that
//! was *not* moving was correct, so it was wrong in exactly the case the
//! feature exists for. Found by the Phase Gate 5 review.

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

const PPQ: u64 = 960;
/// A four-beat ramp from full to silence.
const RAMP: u64 = PPQ * 4;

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

/// A project with one track whose volume ramps 1.0 → 0.0 over four beats.
fn session() -> (Project, TrackId) {
    let mut project = Project::new(AuthorId::nil(), "Sweep", 0);
    let track = Track::new(TrackKind::Audio, "Vocal");
    let id = track.id;
    commit(&mut project, ops::add_track(track), 1);

    let points = vec![
        AutomationPoint {
            tick: 0,
            value: 1.0,
            curve: 0.0,
        },
        AutomationPoint {
            tick: RAMP,
            value: 0.0,
            curve: 0.0,
        },
    ];
    let gesture = ops::set_automation(&project, id, AutomationTarget::Volume, points);
    commit(&mut project, gesture, 2);
    (project, id)
}

/// The curve the engine would be handed for one span.
fn published(from_tick: u64, to_tick: u64) -> wavelyne_audio::automation::Curve {
    let (project, track) = session();
    let mut mixer = Mixer::new();
    let mut projection = Projection::new();
    projection.apply(&project, &mut mixer);
    projection.automate(
        &project,
        &mut mixer,
        from_tick * SUBTICKS_PER_TICK,
        to_tick * SUBTICKS_PER_TICK,
    );

    let Some(channel) = projection.channel_of(track) else {
        panic!("the track has no channel");
    };
    let Some(strip) = mixer.get(channel) else {
        panic!("the channel is not in the mixer");
    };
    let Some(curve) = strip.automation else {
        panic!("the strip was given no curve");
    };
    curve
}

#[test]
fn the_curve_reads_right_at_the_start_of_its_own_span() {
    // ⛔ **The defect, stated as the number a producer would hear.** Halfway
    // through a four-beat fade the gain is 0.5. Anchored at zero, the first
    // segment ran 0 → 2880 ticks and the value at 1920 came out at 0.333 —
    // three and a half decibels down, and getting worse the further into the
    // session the playhead is.
    let curve = published(PPQ * 2, PPQ * 3);
    let at = curve.at(PPQ * 2 * SUBTICKS_PER_TICK);
    assert!(
        (at - 0.5).abs() < 0.01,
        "the span's first sample read {at}, not 0.5"
    );
}

#[test]
fn and_right_at_the_end_of_it() {
    let curve = published(PPQ * 2, PPQ * 3);
    let at = curve.at(PPQ * 3 * SUBTICKS_PER_TICK);
    assert!(
        (at - 0.25).abs() < 0.01,
        "the span's last sample read {at}, not 0.25"
    );
}

#[test]
fn it_sweeps_across_the_span_rather_than_holding() {
    // ⛔ **The whole point of a curve.** A published curve whose value does not
    // move across its span is a fader that steps once per publish — audible as
    // a zipper on anything with content in it.
    let curve = published(PPQ * 2, PPQ * 3);
    let start = curve.at(PPQ * 2 * SUBTICKS_PER_TICK);
    let middle = curve.at(PPQ * 5 / 2 * SUBTICKS_PER_TICK);
    let end = curve.at(PPQ * 3 * SUBTICKS_PER_TICK);
    assert!(start > middle && middle > end, "{start} {middle} {end}");
    assert!(!curve.is_flat(), "a moving lane was published as flat");
}

#[test]
fn a_span_a_hundred_bars_in_is_as_right_as_one_at_the_start() {
    // ⚠ The error grew with position: at bar 100 the ratio `from / to` is so
    // close to one that every sample of every block read the value at the end
    // of the span. Past the ramp the lane holds at silence, which is the value
    // this asserts — and the anchoring is what makes it read that rather than
    // something between 1.0 and 0.0.
    let bar = PPQ * 4;
    let curve = published(bar * 100, bar * 100 + PPQ);
    let at = curve.at(bar * 100 * SUBTICKS_PER_TICK);
    assert!(at.abs() < 0.01, "past the ramp the lane read {at}, not 0");
}

#[test]
fn a_lane_that_is_not_moving_is_published_flat() {
    // ⚠ The cheap path in the renderer: a parameter that is not moving is a
    // multiply by a constant, which is what nearly every fader in a session is.
    let curve = published(PPQ * 8, PPQ * 9);
    assert!(curve.is_flat(), "a lane past its last point is not flat");
}

#[test]
fn a_kata_stamp_moves_the_fader() {
    // ⛔ **Trap 10, and the most expensive kind.** A producer picks a shape,
    // the stamp commits, it is saved into the `.wavelyne`, the panel draws it and
    // the seam counts it — and until the Phase Gate 5 review it moved no fader
    // at all. `value_at_with` is documented as *"the one function that resolves
    // the two"* and had no caller outside its own tests.
    let mut project = Project::new(AuthorId::nil(), "Stamped", 0);
    let track = Track::new(TrackKind::Audio, "Vocal");
    let id = track.id;
    commit(&mut project, ops::add_track(track), 1);

    // ⚠ A shape that falls from full to silence, so what it does is
    // unmistakable — and a lane with NO points of its own, so anything the
    // fader does can only have come from the stamp.
    let kata = wavelyne_project::kata::Kata {
        id: wavelyne_project::KataId::new(),
        name: "Fall".to_owned(),
        points: vec![
            wavelyne_project::kata::KataPoint {
                t: 0.0,
                v: 1.0,
                curve: 0.0,
            },
            wavelyne_project::kata::KataPoint {
                t: 1.0,
                v: 0.0,
                curve: 0.0,
            },
        ],
        sync: wavelyne_project::kata::KataSync::Bars,
        length_beats: 4.0,
    };
    let kata_id = kata.id;
    commit(&mut project, ops::set_kata(kata), 2);

    let gesture = ops::set_automation(&project, id, AutomationTarget::Volume, Vec::new());
    commit(&mut project, gesture, 3);
    let stamp = wavelyne_project::kata::Stamp {
        kata: kata_id,
        start_tick: 0,
        length_ticks: RAMP,
        amount: 1.0,
        offset: 0.0,
        variance: 0.0,
        seed: 1,
        reach: None,
    };
    let gesture = ops::stamp_kata(&project, id, AutomationTarget::Volume, stamp);
    commit(&mut project, gesture, 4);

    let mut mixer = Mixer::new();
    let mut projection = Projection::new();
    projection.apply(&project, &mut mixer);
    projection.automate(
        &project,
        &mut mixer,
        PPQ * SUBTICKS_PER_TICK,
        PPQ * 2 * SUBTICKS_PER_TICK,
    );
    let Some(channel) = projection.channel_of(id) else {
        panic!("the track has no channel");
    };
    let Some(strip) = mixer.get(channel) else {
        panic!("the channel is not in the mixer");
    };
    let Some(curve) = strip.automation else {
        panic!("the strip was given no curve");
    };

    let at = curve.at(PPQ * SUBTICKS_PER_TICK);
    assert!(
        (at - 0.75).abs() < 0.05,
        "a quarter of the way down a four-beat fall the fader read {at}, not 0.75"
    );
    assert!(!curve.is_flat(), "the stamped shape was published as flat");
}
