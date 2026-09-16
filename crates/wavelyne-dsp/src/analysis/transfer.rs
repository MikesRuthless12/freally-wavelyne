//! ⛔⛔ **A DEVICE'S TRANSFER CURVE, MEASURED BY RUNNING IT** — TASK-B2.
//!
//! ▶ Owner instruction, 2026-09-15, with an Ableton EQ Eight screenshot: the
//! device cards want *"the spectral stuff, etc. shown on the UI cards, not just
//! the knobs and that is it"*, and *"an actual UI for the UI cards, not just
//! knobs only"*.
//!
//! # ⛔ EIGHT DEVICES DECLARED THIS PICTURE AND DREW NOTHING
//!
//! `shear`, `triode`, `oxide`, `rasp`, `fold`, `furnace`, `wear` and `gild` all
//! carry `Visual::TransferCurve`, and `DeviceFace` answered `null` for every one
//! of them. ⚠ **That was correct**, and its comment said so: a transfer curve
//! needs a measurement the build did not take, and *"drawing a plausible shape
//! from the controls would be a picture of the panel rather than of the
//! sound"* — [[ronin-a-face-is-declared-not-drawn]], and § 3.5.
//!
//! ▶ **So this takes the measurement.** The declaration was already right; only
//! the tap was missing.
//!
//! # ⛔⛔ IT RUNS THE DEVICE. IT DOES NOT ASK IT.
//!
//! ⚠ **This is stronger than `curve_db_at` and deliberately a different shape.**
//! An EQ *declares* its response and `every_curve_a_device_draws_is_the_curve_it_applies`
//! checks the declaration against real audio — two answers, gated into
//! agreement. ▶ A transfer curve has no second answer to disagree with, because
//! **the measurement is the audio**: a signal goes in through `process` and the
//! output is what a producer would hear. There is nothing to keep in step.
//!
//! # ⚠ A SINE, RISING, RATHER THAN A RAMP
//!
//! ⛔ **A DC ramp would be wrong for most of these devices.** Tape, tube and
//! transformer emulations are not memoryless — they have filtering, bias and
//! hysteresis — and a device fed a slowly-rising DC level shows its DC
//! behaviour, which is not what it does to programme material.
//!
//! ▶ So the probe is a **sine at [`PROBE_HZ`]**, and the curve is read off its
//! **rising half-cycle**, from trough to peak. ⚠ That half is monotonic in the
//! input, so every input level has exactly one output — which is what a curve
//! is. A device with memory traces a slightly different path on the way down,
//! and taking one direction is how this stays single-valued and honest rather
//! than drawing a loop nobody asked for.

use crate::device::{Block, Context, StockDevice, CHANNELS};

/// ⛔ **The probe frequency.**
///
/// ⚠ **Low, but not DC.** Low enough that a device's filtering is not what the
/// curve mostly shows, and high enough to be a signal rather than an offset. ▶ At
/// 48 kHz one cycle is 960 samples, so a half-cycle carries 480 input levels —
/// more than [`POINTS`] needs.
pub const PROBE_HZ: f64 = 50.0;

/// How many points the drawn curve carries. ⚠ Matches the resolution a card is
/// drawn at; more would be measuring the interpolator.
pub const POINTS: usize = 65;

/// ⛔ **How long the device runs before anything is recorded.**
///
/// ⚠ **Filters, envelopes and oversamplers all start empty**, and a curve read
/// from the first cycle is a picture of a device warming up. ▶ Four cycles, which
/// is 80 ms at [`PROBE_HZ`] — longer than any of these devices' time constants.
const SETTLE_CYCLES: usize = 4;

/// One point of a measured transfer curve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransferPoint {
    /// What went in, −1 to 1.
    pub input: f64,
    /// What came out. ⚠ **Not clamped** — a device that adds gain says so.
    pub output: f64,
}

/// ⛔⛔ **Measures what `device` does to a signal, by sending one through it.**
///
/// Answers an empty vector when the device does nothing a curve can show — a
/// note effect, an analyser, anything whose output does not depend on its audio
/// input.
///
/// ⚠ **`device` is left reset**, because a device that has just been swept is
/// not a device at rest and the panel asks it other questions afterwards.
#[must_use]
pub fn measure(device: &mut dyn StockDevice, sample_rate: f64) -> Vec<TransferPoint> {
    if !(sample_rate.is_finite() && sample_rate > 0.0) {
        return Vec::new();
    }
    let cycle = (sample_rate / PROBE_HZ).round().max(4.0) as usize;
    let latency = device.latency_samples() as usize;
    // ⚠ Settle, then one cycle to read, then the device's own latency — which
    // pushes the part being read that much further into the buffer.
    let frames = cycle * (SETTLE_CYCLES + 1) + latency + cycle;

    let mut samples = vec![0.0_f64; frames * CHANNELS];
    for frame in 0..frames {
        #[allow(clippy::cast_precision_loss)]
        let phase = frame as f64 / cycle as f64;
        let value = (phase * std::f64::consts::TAU).sin();
        for lane in 0..CHANNELS {
            samples[lane * frames + frame] = value;
        }
    }
    // ⚠ Kept, because `process` writes over the buffer in place and the input is
    // half of every point.
    let input: Vec<f64> = samples[..frames].to_vec();

    device.reset();
    {
        let context = Context {
            sample_rate,
            ..Context::default()
        };
        let mut block = Block::split(&mut samples, context);
        device.process(&mut block);
    }
    device.reset();

    // ⛔ **The rising half-cycle, after the settle and past the latency.** ▶ A
    // sine rises from its trough at three quarters of a cycle to its peak at one
    // and a quarter; that span is monotonic in the input, so each input level
    // has exactly one output.
    let start = cycle * SETTLE_CYCLES + (cycle * 3) / 4;
    let half = cycle / 2;
    if start + half + latency >= frames {
        return Vec::new();
    }

    let mut points: Vec<TransferPoint> = Vec::with_capacity(POINTS);
    for step in 0..POINTS {
        #[allow(clippy::cast_precision_loss)]
        let at = start + (step * half) / POINTS.max(1);
        let went_in = input.get(at).copied().unwrap_or(0.0);
        // ⚠ **Latency-aligned.** An oversampling saturator reports its latency
        // and a curve read without it is the device's output against an input it
        // has not seen yet — which draws a loop where there is none.
        let came_out = samples.get(at + latency).copied().unwrap_or(0.0);
        if !went_in.is_finite() || !came_out.is_finite() {
            return Vec::new();
        }
        points.push(TransferPoint {
            input: went_in,
            output: came_out,
        });
    }

    // ⛔ **A device that did nothing draws nothing.** ▶ An analyser, a note
    // effect or a bypassed device passes the sine straight through; a straight
    // line through the origin is not information, and a card showing one is the
    // "picture of the panel" this file exists to avoid. ⚠ The threshold is a
    // hair above the arithmetic noise of a pass-through, not a judgement about
    // how much distortion is interesting.
    let moved = points
        .iter()
        .any(|point| (point.output - point.input).abs() > 1e-6);
    if moved {
        points
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;

    const RATE: f64 = 48_000.0;

    /// ⛔ The eight devices that declare `Visual::TransferCurve`.
    const SATURATORS: [&str; 8] = [
        "shear", "triode", "oxide", "rasp", "fold", "furnace", "wear", "gild",
    ];

    #[test]
    fn every_device_that_declares_a_transfer_curve_now_draws_one() {
        // ⛔⛔ **THE WHOLE POINT.** ▶ Eight cards declared this picture and drew
        // nothing, which is what the owner was looking at when they said "not
        // just knobs and that is it".
        for id in SATURATORS {
            let Some(mut device) = registry::build(id, RATE, 512) else {
                panic!("{id} is not in the registry")
            };
            let curve = measure(device.as_mut(), RATE);
            assert!(
                !curve.is_empty(),
                "{id} declares a transfer curve and measuring it produced nothing"
            );
            assert_eq!(curve.len(), POINTS, "{id} drew a curve of the wrong length");
        }
    }

    #[test]
    fn the_curve_rises_with_its_input() {
        // ⛔ **The shape a transfer curve has to have.** ▶ Whatever a saturator
        // does, more in is not less out — a curve that fell somewhere would mean
        // the reading is off by a phase rather than that the device inverts.
        //
        // ⚠ A tolerance, because these devices have filtering and the probe is a
        // real signal rather than DC: a tiny dip is ripple, a large one is a
        // misaligned read.
        for id in SATURATORS {
            let Some(mut device) = registry::build(id, RATE, 512) else {
                continue;
            };
            let curve = measure(device.as_mut(), RATE);
            let mut worst = 0.0_f64;
            for pair in curve.windows(2) {
                let drop = pair[0].output - pair[1].output;
                worst = worst.max(drop);
            }
            assert!(
                worst < 0.25,
                "{id}'s transfer curve falls by {worst:.3} somewhere as its input rises"
            );
        }
    }

    #[test]
    fn the_input_axis_sweeps_the_whole_range() {
        // ⚠ A curve measured over a tenth of the range would be a straight line
        // whatever the device does, and every assertion above would pass on it.
        let Some(mut device) = registry::build("fold", RATE, 512) else {
            panic!("fold is not in the registry")
        };
        let curve = measure(device.as_mut(), RATE);
        let first = curve.first().expect("a curve").input;
        let last = curve.last().expect("a curve").input;
        assert!(
            first < -0.9,
            "the sweep starts at {first:.3} rather than near −1"
        );
        assert!(last > 0.9, "the sweep ends at {last:.3} rather than near 1");
    }

    #[test]
    fn a_device_that_does_not_change_the_signal_draws_nothing() {
        // ⛔⛔ **THE NEGATIVE CONTROL, AND THE RULE § 3.5 ASKS FOR.** ▶ A straight
        // line through the origin is not information. ⚠ Without this the gate
        // above passes on a `measure` that returns the input unchanged for every
        // device — which is exactly what a broken alignment produces.
        //
        // ⚠ An analyser is the honest case: it is in the roster, it processes
        // audio, and it changes none of it.
        let mut passed = 0_usize;
        for spec in registry::ALL {
            let Some(mut device) = registry::build(spec.type_id, RATE, 512) else {
                continue;
            };
            let curve = measure(device.as_mut(), RATE);
            if curve.is_empty() {
                passed += 1;
            }
        }
        assert!(
            passed > 0,
            "every device in the roster changed the signal, so an empty curve \
             cannot be distinguished from a measurement that never runs"
        );
    }

    #[test]
    fn a_nonsense_sample_rate_is_answered_rather_than_panicked_on() {
        let Some(mut device) = registry::build("fold", RATE, 512) else {
            panic!("fold is not in the registry")
        };
        assert!(measure(device.as_mut(), 0.0).is_empty());
        assert!(measure(device.as_mut(), -1.0).is_empty());
        assert!(measure(device.as_mut(), f64::NAN).is_empty());
    }
}
