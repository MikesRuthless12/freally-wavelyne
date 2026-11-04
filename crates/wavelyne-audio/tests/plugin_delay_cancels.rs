//! ⛔ **The null test. TASK-072's only proof.**
//!
//! The roadmap does not hedge: *"Verified by a **null test**: the same signal
//! through a latency-reporting plugin and around it must cancel to silence. That
//! test is the only proof that counts."*
//!
//! ⛔ **It drives the REAL render plan**, not [`wavelyne_audio::pdc`]'s arithmetic.
//! Phase Gate 5's lesson was that arithmetic which is right and a graph that
//! never applies it look identical from below the seam — *"`value_at_with` is
//! documented as the one function that resolves the two and had no caller
//! outside its own tests."* So this test builds a plan, renders blocks through
//! it, and listens.
//!
//! ## What the graph is
//!
//! ```text
//!   capture 0 ─┬─ delay(N)  "the plugin"  ─┬─ sum ─ emit 0
//!              └─ delay(N)  "the fix"   ───┘
//! ```
//!
//! One arm stands for a device that reports `N` frames of latency: it really
//! delays the signal by `N`. The other arm is the dry path, which
//! [`wavelyne_audio::pdc`] says must be delayed by the same `N` so the two land
//! together. Inverting one of them and summing must give **silence**.
//!
//! ⚠ **The inversion is a gain of −1**, which is what a real null test does at
//! the desk. If the compensation is off by a single sample the sum is a
//! difference, not silence, and the assertion is an exact zero rather than a
//! threshold — because two identical signals subtracted really are exactly zero
//! in floating point.

use wavelyne_audio::graph::{GraphBuilder, NodeKind, PanLaw, RenderPlan};
use wavelyne_audio::meter::Meters;
use wavelyne_audio::pdc::{compensate, LatencyNode};

// ⚠ An integration test binary links the whole crate's dependency list — see
// the note in `audio_thread.rs`.
use cpal as _;
use crossbeam_channel as _;
use flacenc as _;
use midir as _;
use wavelyne_dsp as _;
use wavelyne_studio as _;
use rusty_mp3 as _;
use rusty_vorbis as _;
use serde as _;
use thiserror as _;
use ts_rs as _;
#[cfg(target_os = "windows")]
use windows as _;

/// One block of frames, at the block size everything here uses.
const FRAMES: usize = 128;

/// Build the null-test plan for a device reporting `latency` frames.
///
/// `compensated` is what makes this a test rather than a demonstration: with it
/// `false`, the dry arm is *not* delayed and the sum must NOT cancel.
fn null_plan(latency: u32, compensated: bool) -> Box<RenderPlan> {
    // The arithmetic first, exactly as the mixer will do it.
    let graph = [
        LatencyNode {
            own: 0,
            inputs: vec![],
        }, // 0: the source
        LatencyNode {
            own: latency,
            inputs: vec![0],
        }, // 1: the device
        LatencyNode {
            own: 0,
            inputs: vec![0],
        }, // 2: the dry path
        LatencyNode {
            own: 0,
            inputs: vec![1, 2],
        }, // 3: the sum
    ];
    let answer = match compensate(&graph) {
        Ok(answer) => answer,
        Err(error) => panic!("the null graph is not topological: {error}"),
    };
    // ⛔ The arithmetic must say the dry arm needs exactly the device's latency.
    assert_eq!(answer.delay_for(3, 0), 0, "the wet arm is already late");
    assert_eq!(
        answer.delay_for(3, 1),
        latency,
        "the dry arm is what has to wait"
    );

    let mut builder = GraphBuilder::new();
    let source = builder.add(NodeKind::Capture { channel: 0 }, &[]);

    // The "plugin": a delay of `latency`, which is what a latency-reporting
    // device does to the signal by definition.
    let wet = builder.add_delay(source, latency);

    // The dry path, inverted so the sum is a difference.
    let inverted = builder.add(
        NodeKind::Gain {
            gain: -1.0,
            pan: 0.0,
            pan_law: PanLaw::Balance,
            automation: None,
            balance: None,
        },
        &[source],
    );
    let dry = if compensated {
        builder.add_delay(inverted, answer.delay_for(3, 1))
    } else {
        inverted
    };

    let sum = builder.add(NodeKind::Sum, &[wet, dry]);
    builder.add(NodeKind::Emit { channel: 0 }, &[sum]);

    match builder.build(FRAMES) {
        Ok(plan) => Box::new(plan),
        Err(error) => panic!("the null graph does not build: {error:?}"),
    }
}

/// Render `blocks` blocks of a ramp through the plan and collect the output.
fn render(plan: &mut RenderPlan, blocks: usize) -> Vec<f32> {
    let meters = Meters::new(4);
    let mut collected = Vec::with_capacity(blocks * FRAMES);
    let mut sample = 0_usize;
    for _ in 0..blocks {
        // ⚠ A ramp rather than a sine: every sample is a different value, so an
        // off-by-one shows up as a difference rather than cancelling by luck at
        // the zero crossings.
        let input: Vec<f32> = (0..FRAMES)
            .map(|_| {
                sample += 1;
                ((sample % 97) as f32) / 97.0 - 0.5
            })
            .collect();
        let mut output = vec![0.0_f32; FRAMES];
        let rendered = plan.process(
            &input,
            1,
            &mut output,
            1,
            FRAMES,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
        assert_eq!(rendered, FRAMES);
        collected.extend_from_slice(&output);
    }
    collected
}

#[test]
fn a_compensated_plugin_cancels_to_exact_silence() {
    // ⛔ **THE null test.** 512 frames is a linear-phase EQ's order of
    // magnitude, and it is more than one block — so this also proves the delay
    // line is continuous across block boundaries, which a single-block test
    // could not see.
    for latency in [0, 1, 64, 127, 128, 129, 512] {
        let mut plan = null_plan(latency, true);
        let output = render(&mut plan, 8);
        let worst = output
            .iter()
            .fold(0.0_f32, |worst, sample| worst.max(sample.abs()));
        assert_eq!(
            worst, 0.0,
            "at {latency} frames the null did not cancel: worst sample {worst}"
        );
    }
}

#[test]
fn without_compensation_the_same_graph_does_not_cancel() {
    // ⛔ **The sabotage.** A null test that passes with the compensation
    // removed is a null test that is measuring nothing — which is exactly the
    // failure `wavelyne-what-a-green-suite-hid` records: *"a sabotage is only
    // evidence when the command actually exercises the file."*
    let mut plan = null_plan(512, false);
    let output = render(&mut plan, 8);
    let worst = output
        .iter()
        .fold(0.0_f32, |worst, sample| worst.max(sample.abs()));
    assert!(
        worst > 0.1,
        "an uncompensated 512-frame delay must be audible, and it measured {worst}"
    );
}

#[test]
fn a_zero_latency_device_still_cancels_and_costs_nothing_audible() {
    // ⚠ `add_delay` adds a node even at zero, so that a plugin whose reported
    // latency changes does not need a different graph. This is the proof that
    // the extra node is inaudible.
    let mut plan = null_plan(0, true);
    let output = render(&mut plan, 4);
    assert!(output.iter().all(|sample| *sample == 0.0));
}

#[test]
fn the_delay_a_plan_applies_is_the_delay_the_arithmetic_asked_for() {
    // ⛔ The seam between `pdc` and `graph`, asserted directly: an impulse in,
    // and the peak must come out exactly `latency` samples later.
    const LATENCY: u32 = 100;
    let mut builder = GraphBuilder::new();
    let source = builder.add(NodeKind::Capture { channel: 0 }, &[]);
    let delayed = builder.add_delay(source, LATENCY);
    builder.add(NodeKind::Emit { channel: 0 }, &[delayed]);
    let mut plan = match builder.build(FRAMES) {
        Ok(plan) => plan,
        Err(error) => panic!("{error:?}"),
    };

    let meters = Meters::new(1);
    let mut input = vec![0.0_f32; FRAMES];
    input[0] = 1.0;
    let mut output = vec![0.0_f32; FRAMES];
    plan.process(
        &input,
        1,
        &mut output,
        1,
        FRAMES,
        &meters,
        &wavelyne_audio::taps::Taps::none(),
    );

    let peak = output.iter().position(|sample| *sample > 0.5);
    assert_eq!(
        peak,
        Some(LATENCY as usize),
        "the impulse must arrive exactly {LATENCY} samples late"
    );
}

#[test]
fn a_delay_line_survives_a_block_boundary() {
    // ⛔ An impulse at the end of one block must come out in the *next* one. A
    // ring whose cursor resets per block loses it entirely, and the null test
    // above would still pass on a single block.
    const LATENCY: u32 = 64;
    let mut builder = GraphBuilder::new();
    let source = builder.add(NodeKind::Capture { channel: 0 }, &[]);
    let delayed = builder.add_delay(source, LATENCY);
    builder.add(NodeKind::Emit { channel: 0 }, &[delayed]);
    let mut plan = match builder.build(FRAMES) {
        Ok(plan) => plan,
        Err(error) => panic!("{error:?}"),
    };

    let meters = Meters::new(1);
    let mut first = vec![0.0_f32; FRAMES];
    first[FRAMES - 1] = 1.0;
    let mut output = vec![0.0_f32; FRAMES];
    plan.process(
        &first,
        1,
        &mut output,
        1,
        FRAMES,
        &meters,
        &wavelyne_audio::taps::Taps::none(),
    );
    assert!(
        output.iter().all(|sample| *sample < 0.5),
        "it is not out yet"
    );

    let second = vec![0.0_f32; FRAMES];
    plan.process(
        &second,
        1,
        &mut output,
        1,
        FRAMES,
        &meters,
        &wavelyne_audio::taps::Taps::none(),
    );
    let peak = output.iter().position(|sample| *sample > 0.5);
    assert_eq!(
        peak,
        Some(LATENCY as usize - 1),
        "and it arrives in the next block, still exactly {LATENCY} samples on"
    );
}

/// A ramp through one compensation line of `LATENCY` frames, and nothing else.
fn delayed_ramp() -> Box<RenderPlan> {
    let mut builder = GraphBuilder::new();
    let source = builder.add(NodeKind::Capture { channel: 0 }, &[]);
    let delayed = builder.add_delay(source, CARRIED_LATENCY);
    builder.add(NodeKind::Emit { channel: 0 }, &[delayed]);
    match builder.build(FRAMES) {
        Ok(plan) => Box::new(plan),
        Err(error) => panic!("{error:?}"),
    }
}

/// The compensation the two carry tests hold across a rebuild or a wrap.
const CARRIED_LATENCY: u32 = 300;

/// Input frame `n` of the ramp those tests feed: every frame its own value.
fn ramp_at(n: usize) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let value = (n % 1_000) as f32 / 1_000.0 + 0.001;
    value
}

/// ⛔ Asserts `output[n]` is `ramp_at(n − CARRIED_LATENCY)` for every frame
/// past the first line's worth, and names the first frame that is not.
fn assert_delayed_by_the_line(output: &[f32], what: &str) {
    let latency = CARRIED_LATENCY as usize;
    for (at, sample) in output.iter().enumerate().skip(latency) {
        let want = ramp_at(at - latency);
        assert!(
            (sample - want).abs() < 1e-6,
            "⛔ {what}: frame {at} played {sample}, not {want} — the compensation line was emptied"
        );
    }
}

/// ⛔⛔ **R1 (review item 4) — A REBUILD KEEPS WHAT THE COMPENSATION LINE WAS
/// HOLDING.**
///
/// ▶ ST1 carries the running DEVICES across a plan rebuild, but not the
/// `Delay` lines that compensate around them: every swap handed the audio
/// thread brand-new, empty lines. A plugin with latency kept its tail and the
/// tracks levelled against it went silent for the length of the compensation
/// — a hole or a click on every compensated path at every rebuild, and with
/// automation rebuilding on every change, many times a second. Export rebuilds
/// through the same scheduler, so it had the holes too.
#[test]
fn a_rebuild_keeps_what_the_compensation_line_was_holding() {
    let (scheduler, mut audio) = wavelyne_audio::schedule::channel::<RenderPlan>();
    scheduler.publish(delayed_ramp());
    let meters = Meters::new(1);
    let mut collected = Vec::new();
    for block in 0..16 {
        if block == 7 {
            // ⚠ The same graph, rebuilt — what a fader move or an automation
            // pass publishes.
            scheduler.collect();
            scheduler.publish(delayed_ramp());
        }
        audio.take_pending();
        let input: Vec<f32> = (block * FRAMES..(block + 1) * FRAMES)
            .map(ramp_at)
            .collect();
        let mut output = vec![0.0_f32; FRAMES];
        let rendered = audio.render(
            &input,
            1,
            &mut output,
            1,
            FRAMES,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
        assert_eq!(rendered, FRAMES);
        collected.extend_from_slice(&output);
    }
    assert!(scheduler.generation() >= 2, "the rebuild never took over");
    assert_delayed_by_the_line(&collected, "across a rebuild");
}

/// ⛔⛔ **R1 — A LOOP WRAP KEEPS THE COMPENSATION; A LOCATE STILL CLEARS IT.**
///
/// ▶ Every span that did not start where the last one ended cleared every
/// line — a loop wrap included. The players read straight across a wrap, and
/// a latent plugin carries its own tail across it, so the tracks compensated
/// against it went silent for the length of the compensation at every repeat.
/// ⚠ A LOCATE still clears, because what the line holds is from a part of the
/// song the producer has left.
#[test]
fn a_loop_wrap_keeps_the_compensation_and_a_locate_clears_it() {
    const SPAN: u64 = 10 * 65_536;
    let mut plan = delayed_ramp();
    plan.set_rolling(true);
    plan.set_loop_span(Some((0, 40)), Some((0.0, 0.5)));
    let meters = Meters::new(1);
    let mut collected = Vec::new();
    let mut at = 0_u64;
    for block in 0..12 {
        // The fourth block wraps the four-span loop back to its start.
        let to = if block % 4 == 3 { 0 } else { at + SPAN };
        plan.set_span(at, to);
        at = to;
        let input: Vec<f32> = (block * FRAMES..(block + 1) * FRAMES)
            .map(ramp_at)
            .collect();
        let mut output = vec![0.0_f32; FRAMES];
        plan.process(
            &input,
            1,
            &mut output,
            1,
            FRAMES,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
        collected.extend_from_slice(&output);
    }
    assert_delayed_by_the_line(&collected, "across a loop wrap");

    // A locate: the line is emptied.
    plan.set_span(1_000 * SPAN, 1_001 * SPAN);
    let input: Vec<f32> = (0..FRAMES).map(|_| 0.5).collect();
    let mut output = vec![0.0_f32; FRAMES];
    plan.process(
        &input,
        1,
        &mut output,
        1,
        FRAMES,
        &meters,
        &wavelyne_audio::taps::Taps::none(),
    );
    assert!(
        output.iter().all(|sample| *sample == 0.0),
        "a locate played the tail of where the playhead used to be"
    );
}
