//! Round-trip latency — **measured, and labelled when it is not.**
//!
//! ⛔ **The driver's claim is not the answer.** Every audio API on every
//! platform reports a buffer size, and on none of them is that the number a
//! producer needs. WASAPI shared mode adds the mixer's own buffering on top;
//! CoreAudio's safety offset is real and is not in the buffer size; ALSA reports
//! the period and says nothing about the hardware FIFO in front of it. The
//! number that matters is *how long from asking for a sample to hearing it and
//! getting it back*, and the only way to know that is to send one and time it.
//!
//! ⛔ **A readout that can lie will** (Build Philosophy §5). So this module has
//! no way to report a number without also reporting where it came from:
//! [`Latency`] carries a [`LatencySource`], and there is no constructor that
//! produces a measured-looking value out of a driver's claim. An interface that
//! could would be one refactor away from a settings panel that says "3.2 ms"
//! about a machine that is really doing forty.
//!
//! ⚠ **Measuring needs a physical loopback** — an output patched back to an
//! input — which no CI runner has and most users will not have set up. That is
//! why [`LatencySource::Estimated`] exists and why it is not a failure: the
//! honest answer on an unlooped machine is the estimate plus the word
//! "estimated", not a measurement nobody took.

use std::fmt;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Where a latency figure came from.
///
/// ⛔ It is part of every [`Latency`] rather than an optional annotation on the
/// side. A caller cannot render the number without having been handed this.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum LatencySource {
    /// A signal was sent through the hardware and timed on the way back.
    Measured,
    /// Derived from the buffer sizes the driver reports. ⚠ Always optimistic.
    Estimated,
}

/// A round-trip latency figure and its provenance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Latency {
    /// Output to input, in frames at [`Latency::sample_rate`].
    pub round_trip_frames: u32,
    /// The rate those frames are counted at.
    pub sample_rate: u32,
    /// Measured, or merely estimated.
    pub source: LatencySource,
}

impl Latency {
    /// The round trip in milliseconds.
    ///
    /// ⚠ `f64`, not `f32`. At 192 kHz a millisecond is 192 frames and the
    /// interesting differences are tenths of one — `f32` has about seven
    /// significant digits and this arithmetic eats three of them on the frame
    /// count alone.
    #[must_use]
    pub fn round_trip_ms(&self) -> f64 {
        if self.sample_rate == 0 {
            return 0.0;
        }
        f64::from(self.round_trip_frames) * 1000.0 / f64::from(self.sample_rate)
    }

    /// Is this a real measurement?
    #[must_use]
    pub fn is_measured(&self) -> bool {
        matches!(self.source, LatencySource::Measured)
    }
}

impl fmt::Display for Latency {
    /// ⛔ The provenance is in the string, always.
    ///
    /// A `Display` that printed only the number would be the exact hole this
    /// module is built to close: somebody would reach for it in a status line
    /// and the estimate would be indistinguishable from a measurement.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let word = match self.source {
            LatencySource::Measured => "measured",
            LatencySource::Estimated => "estimated",
        };
        write!(formatter, "{:.2} ms ({word})", self.round_trip_ms())
    }
}

/// The estimate a driver's own numbers support.
///
/// ⚠ Input buffer + output buffer, and nothing else — because nothing else is
/// knowable from here. It is a **floor**, not a guess at the truth: the real
/// figure is this plus whatever the OS mixer, the safety offset and the hardware
/// FIFO add, and every one of those is invisible to a portable API.
#[must_use]
pub fn estimate(input_frames: u32, output_frames: u32, sample_rate: u32) -> Latency {
    Latency {
        round_trip_frames: input_frames.saturating_add(output_frames),
        sample_rate,
        source: LatencySource::Estimated,
    }
}

/// How loud a sample has to be, relative to the noise floor, to be the impulse.
///
/// ⚠ **Relative, not absolute.** A fixed threshold is wrong at both ends: an
/// interface with its input gain low never crosses it and reports no latency at
/// all, and one with hot gain crosses it on the noise and reports zero. Eight
/// times the floor is far above any noise and far below any real impulse.
const TRIGGER_RATIO: f32 = 8.0;

/// The quietest floor worth dividing by — silence must not make everything a hit.
const FLOOR_MINIMUM: f32 = 1.0e-6;

/// Why a loopback measurement did not produce a number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeasureError {
    /// The capture was shorter than the window it had to be searched over.
    TooShort,
    /// Nothing in the capture stood far enough above the noise to be the signal.
    ///
    /// ⚠ The overwhelmingly common cause is **no loopback cable**, which is not
    /// a fault. It is the reason [`LatencySource::Estimated`] exists.
    NoSignal,
    /// The capture was not silent before the impulse should have arrived.
    ///
    /// ⛔ Something is already making noise on that input, so the first thing
    /// over the threshold is not necessarily ours. Reporting a number here would
    /// be timing somebody's guitar amp.
    NotSilent,
}

/// Finds the impulse in a loopback capture and reports how long it took.
///
/// `captured` is the input stream from the moment the impulse was written to the
/// output. The returned latency is the offset of the impulse within it.
///
/// ⛔ **The search starts after a silence check, not at sample zero.** An input
/// that is already carrying signal — a live microphone, a feedback loop, a badly
/// patched desk — has something over the threshold immediately, and a naive
/// first-crossing search reports a latency of nearly nothing on the noisiest
/// possible setup. [`MeasureError::NotSilent`] is that case, and it is a refusal
/// rather than a number.
///
/// ⚠ `guard_frames` is how much of the front of the capture must be quiet. It
/// cannot be the whole pre-impulse window, because that window is what we are
/// trying to find the length of.
///
/// # Errors
/// See [`MeasureError`]. Every one of them means "no measurement", and every one
/// of them is a reason to fall back to [`estimate`] rather than to fail.
pub fn measure_round_trip(
    captured: &[f32],
    sample_rate: u32,
    guard_frames: usize,
) -> Result<Latency, MeasureError> {
    if captured.len() <= guard_frames || sample_rate == 0 {
        return Err(MeasureError::TooShort);
    }

    // The noise floor, from the guard window at the front. ⚠ Peak rather than
    // RMS: what matters is whether anything *already* crosses the threshold, and
    // an RMS floor is dragged down by the silence around a click.
    let mut floor = FLOOR_MINIMUM;
    for sample in &captured[..guard_frames] {
        let magnitude = sample.abs();
        if magnitude > floor {
            floor = magnitude;
        }
    }

    // ⛔ If the "silence" before the impulse is already loud, there is nothing
    // to measure against. Half the trigger ratio: anything within a factor of
    // four of the trigger is close enough to fire on noise.
    if floor > 0.05 {
        return Err(MeasureError::NotSilent);
    }

    let trigger = floor * TRIGGER_RATIO;
    for (offset, sample) in captured.iter().enumerate().skip(guard_frames) {
        if sample.abs() >= trigger {
            return Ok(Latency {
                // ⚠ `try_from`, not `as`. A capture longer than 4 G frames is
                // absurd — it is thirteen hours at 96 kHz — but `as` would
                // silently wrap it into a plausible small number, which is the
                // one failure mode this module exists to prevent.
                round_trip_frames: u32::try_from(offset).map_err(|_| MeasureError::TooShort)?,
                sample_rate,
                source: LatencySource::Measured,
            });
        }
    }

    Err(MeasureError::NoSignal)
}

/// The figure to report for a device: the measurement if there is one, the
/// estimate if there is not.
///
/// ⛔ **This is the only function the rest of the application calls**, and that
/// is the whole point of it. Given both numbers it always prefers the measured
/// one — so "report the measured round-trip latency, not the driver's claim" is
/// a property of the code path rather than a rule somebody has to follow at each
/// call site.
#[must_use]
pub fn report(measured: Option<Latency>, fallback: Latency) -> Latency {
    match measured {
        Some(latency) if latency.is_measured() => latency,
        // ⚠ A `Some` that is not actually measured falls through to the
        // fallback rather than being passed on. There is no legitimate caller
        // for that, and silently trusting it is how an estimate would get
        // laundered into a measurement.
        _ => fallback,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A capture: `silence` frames of quiet, then an impulse, then decay.
    fn capture(silence: usize, noise: f32) -> Vec<f32> {
        let mut samples = vec![0.0_f32; silence + 64];
        for (index, sample) in samples.iter_mut().enumerate() {
            // A tiny alternating noise floor, so the floor is not exactly zero.
            *sample = if index % 2 == 0 { noise } else { -noise };
        }
        samples[silence] = 0.9;
        samples
    }

    #[test]
    fn milliseconds_are_frames_over_the_rate() {
        let latency = Latency {
            round_trip_frames: 480,
            sample_rate: 48_000,
            source: LatencySource::Measured,
        };
        assert!((latency.round_trip_ms() - 10.0).abs() < f64::EPSILON);
    }

    #[test]
    fn a_zero_sample_rate_is_zero_rather_than_a_division_by_zero() {
        let latency = Latency {
            round_trip_frames: 480,
            sample_rate: 0,
            source: LatencySource::Estimated,
        };
        assert!((latency.round_trip_ms() - 0.0).abs() < f64::EPSILON);
    }

    #[test]
    fn finds_the_impulse_where_it_was_put() {
        let samples = capture(512, 0.0005);
        let measured = measure_round_trip(&samples, 48_000, 64).expect("the impulse is there");
        assert_eq!(measured.round_trip_frames, 512);
        assert_eq!(measured.source, LatencySource::Measured);
    }

    /// ⛔ THE assertion the roadmap asks for, in the shape it asks for it:
    /// *"assert in a test that the reported number matches measurement within
    /// 1 ms"*.
    ///
    /// ⚠ It is written against a **driver claim that is wrong**, deliberately.
    /// A version of this test that passed the same number in as both the
    /// measurement and the estimate would pass whichever one `report` chose, and
    /// would be exactly the un-failable gate TRAP 15 is about.
    #[test]
    fn the_reported_number_is_the_measured_one_within_a_millisecond() {
        let sample_rate = 48_000;
        let samples = capture(512, 0.0005);
        let measured = measure_round_trip(&samples, sample_rate, 64).expect("the impulse is there");

        // What the driver would have claimed: two 128-frame buffers, or 5.3 ms.
        // The truth is 512 frames, or 10.67 ms — twice that, which is an
        // ordinary WASAPI shared-mode result rather than a pathological one.
        let claimed = estimate(128, 128, sample_rate);
        assert!(
            (claimed.round_trip_ms() - measured.round_trip_ms()).abs() > 1.0,
            "the fixture is broken: the claim and the measurement agree, so this \
             test cannot tell which one was reported"
        );

        let reported = report(Some(measured), claimed);
        assert!(
            (reported.round_trip_ms() - measured.round_trip_ms()).abs() <= 1.0,
            "reported {reported}, measured {measured}"
        );
        assert!(reported.is_measured());
    }

    #[test]
    fn falls_back_to_the_estimate_when_there_is_no_loopback() {
        let sample_rate = 48_000;
        // Silence all the way: no cable, which is the ordinary case.
        let silent = vec![0.0_f32; 4096];
        let measured = measure_round_trip(&silent, sample_rate, 64);
        assert_eq!(measured, Err(MeasureError::NoSignal));

        let reported = report(None, estimate(128, 128, sample_rate));
        assert!(!reported.is_measured());
        assert_eq!(reported.round_trip_frames, 256);
    }

    #[test]
    fn refuses_to_time_an_input_that_is_already_making_noise() {
        // ⛔ A live microphone in front of the speakers. The first sample is
        // already over any threshold, and the naive answer is "0.02 ms" — the
        // best latency figure this application could ever print, on the worst
        // possible setup.
        let mut samples = capture(512, 0.0005);
        for sample in samples.iter_mut().take(64) {
            *sample = 0.4;
        }
        assert_eq!(
            measure_round_trip(&samples, 48_000, 64),
            Err(MeasureError::NotSilent)
        );
    }

    #[test]
    fn refuses_a_capture_shorter_than_its_own_guard_window() {
        assert_eq!(
            measure_round_trip(&[0.0; 16], 48_000, 64),
            Err(MeasureError::TooShort)
        );
    }

    #[test]
    fn an_estimate_cannot_be_laundered_into_a_measurement() {
        // ⛔ `report` is the only path to a displayed number, so this is the
        // place the rule is enforceable. Handing it a `Some` that is really an
        // estimate must not promote it.
        let sneaky = estimate(64, 64, 48_000);
        let fallback = estimate(128, 128, 48_000);
        let reported = report(Some(sneaky), fallback);
        assert_eq!(reported, fallback);
        assert!(!reported.is_measured());
    }

    #[test]
    fn says_where_the_number_came_from_when_it_is_printed() {
        let measured = Latency {
            round_trip_frames: 512,
            sample_rate: 48_000,
            source: LatencySource::Measured,
        };
        assert!(format!("{measured}").contains("measured"));
        assert!(format!("{}", estimate(128, 128, 48_000)).contains("estimated"));
    }
}
