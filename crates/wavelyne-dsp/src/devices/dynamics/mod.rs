//! The dynamics devices: `Wavelyne Compressor`, `Wavelyne Bus Compressor`, `Wavelyne Gate`, `Wavelyne Limiter`, `Wavelyne Transient Shaper`, `Wavelyne De-Esser`.
//!
//! ⛔ **One gain computer, six devices.** [`gain_reduction_db`] is the static
//! transfer curve — threshold, ratio, soft knee — and every one of these calls
//! it. Six independently written knees is six devices that disagree about what
//! "4:1 at −18 with a 6 dB knee" means, which a producer discovers by A/B-ing
//! two of them and finding the meters do not match.
//!
//! ⚠ **The knee is quadratic and it is the standard one.** Below the knee,
//! nothing; above it, the full ratio; across it, a parabola that meets both
//! with a continuous slope. A linear knee has a corner in its *derivative*,
//! which is audible on a sine sweep as a click at the threshold.
//!
//! ## ⛔ ONE DETECTOR, BOTH CHANNELS — and that is the correct answer
//!
//! ▶ **A dynamics device is the one family that must NOT have per-channel
//! state in its detector.** Two independent compressors on a stereo pair move
//! the image every time one side is louder than the other: a snare hard left
//! pulls the whole mix left as it ducks only that channel. Every hardware
//! stereo compressor ever built links them, and every software one offers
//! linking as the default.
//!
//! ⛔ So the detector, the follower, the sidechain filter and the resulting
//! gain are **shared**, fed by the louder of the two channels, and the same
//! gain is applied to both. What IS per channel is only the audio path — the
//! look-ahead delay and the dry path, which are memory rather than measurement.
//! `the_gain_is_linked_across_the_pair` is the gate.

mod bus_compressor;
mod compressor;
mod de_esser;
mod gate;
mod limiter;
#[cfg(test)]
mod test_util;
mod transient_shaper;

pub(crate) use bus_compressor::BusCompressor;
pub(crate) use compressor::Compressor;
pub(crate) use de_esser::DeEsser;
pub(crate) use gate::Gate;
// ⛔ TASK-627: the one gate engine, which `Wavelyne Smart Gate` runs on too.
pub(crate) use gate::{key_sample, GateLane, GateLaw, GateSettings, GateStyle, KeyFilter};
#[cfg(test)]
pub(crate) use test_util::decaying_tone;
#[cfg(test)]
pub(crate) use gate::{expansion_db, SLOPES as GATE_SLOPE_NAMES, STYLES as GATE_STYLE_NAMES};
pub(crate) use limiter::Limiter;
pub(crate) use transient_shaper::TransientShaper;

use crate::device::CHANNELS;
use crate::filter::{Band, Svf};

/// ⛔ **The static transfer curve** — how many decibels come off at this level.
///
/// Answers a **negative** number, or zero when nothing is being done. ⚠ The
/// sign convention is worth stating because half the bugs in dynamics code are
/// it: gain reduction here is what gets *added* to the signal in decibels.
#[must_use]
pub fn gain_reduction_db(level_db: f64, threshold_db: f64, ratio: f64, knee_db: f64) -> f64 {
    let ratio = ratio.max(1.0);
    let over = level_db - threshold_db;
    let half_knee = knee_db.max(0.0) * 0.5;
    if over <= -half_knee {
        0.0
    } else if over >= half_knee || knee_db <= 0.0 {
        over * (1.0 / ratio - 1.0)
    } else {
        // The parabola that meets the two straight parts with a continuous
        // slope. ⚠ A linear blend has a corner in its derivative, which is a
        // click at the threshold on a sweep.
        let inside = over + half_knee;
        (1.0 / ratio - 1.0) * inside * inside / (2.0 * knee_db.max(1e-9))
    }
}

/// The sidechain a dynamics device listens through.
///
/// ⛔⛔ **CRD9 — THE FILTERS RUN ON EACH CHANNEL'S SIGNAL, AND ONLY THEN IS
/// ANYTHING RECTIFIED.**
///
/// ▶ It used to be handed `max(|L|, |R|)` and filter THAT. A rectified sine is
/// a DC level of 0.637 of its peak with a ripple on top, and a high-pass — even
/// at 20 Hz — takes the DC away, so what reached the detector was the ripple:
/// every threshold in `Wavelyne Compressor`, `Wavelyne Bus Compressor`, `Wavelyne Gate` and `Wavelyne Transient Shaper` sat several decibels
/// away from where the panel said (−5.7 dB of reduction measured as −1.9), and
/// `Wavelyne Gate`'s Listen played the rectified ripple — an octave up — instead of
/// the band. The filters are therefore per channel (state is per channel;
/// the DETECTOR stays linked — see the module note) and the link is taken
/// after them, which is where a stereo compressor's link is.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Sidechain {
    /// The high-pass, so a kick does not duck the whole mix — per channel.
    high_pass: [Svf; CHANNELS],
    /// The low-pass, for a gate that should not open on cymbals — per
    /// channel.
    low_pass: [Svf; CHANNELS],
    /// Whether the low-pass is doing anything.
    low_pass_active: bool,
}

impl Sidechain {
    /// Point the filters somewhere.
    pub(super) fn set(&mut self, high_hz: f64, low_hz: Option<f64>, sample_rate: f64) {
        let high =
            Band::high_pass(high_hz, core::f64::consts::FRAC_1_SQRT_2).coefficients(sample_rate);
        for filter in &mut self.high_pass {
            filter.set_coefficients(high);
        }
        // ⚠ A low-pass at the top of the range is bypassed rather than run: at
        // 20 kHz it is a fraction of a decibel of tilt, and a detector is the
        // one place a fraction of a decibel changes when a gate opens.
        self.low_pass_active = low_hz.is_some_and(|hz| hz < sample_rate * 0.45);
        if let Some(hz) = low_hz {
            let low =
                Band::low_pass(hz, core::f64::consts::FRAC_1_SQRT_2).coefficients(sample_rate);
            for filter in &mut self.low_pass {
                filter.set_coefficients(low);
            }
        }
    }

    /// Empty every filter.
    pub(super) fn reset(&mut self) {
        for filter in self.high_pass.iter_mut().chain(self.low_pass.iter_mut()) {
            filter.reset();
        }
    }

    /// ⛔ **The band each channel's detector hears — signed, not rectified.**
    /// `Wavelyne Gate`'s Listen plays exactly this.
    pub(super) fn filter(&mut self, inputs: [f64; CHANNELS]) -> [f64; CHANNELS] {
        let mut out = [0.0_f64; CHANNELS];
        for (channel, input) in inputs.into_iter().enumerate() {
            let high = self.high_pass[channel].process(input);
            out[channel] = if self.low_pass_active {
                self.low_pass[channel].process(high)
            } else {
                high
            };
        }
        out
    }

    /// ⛔ **One sample of what the linked detector hears**: each channel
    /// filtered, THEN rectified, and the louder of the two — see the type's
    /// note.
    pub(super) fn sense(&mut self, inputs: [f64; CHANNELS]) -> f64 {
        let [left, right] = self.filter(inputs);
        left.abs().max(right.abs())
    }
}

/// The longest look-ahead any dynamics device in this module offers, in
/// milliseconds. ⚠ The reservation is made from this, once, at `prepare`.
const MAX_LOOKAHEAD_MS: f64 = 10.0;

/// How many samples `ms` is at `sample_rate`.
fn ms_to_samples(ms: f64, sample_rate: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let samples = (ms.max(0.0) * sample_rate / 1_000.0).round() as usize;
    samples
}

#[cfg(test)]
mod tests {
    use super::test_util::steady_gain_db;
    use super::*;
    use crate::device::StockDevice;
    use crate::registry;
    use crate::testing::{measure_latency, silence_in_silence_out, GATE_RATE};

    #[test]
    fn the_index_constants_name_the_controls_the_registry_has() {
        let check = |type_id: &str, ids: &[&str]| {
            let spec = registry::find(type_id).expect("in the roster");
            assert_eq!(spec.params.len(), ids.len(), "{type_id}");
            for (index, id) in ids.iter().enumerate() {
                assert_eq!(spec.params[index].id, *id, "{type_id} at {index}");
            }
        };
        check(
            "compressor",
            &[
                "threshold",
                "ratio",
                "attack",
                "release",
                "knee",
                "cell",
                "topology",
                "sense",
                "sidechain_hpf",
                "lookahead",
                "mix",
                "makeup",
            ],
        );
        assert_eq!(compressor::THRESHOLD, 0);
        assert_eq!(compressor::MAKEUP, 11);
        check(
            "bus_compressor",
            &[
                "threshold",
                "ratio",
                "attack",
                "release",
                "knee",
                "sidechain_hpf",
                "range",
                "mix",
                "makeup",
            ],
        );
        assert_eq!(bus_compressor::MAKEUP, 8);
        check(
            "gate",
            &[
                "threshold",
                "hysteresis",
                "ratio_down",
                "ratio_up",
                "attack",
                "hold",
                "release",
                "floor",
                "lookahead",
                "sidechain_hpf",
                "sidechain_lpf",
                "listen",
                "mix",
                // ⛔ TASK-627, appended.
                "style",
                "knee",
                "trigger",
                "stereo_link",
                "channel_mode",
                "sidechain_slope",
                "wet_level",
                "dry_level",
                "note_trigger",
                "oversampling",
            ],
        );
        assert_eq!(gate::MIX, 12);
        assert_eq!(gate::OVERSAMPLING, 22);
        check(
            "limiter",
            &[
                "ceiling",
                "gain",
                "release",
                "lookahead",
                "character",
                "oversample",
                "delta",
            ],
        );
        assert_eq!(limiter::DELTA, 6);
        check(
            "transient_shaper",
            &[
                "attack",
                "sustain",
                "fast_time",
                "slow_time",
                "detect",
                "sidechain_hpf",
                "clip_guard",
                "mix",
                "output",
                // ⛔ TASK-630, appended.
                "mode",
                "attack_shape",
                "attack_time",
                "sustain_shape",
                "sustain_time",
                "attack_sensitivity",
                "sustain_sensitivity",
                "guard_mode",
                "auto_pad",
                "bands",
                "crossover_1",
                "crossover_2",
                "crossover_3",
                "band1_attack",
                "band2_attack",
                "band3_attack",
                "band4_attack",
                "band1_sensitivity",
                "band2_sensitivity",
                "band3_sensitivity",
                "band4_sensitivity",
                "band1_active",
                "band2_active",
                "band3_active",
                "band4_active",
                "precision",
                "recovery_tilt",
                "window_size",
                "update_rate",
                "detect_low_cut",
                "detect_high_cut",
                "detector_tilt",
                "channel_mode",
                "stereo_link",
                "stereo_lean",
                "delta",
            ],
        );
        assert_eq!(transient_shaper::OUTPUT, 8);
        assert_eq!(transient_shaper::DELTA, 44);
        check(
            "de_esser",
            &[
                "threshold",
                "range",
                "frequency",
                "width",
                "mode",
                "shape_sense",
                "attack",
                "release",
                "listen",
                "mix",
            ],
        );
        assert_eq!(de_esser::MIX, 9);
    }

    #[test]
    fn the_gain_computer_is_flat_below_the_knee_and_the_ratio_above_it() {
        // ⛔ The curve six devices share. −18 threshold, 4:1, no knee: 12 dB
        // over becomes 3 dB over, so 9 dB comes off.
        assert!((gain_reduction_db(-30.0, -18.0, 4.0, 0.0) - 0.0).abs() < 1e-12);
        assert!((gain_reduction_db(-6.0, -18.0, 4.0, 0.0) - -9.0).abs() < 1e-12);
        assert!((gain_reduction_db(-18.0, -18.0, 4.0, 0.0) - 0.0).abs() < 1e-12);
    }

    #[test]
    fn the_knee_is_continuous_in_its_slope() {
        // ⚠ A linear knee has a corner in its derivative, which is a click at
        // the threshold on a sweep. Differencing the curve finds it.
        let knee = 12.0;
        let derivative = |db: f64| {
            let h = 1e-4;
            (gain_reduction_db(db + h, -18.0, 4.0, knee)
                - gain_reduction_db(db - h, -18.0, 4.0, knee))
                / (2.0 * h)
        };
        let mut previous = derivative(-40.0);
        let mut db = -40.0;
        while db < 0.0 {
            let current = derivative(db);
            assert!(
                (current - previous).abs() < 0.02,
                "the slope jumped by {} at {db}",
                (current - previous).abs()
            );
            previous = current;
            db += 0.05;
        }
    }

    #[test]
    fn every_dynamics_device_declares_the_latency_it_measures() {
        for type_id in [
            "compressor",
            "bus_compressor",
            "gate",
            "limiter",
            "transient_shaper",
            "de_esser",
        ] {
            let mut device = registry::build(type_id, GATE_RATE, 512).expect("built");
            let declared = device.latency_samples() as usize;
            let measured = measure_latency(device.as_mut(), 8_192);
            assert_eq!(
                Some(declared),
                measured,
                "{type_id} declared {declared} and measured {measured:?}"
            );
        }
    }

    #[test]
    fn a_compressor_threshold_means_the_level_of_the_signal() {
        // ⛔⛔ **CRD9 — THE SIDECHAIN HIGH-PASS RAN AFTER THE RECTIFIER.**
        //
        // ▶ `|sin|` is a DC level of 0.637 of the peak with ripple on top, and
        // a high-pass — even at 20 Hz — takes the DC away. What reached the
        // detector was the ripple alone, 0.36 of the peak: every threshold in
        // `Wavelyne Compressor`, `Wavelyne Bus Compressor`, `Wavelyne Gate`, `Wavelyne Transient Shaper` and `Wavelyne Smart Gate` sat almost nine decibels
        // below where the panel said. The filter belongs on each channel's
        // signal, before anything is rectified.
        //
        // ⚠ A −6 dBFS tone against a −12 dB threshold at 20:1, peak sensing,
        // no knee: six decibels over, so a little under six come off.
        let spec = registry::find("compressor").expect("in the roster");
        let mut device = Compressor::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(compressor::THRESHOLD, -12.0);
        device.set_param(compressor::RATIO, 20.0);
        device.set_param(compressor::KNEE, 0.0);
        device.set_param(compressor::ATTACK, 0.1);
        device.set_param(compressor::RELEASE, 200.0);
        device.set_param(compressor::SENSE, 0.0);
        let measured = steady_gain_db(&mut device, -6.0);
        let expected = gain_reduction_db(-6.0, -12.0, 20.0, 0.0);
        assert!(
            (measured - expected).abs() < 1.0,
            "a tone 6 dB over the threshold came off by {measured:.2} dB, expected {expected:.2}"
        );

        let spec = registry::find("bus_compressor").expect("in the roster");
        let mut device = BusCompressor::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(bus_compressor::THRESHOLD, -30.0);
        device.set_param(bus_compressor::RATIO, 2.0); // 10:1
        device.set_param(bus_compressor::KNEE, 0.0);
        device.set_param(bus_compressor::RANGE, 40.0);
        // ⚠ Wavelyne Bus Compressor senses RMS: a sine's RMS is 3 dB under its peak, so a −6 dBFS
        // tone is −9 dB RMS and 21 dB over, and 10:1 takes 18.9 off.
        let measured = steady_gain_db(&mut device, -6.0);
        let expected = gain_reduction_db(-9.03, -30.0, 10.0, 0.0);
        assert!(
            (measured - expected).abs() < 1.5,
            "Wavelyne Bus Compressor took {measured:.2} dB off a tone its threshold says should lose {expected:.2}"
        );
    }

    #[test]
    fn no_dynamics_device_makes_a_sound_out_of_silence() {
        for type_id in [
            "compressor",
            "bus_compressor",
            "gate",
            "limiter",
            "transient_shaper",
            "de_esser",
        ] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }
}
