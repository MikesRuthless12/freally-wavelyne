//! ⛔⛔ **A DEVICE'S TRANSFER CURVE, MEASURED BY RUNNING IT** — TASK-B2.
//!
//! ▶ Owner instruction, 2026-09-15, with an Ableton EQ Eight screenshot: the
//! device cards want *"the spectral stuff, etc. shown on the UI cards, not just
//! the knobs and that is it"*, and *"an actual UI for the UI cards, not just
//! knobs only"*.
//!
//! # ⛔ EIGHT DEVICES DECLARED THIS PICTURE AND DREW NOTHING
//!
//! `clipper`, `tube_saturator`, `tape`, `drive`, `wavefolder`, `amp_head`, `lo_fi` and `saturator` all
//! carry `Visual::TransferCurve`, and `DeviceFace` answered `null` for every one
//! of them. ⚠ **That was correct**, and its comment said so: a transfer curve
//! needs a measurement the build did not take, and *"drawing a plausible shape
//! from the controls would be a picture of the panel rather than of the
//! sound"* — [[lesson-a-face-is-declared-not-drawn]], and § 3.5.
//!
//! ▶ **So this takes the measurement.** The declaration was already right; only
//! the tap was missing.
//!
//! ⚠ **Seven since TASK-387.** `amp_head` and the Wavelyne Guitar Amp (`amp`) declared it
//! too, and measured here each drew a line a twentieth of its input's height —
//! the probe sits under their high-passes, and their filters' phase makes the
//! reading a loop. They draw their tone (`Visual::EqCurve`) instead; a curve
//! that does not span a quarter of its input fails `the_curve_rises_with_its_
//! input`.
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

/// ⛔ **The host's period, in seconds** — 480 frames at 48 kHz, 441 at 44.1.
///
/// ⚠ **The probe is handed over in blocks of this, and never as one.** See
/// [`measure`]: a device is sized for the blocks the engine hands it, and a
/// curve drawn from a block it was never sized for is a picture of a code
/// path the product does not run.
const HOST_PERIOD_S: f64 = 0.01;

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
/// ⚠ **`device` is left reset, and prepared for the host's period** rather
/// than the block size its caller built it with — because a device that has
/// just been swept is not a device at rest, and the panel asks it other
/// questions afterwards. Those questions (its resting reduction, correlation)
/// do not depend on the block size.
#[must_use]
pub fn measure(device: &mut dyn StockDevice, sample_rate: f64) -> Vec<TransferPoint> {
    if !(sample_rate.is_finite() && sample_rate > 0.0) {
        return Vec::new();
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let cycle = (sample_rate / PROBE_HZ).round().max(4.0) as usize;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let period = (sample_rate * HOST_PERIOD_S).round().max(1.0) as usize;

    // ⛔⛔ **THE PROBE GOES THROUGH IN HOST PERIODS, TO A DEVICE SIZED FOR THEM,
    // AT THE CONTROLS IT WAS HANDED.**
    //
    // ▶ **The bug this was.** The whole probe — six cycles, 5 760 frames at
    // 48 kHz — went through `process` as ONE block, to a device the panel had
    // built for blocks of 512. Every saturator sizes its scratch and its
    // oversampler from that number: `Wavelyne Clipper`, `Wavelyne Tube Saturator`, `Wavelyne Drive` and `Wavelyne Wavefolder` fell
    // back to running unoversampled and applied Output and Mix to the first
    // 512 frames only; `Wavelyne Tape`, `Wavelyne Amp Head` and `Wavelyne Saturator` passed everything after
    // frame 512 through untouched. The curve is read from frame 4 560 on — so
    // seven of the eight cards drew a code path the product never runs, or the
    // bare probe, rather than the sound. ⚠ And a control the panel had just
    // set was read mid-glide from its default.
    //
    // ▶ So: `prepare` sizes the device for the host's period and puts its
    // smoothers where the controls are, `settle` does the same for the ones
    // `prepare` leaves gliding (CRD16), and the probe is handed over one period
    // at a time — exactly the blocks the engine hands it, at the setting a
    // producer hears once the knob has stopped moving.
    device.prepare(sample_rate, period);
    device.settle();
    device.reset();
    let latency = device.latency_samples() as usize;
    // ⚠ Settle, then one cycle to read, then the device's own latency — which
    // pushes the part being read that much further into the buffer.
    let frames = cycle * (SETTLE_CYCLES + 1) + latency + cycle;

    let input: Vec<f64> = (0..frames)
        .map(|frame| {
            #[allow(clippy::cast_precision_loss)]
            let phase = frame as f64 / cycle as f64;
            (phase * std::f64::consts::TAU).sin()
        })
        .collect();
    // ⚠ The left lane of what came out. Both lanes carry the same probe, and a
    // transfer curve is one line.
    let mut samples: Vec<f64> = Vec::with_capacity(frames);
    let mut chunk = vec![0.0_f64; period * CHANNELS];
    for piece in input.chunks(period) {
        let length = piece.len();
        for lane in 0..CHANNELS {
            chunk[lane * length..(lane + 1) * length].copy_from_slice(piece);
        }
        let context = Context {
            sample_rate,
            ..Context::default()
        };
        device.process(&mut Block::split(&mut chunk[..length * CHANNELS], context));
        samples.extend_from_slice(&chunk[..length]);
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

    /// ⛔ The devices that declare `Visual::TransferCurve`. ⚠ Seven since
    /// TASK-387: `amp_head` and the Wavelyne Guitar Amp (`amp`, TASK-379) draw their
    /// tone instead — measured here, each drew a line a twentieth of its
    /// input's height (`the_curve_rises_with_its_input`).
    const SATURATORS: [&str; 7] = [
        "clipper",
        "tube_saturator",
        "tape",
        "drive",
        "wavefolder",
        "lo_fi",
        "saturator",
    ];

    #[test]
    fn every_device_that_declares_a_transfer_curve_now_draws_one() {
        // ⛔⛔ **THE WHOLE POINT.** ▶ Eight cards declared this picture and drew
        // nothing, which is what the owner was looking at when they said "not
        // just knobs and that is it".
        // ⚠ And the list is the roster's, so a card that comes or goes is
        // held here the day it does.
        let declared: Vec<&str> = registry::ALL
            .iter()
            .filter(|spec| spec.face.visual == crate::face::Visual::TransferCurve)
            .map(|spec| spec.type_id)
            .collect();
        assert_eq!(declared, SATURATORS, "the transfer-curve cards moved");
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

    /// ⚠ `Wavelyne Wavefolder`'s Folds and Drive, by index — see `WAVEFOLDER_PARAMS`.
    const FOLD_FOLDS: usize = 0;
    /// See [`FOLD_FOLDS`].
    const FOLD_DRIVE: usize = 1;

    #[test]
    fn the_curve_rises_with_its_input() {
        // ⛔ **The shape a transfer curve has to have.** ▶ Whatever a saturator
        // does, more in is not less out — a curve that fell somewhere would mean
        // the reading is off by a phase rather than that the device inverts.
        //
        // ⚠ A tolerance, because these devices have filtering and the probe is a
        // real signal rather than DC: a tiny dip is ripple, a large one is a
        // misaligned read.
        //
        // ⛔ **Except a wavefolder that is folding, whose curve falls by
        // definition** — see `a_wavefolder_draws_the_folds_it_makes`. ▶ This
        // test used to hold `fold` at its defaults (+6 dB into two folds), where
        // the law itself falls by about 0.245 between two of the 65 points: it
        // passed under 0.25 by the spacing of the points, while `measure` read
        // an unoversampled path the product never runs. With the product's own
        // path measured it read 0.321 on one day's `drive.rs` and 0.245 on the
        // next. So `fold` is held here where it does NOT fold — one stage, −3 dB
        // in, so the sine's peak stays inside the linear segment — and the
        // assertion is unchanged for all eight.
        //
        // ⛔⛔ **R2-4 (TASK-387) TIGHTENED THIS, ON PURPOSE.** ▶ The Wavelyne Guitar Amp
        // drew a flat line and passed: its curve was measured with a 50 Hz
        // probe, under its 90/150 Hz high-pass and its cabinet's, so its
        // output spanned 0.06 of an input that spans 2 — and a fall of 0.25
        // was five times everything it did. ⚠ So a curve must also SPAN: at
        // least a quarter of what went in, or it is a line that says nothing
        // of the device whatever its slope. And the devices are every one that
        // declares the picture, read from the roster, so a new one is held
        // the day it arrives. ▶ Tightened, it found a second: `amp_head`
        // spanned 0.09, FALLING (three inverting triodes). Both draw their
        // tone now (`Visual::EqCurve`).
        let mut held = 0_usize;
        for spec in registry::ALL
            .iter()
            .filter(|spec| spec.face.visual == crate::face::Visual::TransferCurve)
        {
            let id = spec.type_id;
            let Some(mut device) = registry::build(id, RATE, 512) else {
                continue;
            };
            if id == "wavefolder" {
                device.set_param(FOLD_FOLDS, 1.0);
                device.set_param(FOLD_DRIVE, -3.0);
            }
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
            let (low, high) = curve
                .iter()
                .fold((f64::MAX, f64::MIN), |(low, high), point| {
                    (low.min(point.output), high.max(point.output))
                });
            let went_in = curve.last().map_or(0.0, |point| point.input)
                - curve.first().map_or(0.0, |point| point.input);
            assert!(
                high - low >= 0.25 * went_in,
                "{id}'s transfer curve spans {:.3} of an input spanning {went_in:.3}: a line \
                 that flat draws nothing the device does",
                high - low
            );
            held += 1;
        }
        assert_eq!(
            held,
            SATURATORS.len(),
            "only {held} transfer curves were held"
        );
    }

    #[test]
    fn a_wavefolder_draws_the_folds_it_makes() {
        // ⛔ **The other half of the gate above.** ▶ At its defaults `Wavelyne Wavefolder`
        // drives +6 dB into two folds, and the curve a producer should see
        // turns back on itself where the signal folds. ⚠ A card that drew a
        // plain rising line here would be a measurement reading the wrong
        // samples, or a device that stopped folding.
        //
        // ▶ Counted as reversals of more than 0.3 from the running extreme, so
        // ripple is not a fold.
        let Some(mut device) = registry::build("wavefolder", RATE, 512) else {
            panic!("fold is not in the registry")
        };
        let curve = measure(device.as_mut(), RATE);
        assert_eq!(curve.len(), POINTS, "fold drew no curve");
        let mut turns = 0_usize;
        let mut rising: Option<bool> = None;
        let mut extreme = curve[0].output;
        for point in &curve[1..] {
            let now = point.output;
            match rising {
                None if (now - extreme).abs() > 0.3 => {
                    rising = Some(now > extreme);
                    extreme = now;
                }
                None => {}
                Some(true) if now > extreme => extreme = now,
                Some(false) if now < extreme => extreme = now,
                Some(up) if (now - extreme).abs() > 0.3 => {
                    turns += 1;
                    rising = Some(!up);
                    extreme = now;
                }
                Some(_) => {}
            }
        }
        assert!(
            turns >= 2,
            "fold at its defaults drew {turns} folds — a wavefolder's curve turns back"
        );
    }

    #[test]
    fn the_input_axis_sweeps_the_whole_range() {
        // ⚠ A curve measured over a tenth of the range would be a straight line
        // whatever the device does, and every assertion above would pass on it.
        let Some(mut device) = registry::build("wavefolder", RATE, 512) else {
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

    /// ⛔ **What the device does in the product**, rendered the way the engine
    /// renders it: built for the host's own period, its controls where the
    /// producer put them, and the probe handed over one host period at a time.
    ///
    /// ⚠ `prepare` after `set_param` is what puts a device's smoothed controls
    /// where the controls ARE (CRD16) — the steady state a producer hears once
    /// a knob has stopped moving, which is what a card is a picture of.
    fn heard(id: &str, moved: &[(usize, f64)], rate: f64) -> (Vec<f64>, Vec<f64>, usize) {
        let period = (rate * HOST_PERIOD_S).round() as usize;
        let mut device = registry::build(id, rate, period).expect("in the registry");
        for (index, value) in moved {
            device.set_param(*index, *value);
        }
        device.prepare(rate, period);
        device.settle();
        device.reset();
        let latency = device.latency_samples() as usize;
        let cycle = (rate / PROBE_HZ).round() as usize;
        let frames = cycle * (SETTLE_CYCLES + 2) + latency;
        let input: Vec<f64> = (0..frames)
            .map(|frame| (frame as f64 / cycle as f64 * std::f64::consts::TAU).sin())
            .collect();
        let mut output = Vec::with_capacity(frames);
        let mut chunk = vec![0.0; period * CHANNELS];
        for piece in input.chunks(period) {
            let length = piece.len();
            for lane in 0..CHANNELS {
                chunk[lane * length..(lane + 1) * length].copy_from_slice(piece);
            }
            let context = Context {
                sample_rate: rate,
                ..Context::default()
            };
            device.process(&mut Block::split(&mut chunk[..length * CHANNELS], context));
            output.extend_from_slice(&chunk[..length]);
        }
        (input, output, latency)
    }

    #[test]
    fn the_curve_is_what_the_device_does_at_the_hosts_own_period() {
        // ⛔⛔ **THE BUG THIS FILE HAD.** ▶ `measure` sent the whole probe —
        // six cycles, 5 760 frames at 48 kHz — through `process` as ONE block,
        // to a device the panel built for blocks of 512. Every saturator sizes
        // its scratch and its oversampler from that 512: the drive family ran
        // the rest unoversampled and skipped its Output and Mix; `Wavelyne Tape`,
        // `Wavelyne Amp Head` and `Wavelyne Saturator` let everything past frame 512 through untouched
        // — and the curve is read from frame 4 560 on. ⚠ And a control the
        // panel had just set was read mid-glide from its default.
        //
        // ▶ So the card is compared with what the device actually does in the
        // product: the host's own period (480 at 48 kHz, 441 at 44.1, 960 at
        // 96 — never a power of two), at the producer's settings.
        for rate in [48_000.0, 44_100.0, 96_000.0] {
            for id in SATURATORS {
                let spec = registry::find(id).expect("in the registry");
                // ⚠ The first control three quarters of the way up — the
                // drive, input or gain for six of them, Fold's fold count and
                // Wear's medium for the other two — set the way the panel sets
                // it: after the build, with nothing settling it.
                let moved = [(0, spec.params[0].from_travel(0.75))];
                for settings in [&[][..], &moved[..]] {
                    let mut device = registry::build(id, rate, 512).expect("in the registry");
                    for (index, value) in settings {
                        device.set_param(*index, *value);
                    }
                    let curve = measure(device.as_mut(), rate);
                    let (input, output, latency) = heard(id, settings, rate);
                    assert_eq!(curve.len(), POINTS, "{id} at {rate} Hz drew no curve");
                    let cycle = (rate / PROBE_HZ).round() as usize;
                    let start = cycle * SETTLE_CYCLES + (cycle * 3) / 4;
                    let half = cycle / 2;
                    let mut worst = 0.0_f64;
                    for (step, point) in curve.iter().enumerate() {
                        let at = start + (step * half) / POINTS;
                        assert_eq!(
                            point.input, input[at],
                            "{id} read the probe at the wrong place"
                        );
                        worst = worst.max((point.output - output[at + latency]).abs());
                    }
                    assert!(
                        worst < 1e-9,
                        "{id} at {rate} Hz (settings {settings:?}): the card's curve is {worst:.6} \
                         away from what the device does in the product"
                    );
                }
            }
        }
    }

    #[test]
    fn a_nonsense_sample_rate_is_answered_rather_than_panicked_on() {
        let Some(mut device) = registry::build("wavefolder", RATE, 512) else {
            panic!("fold is not in the registry")
        };
        assert!(measure(device.as_mut(), 0.0).is_empty());
        assert!(measure(device.as_mut(), -1.0).is_empty());
        assert!(measure(device.as_mut(), f64::NAN).is_empty());
    }
}
