//! `Wavelyne Delay`'s own behaviour: the delay it always was (the tests it always had), then
//! TASK-642's two lines, routings, filters, taps, effects and modulation.

use super::*;
use crate::device::Context;
use crate::registry;
use crate::testing::{render, sine, GATE_RATE};

#[test]
fn a_synced_delay_follows_the_sessions_tempo_and_not_its_own_knob() {
    // ⛔ The property that stops a device and a session disagreeing. The
    // Time knob is left alone; only the tempo moves.
    let spec = registry::find("delay").expect("in the roster");
    let echo_at = |tempo: f64| {
        let mut device = Delay::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(SYNC, 5.0); // 1/4
        device.set_param(FEEDBACK, 0.0);
        device.set_param(MIX, 100.0);
        device.set_param(LOW_CUT, 20.0);
        device.set_param(HIGH_CUT, 20_000.0);

        // ⚠ **Planar, so the flat buffer is not the signal.** A block is
        // the left channel then the right, so chunking one long array and
        // then scanning it end to end reads L, R, L, R in 256-frame
        // stripes — which is what made the first version of this test
        // report an echo at 47935 samples.
        let block = 512;
        let frames = 96_000;
        let context = Context {
            sample_rate: GATE_RATE,
            tempo_bpm: tempo,
            rolling: true,
            ..Context::default()
        };
        let mut scratch = vec![0.0_f64; block * crate::device::CHANNELS];
        let mut heard = Vec::with_capacity(frames);
        let mut at = 0;
        while at < frames {
            let take = block.min(frames - at);
            scratch.fill(0.0);
            if at == 0 {
                scratch[64] = 1.0;
                scratch[block + 64] = 1.0;
            }
            {
                let (head, rest) = scratch.split_at_mut(block);
                let mut frame = Block {
                    lanes: [&mut head[..take], &mut rest[..take]],
                    notes: &[],
                    context,
                };
                device.process(&mut frame);
            }
            heard.extend_from_slice(&scratch[..take]);
            at += take;
        }
        heard
            .iter()
            .enumerate()
            .skip(200)
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .map(|(index, _)| index - 64)
    };
    // A quarter note at 120 bpm is 0.5 s; at 60 bpm it is 1.0 s.
    let fast = echo_at(120.0).expect("an echo");
    let slow = echo_at(60.0).expect("an echo");
    #[allow(clippy::cast_precision_loss)]
    let expected_fast = (0.5 * GATE_RATE) as usize;
    assert!(
        fast.abs_diff(expected_fast) < 2_000,
        "120 bpm echoed at {fast}, expected about {expected_fast}"
    );
    assert!(
        slow > fast * 3 / 2,
        "halving the tempo did not lengthen the delay ({fast} then {slow})"
    );
}

/// Where each of the first `count` repeats of an impulse lands, in samples
/// after the impulse.
fn repeats(device: &mut dyn StockDevice, count: usize, spacing: usize) -> Vec<usize> {
    let mut input = vec![0.0_f64; spacing * (count + 1) + 4_800];
    input[100] = 1.0;
    let output = render(device, &input, 480);
    (1..=count)
        .map(|repeat| {
            let expected = 100 + spacing * repeat;
            let from = expected - spacing / 2;
            let to = (expected + spacing / 2).min(output.len());
            let (at, _) = output[from..to]
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                .expect("a window");
            from + at - 100
        })
        .collect()
}

#[test]
fn a_sixteenth_at_120_bpm_repeats_every_125_milliseconds() {
    // ⛔⛔ **CRD6 — THE DIFFUSERS WERE A SECOND DELAY IN THE LOOP.**
    //
    // ▶ Four all-passes sat between the line and the feedback, and an
    // all-pass at a Diffusion of zero is a PURE DELAY of its own length.
    // So every repeat came back 909 samples — 19 ms — later than the tempo
    // said, and the error ADDED UP: the fourth sixteenth landed a whole
    // 32nd late. A tempo-synced delay that drifts off the grid is the one
    // thing it must not do.
    let spec = registry::find("delay").expect("in the roster");
    let mut device = Delay::new(spec);
    device.prepare(GATE_RATE, 512);
    device.set_param(SYNC, 1.0); // 1/16
    device.set_param(FEEDBACK, 70.0);
    device.set_param(MIX, 100.0);
    device.set_param(LOW_CUT, 20.0);
    device.set_param(HIGH_CUT, 20_000.0);
    let spacing = 6_000; // 125 ms at 48 kHz
    for (repeat, at) in repeats(&mut device, 4, spacing).into_iter().enumerate() {
        let expected = spacing * (repeat + 1);
        assert!(
            at.abs_diff(expected) <= 1,
            "repeat {} landed at {at}, expected {expected}",
            repeat + 1
        );
    }
    // ⚠ And with the diffusers working, the repeats are still on time.
    //
    // ⛔ **Measured by where each repeat's ENERGY sits, not by its
    // loudest sample.** A diffused repeat is a smear, and its loudest
    // sample can land a diffuser's length either side of the beat
    // depending on how the smear's taps happen to add — the first version
    // of this check picked the peak and read 908 samples early on a
    // repeat that was on time. An all-pass's energy centroid is exactly
    // its own delay at every coefficient, which is the delay the line is
    // shortened by; so the centroid is the timing, and it is on the beat.
    let mut diffused = Delay::new(spec);
    diffused.prepare(GATE_RATE, 512);
    diffused.set_param(SYNC, 1.0);
    diffused.set_param(FEEDBACK, 70.0);
    diffused.set_param(DIFFUSION, 60.0);
    diffused.set_param(MIX, 100.0);
    diffused.set_param(LOW_CUT, 20.0);
    diffused.set_param(HIGH_CUT, 20_000.0);
    let mut input = vec![0.0_f64; spacing * 4 + 4_800];
    input[100] = 1.0;
    let output = render(&mut diffused, &input, 480);
    for repeat in 1..=3 {
        let expected = 100 + spacing * repeat;
        let (from, to) = (expected - spacing / 2, expected + spacing / 2);
        let (mut weighted, mut energy) = (0.0, 0.0);
        for (at, sample) in output.iter().enumerate().take(to).skip(from) {
            #[allow(clippy::cast_precision_loss)]
            let at = at as f64;
            weighted += at * sample * sample;
            energy += sample * sample;
        }
        let centroid = weighted / energy.max(1e-30);
        #[allow(clippy::cast_precision_loss)]
        let expected = expected as f64;
        assert!(
            (centroid - expected).abs() < 100.0,
            "diffused, repeat {repeat}'s energy sat at {centroid:.0}, expected {expected}"
        );
    }
}

#[test]
fn feedback_past_unity_saturates_rather_than_running_away() {
    // ⛔ **CRD14 — 110 % feedback and nothing to stop it.** Every repeat
    // was a tenth louder than the last, without limit, until the line held
    // infinities and then NaN — and a NaN in a feedback loop never leaves.
    let spec = registry::find("delay").expect("in the roster");
    let mut device = Delay::new(spec);
    device.prepare(GATE_RATE, 512);
    device.set_param(SYNC, 0.0);
    device.set_param(TIME, 50.0);
    device.set_param(FEEDBACK, 110.0);
    device.set_param(MIX, 100.0);
    device.set_param(LOW_CUT, 20.0);
    device.set_param(HIGH_CUT, 20_000.0);
    let mut input = vec![0.0_f64; 48_000 * 20];
    for (index, slot) in input.iter_mut().take(1_200).enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let phase = core::f64::consts::TAU * 440.0 * index as f64 / GATE_RATE;
        *slot = 0.5 * phase.sin();
    }
    let output = render(&mut device, &input, 480);
    let late = output[48_000 * 19..]
        .iter()
        .fold(0.0_f64, |worst, s| worst.max(s.abs()));
    assert!(
        late.is_finite() && late < 2.0,
        "twenty seconds in, the loop was at {late}"
    );
    assert!(
        late > 0.05,
        "past unity should self-oscillate, not die: {late}"
    );
}

#[test]
fn a_hot_input_is_echoed_whole_rather_than_saturated_at_no_feedback() {
    // ⛔⛔ **The loop's bound wrapped the INPUT too.** CRD14's first fix
    // bounded everything written to the line — dry plus feedback — so a
    // +6 dBFS peak went in as 1.48 even at zero feedback, and its echo
    // came back two and a half decibels low and tanh-bent. Only what
    // RECIRCULATES can run away; only that is bounded.
    let spec = registry::find("delay").expect("in the roster");
    let mut device = Delay::new(spec);
    device.prepare(GATE_RATE, 512);
    device.set_param(SYNC, 0.0);
    device.set_param(TIME, 50.0);
    device.set_param(FEEDBACK, 0.0);
    device.set_param(MIX, 100.0);
    device.set_param(LOW_CUT, 20.0);
    device.set_param(HIGH_CUT, 20_000.0);
    let mut input = vec![0.0_f64; 9_600];
    for (index, slot) in input.iter_mut().take(1_200).enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let phase = core::f64::consts::TAU * 440.0 * index as f64 / GATE_RATE;
        *slot = 2.0 * phase.sin();
    }
    let output = render(&mut device, &input, 480);
    // ⚠ 50 ms is 2 400 samples: the echo of the burst is 2 400..3 600.
    let echo = output[2_600..3_400]
        .iter()
        .fold(0.0_f64, |most, sample| most.max(sample.abs()));
    assert!(
        (echo - 2.0).abs() < 0.1,
        "a +6 dBFS input came back at {echo:.3} with no feedback"
    );
}

#[test]
fn a_nan_on_the_input_does_not_live_in_the_line_for_ever() {
    // ⛔ CRD14's other half: one bad sample from upstream is one bad
    // sample, not a delay that answers NaN until it is rebuilt.
    let spec = registry::find("delay").expect("in the roster");
    let mut device = Delay::new(spec);
    device.prepare(GATE_RATE, 512);
    device.set_param(SYNC, 0.0);
    device.set_param(TIME, 50.0);
    device.set_param(FEEDBACK, 60.0);
    let mut input = sine(440.0, 0.3, 48_000, GATE_RATE);
    input[1_000] = f64::NAN;
    let output = render(&mut device, &input, 480);
    assert!(
        output[4_800..].iter().all(|s| s.is_finite()),
        "a single NaN on the input was still coming out of the line"
    );
}

#[test]
fn a_delay_declares_no_latency_because_a_delay_is_not_latency() {
    // ⚠ Reporting the delay time would make the graph pull every other
    // track back by it, which is the opposite of what is wanted.
    let mut device = registry::build("delay", GATE_RATE, 512).expect("built");
    assert_eq!(device.latency_samples(), 0);
    device.set_param(TIME, 4_000.0);
    assert_eq!(device.latency_samples(), 0);
}

#[test]
fn freeze_holds_what_is_in_the_line_rather_than_letting_it_decay() {
    let spec = registry::find("delay").expect("in the roster");
    let mut device = Delay::new(spec);
    device.prepare(GATE_RATE, 512);
    device.set_param(SYNC, 0.0);
    device.set_param(TIME, 100.0);
    device.set_param(FEEDBACK, 50.0);
    device.set_param(MIX, 100.0);
    device.set_param(LOW_CUT, 20.0);
    device.set_param(HIGH_CUT, 20_000.0);

    let input = sine(440.0, 0.5, 24_000, GATE_RATE);
    let primed = render(&mut device, &input, 256);
    assert!(primed.iter().any(|sample| sample.abs() > 0.05));

    device.set_param(FREEZE, 1.0);
    let held = render(&mut device, &vec![0.0; 96_000], 256);
    let late = &held[80_000..];
    let energy = late.iter().map(|s| s * s).sum::<f64>() / late.len() as f64;
    assert!(
        energy.sqrt() > 0.001,
        "the freeze decayed to {}",
        energy.sqrt()
    );
}
