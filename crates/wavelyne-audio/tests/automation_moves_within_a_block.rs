//! ⛔ **Automation is sample-accurate** — TASK-058, FR-021.
//!
//! ⛔ **A specific claim, and this is where it is proved.** A parameter that
//! moved once per block would step 187 times a second at 256 frames and 48 kHz.
//! What is asserted here is that the value is different at different SAMPLES of
//! one block — not merely different between blocks.

use wavelyne_audio::automation::{Curve, MAX_BREAKPOINTS};
use wavelyne_audio::graph::{GraphBuilder, NodeKind, PanLaw};
use wavelyne_audio::meter::Meters;

// ⚠ Workspace dependencies this test does not use.
use cpal as _;
use crossbeam_channel as _;
use flacenc as _;
use midir as _;
use rusty_mp3 as _;
use rusty_vorbis as _;
use serde as _;
use thiserror as _;
use ts_rs as _;
use wavelyne_dsp as _;
use wavelyne_studio as _;
#[cfg(target_os = "windows")]
use windows as _;

/// A plan that takes one input channel through an automated fader.
fn plan(curve: Option<Curve>) -> wavelyne_audio::graph::RenderPlan {
    let mut builder = GraphBuilder::new();
    let capture = builder.add(NodeKind::Capture { channel: 0 }, &[]);
    let at = curve.map(|curve| builder.add_curve(curve));
    let fader = builder.add(
        NodeKind::Gain {
            gain: 1.0,
            pan: 0.0,
            pan_law: PanLaw::Balance,
            automation: at,
            balance: None,
        },
        &[capture],
    );
    builder.add(NodeKind::Emit { channel: 0 }, &[fader]);
    match builder.build(64) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    }
}

/// Renders eight frames of ones through `plan` across the given subtick span.
fn render(plan: &mut wavelyne_audio::graph::RenderPlan, from: u64, to: u64) -> Vec<f32> {
    let input = vec![1.0_f32; 8];
    let mut output = vec![0.0_f32; 8];
    plan.set_span(from, to);
    plan.process(
        &input,
        1,
        &mut output,
        1,
        8,
        &Meters::new(0),
        &wavelyne_audio::taps::Taps::none(),
    );
    output
}

#[test]
fn a_fader_with_no_curve_is_a_plain_multiply() {
    // ⚠ The ordinary case — nearly every fader in nearly every session.
    let mut built = plan(None);
    let out = render(&mut built, 0, 800);
    assert!(out.iter().all(|value| (value - 1.0).abs() < 1e-6));
}

#[test]
fn a_curve_moves_the_value_inside_one_block() {
    // ⛔ The claim. Eight frames across a ramp from 0.0 to 1.0: every frame has
    // its own value, and the first and last are the ends of the ramp.
    let mut curve = Curve::flat(0.0);
    assert!(curve.push(800, 1.0));
    let mut built = plan(Some(curve));
    let out = render(&mut built, 0, 800);

    assert!(
        out[0].abs() < 1e-6,
        "the block should start at the ramp's start"
    );
    assert!(out[7] > 0.8, "and end near its end: {}", out[7]);
    for pair in out.windows(2) {
        assert!(
            pair[1] > pair[0],
            "every sample should be louder than the one before it: {out:?}"
        );
    }
}

#[test]
fn a_flat_curve_takes_the_cheap_path_and_still_answers_correctly() {
    let mut built = plan(Some(Curve::flat(0.25)));
    let out = render(&mut built, 0, 800);
    assert!(
        out.iter().all(|value| (value - 0.25).abs() < 1e-6),
        "{out:?}"
    );
}

#[test]
fn a_block_past_the_end_of_the_curve_holds_its_last_value() {
    // ⚠ At most one worker tick stale, and a stale value is better than an
    // invented one — see `Curve::at`.
    let mut curve = Curve::flat(0.0);
    assert!(curve.push(100, 1.0));
    let mut built = plan(Some(curve));
    let out = render(&mut built, 1_000, 2_000);
    assert!(
        out.iter().all(|value| (value - 1.0).abs() < 1e-6),
        "{out:?}"
    );
}

#[test]
fn a_stopped_transport_reads_one_point_of_the_curve() {
    // ⚠ `from == to`. Every sample of the block reads the same place, which is
    // what a stopped transport should sound like.
    let mut curve = Curve::flat(0.0);
    assert!(curve.push(800, 1.0));
    let mut built = plan(Some(curve));
    let out = render(&mut built, 400, 400);
    let first = out[0];
    assert!(
        out.iter().all(|value| (value - first).abs() < 1e-6),
        "{out:?}"
    );
}

#[test]
fn a_step_in_the_curve_is_a_step_in_the_block() {
    // ⛔ Two breakpoints at one subtick. The samples before it are at the old
    // value and the ones after at the new — which is how a producer writes a
    // mute that snaps rather than fades.
    let mut curve = Curve::flat(1.0);
    assert!(curve.push(400, 1.0));
    assert!(curve.push(400, 0.0));
    assert!(curve.push(800, 0.0));
    let mut built = plan(Some(curve));
    let out = render(&mut built, 0, 800);
    assert!((out[0] - 1.0).abs() < 1e-6, "{out:?}");
    assert!(out[7].abs() < 1e-6, "{out:?}");
}

#[test]
fn a_curve_refuses_a_breakpoint_that_goes_backwards() {
    // ⚠ Sorting is work nobody should be doing on this side of the seam, so a
    // point out of order is dropped rather than silently reordered.
    let mut curve = Curve::flat(0.5);
    assert!(curve.push(100, 0.6));
    assert!(!curve.push(50, 0.7), "a backwards point should be refused");
    assert_eq!(curve.len(), 2);
}

#[test]
fn a_curve_refuses_a_value_that_is_not_a_number() {
    // ⛔ A `NaN` multiplies a track into silence for the rest of the session.
    // The model refuses one on the way in; this is the second wall.
    let mut curve = Curve::flat(0.5);
    assert!(!curve.push(100, f32::NAN));
    assert!(!curve.push(100, f32::INFINITY));
    assert_eq!(curve.len(), 1);
}

#[test]
fn a_curve_stops_taking_points_at_its_bound_rather_than_growing() {
    // ⛔ It is a fixed-size buffer on the audio thread — see the module header.
    let mut curve = Curve::flat(0.0);
    for at in 1..(MAX_BREAKPOINTS as u64 + 10) {
        curve.push(at, 0.5);
    }
    assert_eq!(curve.len(), MAX_BREAKPOINTS);
}

#[test]
fn a_curve_is_flat_only_when_it_really_is() {
    assert!(Curve::flat(0.4).is_flat());
    let mut same = Curve::flat(0.4);
    assert!(same.push(100, 0.4));
    assert!(same.is_flat());
    let mut moving = Curve::flat(0.4);
    assert!(moving.push(100, 0.5));
    assert!(!moving.is_flat());
}
