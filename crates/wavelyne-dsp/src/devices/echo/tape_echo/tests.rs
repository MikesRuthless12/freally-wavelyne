//! `Wavelyne Tape Echo`'s own behaviour (TASK-642): the machine it always was, then the modes,
//! the rhythm, the styles and the style editor.

use super::*;
use crate::devices::echo::test_util::device;
use crate::testing::{render, GATE_RATE};

/// A Tape Echo at its defaults with the movement and the noise out, free at `ms`.
fn quiet(ms: f64) -> Box<dyn StockDevice> {
    let mut spool = device("tape_echo");
    spool.set_param(SYNC, 0.0);
    spool.set_param(TIME, ms);
    spool.set_param(MIX, 100.0);
    spool.set_param(WOW, 0.0);
    spool.set_param(FLUTTER, 0.0);
    spool.set_param(NOISE, -96.0);
    spool
}

#[test]
fn a_tape_echo_gets_duller_every_time_round() {
    // ⛔ **The saturation and the gap loss are INSIDE the loop.** A tape echo whose repeats
    // came back identical would be a digital delay with hiss on it; the reason the fifth
    // repeat is a smear is that every one goes through the record stage and the head again.
    let mut spool = quiet(100.0);
    spool.set_param(FEEDBACK, 80.0);

    // A burst of 6 kHz, then silence long enough for several repeats.
    let frames = 48_000;
    let mut input = vec![0.0_f64; frames];
    for (index, slot) in input.iter_mut().take(2_400).enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let phase = core::f64::consts::TAU * 6_000.0 * index as f64 / GATE_RATE;
        *slot = 0.5 * phase.sin();
    }
    let output = render(spool.as_mut(), &input, 128);
    let energy =
        |from: usize, to: usize| -> f64 { output[from..to].iter().map(|s| s * s).sum::<f64>().sqrt() };
    // ⚠ The first repeat lands at 100 ms = 4 800 samples; the fifth at 24 000.
    let first = energy(4_800, 7_200);
    let fifth = energy(24_000, 26_400);
    assert!(first > 1e-4, "there were no repeats at all: {first}");
    assert!(
        fifth < first * 0.5,
        "the fifth repeat held {fifth:.5} of 6 kHz against the first's {first:.5}"
    );
}

#[test]
fn a_bucket_echo_is_darker_than_a_tape_one_at_the_same_time() {
    // ⚠ The Medium selector has to be a different machine, not a label.
    let bright = |bucketed: bool| -> f64 {
        let mut spool = quiet(400.0);
        spool.set_param(MEDIUM, if bucketed { 1.0 } else { 0.0 });
        spool.set_param(FEEDBACK, 0.0);
        spool.set_param(AGE, 0.0);
        let input: Vec<f64> = (0..48_000)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 8_000.0 * n as f64 / GATE_RATE;
                0.5 * phase.sin()
            })
            .collect();
        let output = render(spool.as_mut(), &input, 128);
        output[24_000..]
            .iter()
            .fold(0.0_f64, |worst, s| worst.max(s.abs()))
    };
    let tape = bright(false);
    let bbd = bright(true);
    assert!(
        bbd < tape * 0.6,
        "8 kHz came back at {tape:.4} on tape and {bbd:.4} on buckets"
    );
}

#[test]
fn a_bucket_brigade_with_three_heads_still_repeats_at_the_set_time() {
    // ⛔ **CRD15 — every extra head WROTE the line again.** A bucket line is one line; three
    // heads are three taps off it.
    let mut spool = quiet(100.0);
    spool.set_param(MEDIUM, 1.0);
    spool.set_param(STAGES, 2.0);
    spool.set_param(HEADS, 2.0);
    spool.set_param(FEEDBACK, 0.0);
    let mut rng = crate::rng::stream(4, "test/spool/heads");
    let input: Vec<f64> = (0..48_000).map(|_| 0.3 * rng.bipolar()).collect();
    let output = render(spool.as_mut(), &input, 480);
    let correlation_at = |lag: usize| -> f64 {
        let mut cross = 0.0;
        let mut power_out = 0.0;
        let mut power_in = 0.0;
        for n in 12_000..48_000 {
            cross += output[n] * input[n - lag];
            power_out += output[n] * output[n];
            power_in += input[n - lag] * input[n - lag];
        }
        cross / (power_out * power_in).sqrt().max(1e-30)
    };
    let strongest_near = |ms: f64| -> f64 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let centre = (ms / 1_000.0 * GATE_RATE) as usize;
        (centre - 40..centre + 40)
            .map(|lag| correlation_at(lag).abs())
            .fold(0.0_f64, f64::max)
    };
    for ms in [100.0, 50.0, 75.0] {
        let found = strongest_near(ms);
        assert!(
            found > 0.15,
            "no head at {ms} ms (correlation {found:.3}); at a third of the time: {:.3}",
            strongest_near(ms / 3.0)
        );
    }
}
