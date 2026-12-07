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
/// ⛔ The colours the two compressors put on what they compress (TASK-622, TASK-623).
mod colour;
mod compressor;
mod de_esser;
/// ⛔ What the two compressors listen with beyond the follower (TASK-622, TASK-623).
mod detect;
mod gate;
/// ⛔ The compressor's six-band side-chain EQ (TASK-622).
mod key_eq;
mod limiter;
#[cfg(test)]
mod test_util;
mod transient_shaper;

/// ⛔ Where each of Wavelyne Bus Compressor's live readings sits.
pub use bus_compressor::reading as bus_compressor_reading;
pub(crate) use bus_compressor::BusCompressor;
/// ⛔ Wavelyne Compressor's face side: its readings and the transfer curve it draws.
pub use compressor::face as compressor_face;
/// ⛔ The mixer strip's compressor by source (TASK-867): each a style's law.
pub(crate) use compressor::strip_source as compressor_strip_source;
pub(crate) use compressor::Compressor;
pub(crate) use compressor::StripSource as CompressorStripSource;
pub(crate) use de_esser::DeEsser;
/// ⛔ Where each of Wavelyne Gate's live readings sits.
pub(crate) use gate::reading as gate_reading;
pub(crate) use gate::Gate;
/// ⛔ Where each of Wavelyne Limiter's live readings sits (TASK-635's face).
pub use limiter::reading as limiter_reading;
// ⛔ TASK-627: the one gate engine, which `Wavelyne Smart Gate` runs on too.
#[cfg(test)]
pub(crate) use gate::{expansion_db, SLOPES as GATE_SLOPE_NAMES, STYLES as GATE_STYLE_NAMES};
pub(crate) use gate::{key_sample, GateLane, GateLaw, GateSettings, GateStyle, KeyFilter};
pub(crate) use limiter::Limiter;
#[cfg(test)]
pub(crate) use test_util::decaying_tone;
pub(crate) use transient_shaper::TransientShaper;

use crate::device::CHANNELS;
// ⛔ `coefficient`: the time-constant coefficient every dynamics device's ballistics are solved
// with — the crate's one, the old `Wavelyne Gate`'s expression exactly.
use crate::filter::{time_coefficient as coefficient, Band, Svf};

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

// ── ⛔⛔ THE ONE SET OF MIRRORS ───────────────────────────────────────────────────────────────
//
// The four stages a dynamics device can have, every one of them [`gain_reduction_db`] — its
// curve, its knee — asked a different question. ⛔ Never written again in a device: `Wavelyne
// Compressor` (its lift, its upward expansion, its expander), `Wavelyne Multiband` (every band's
// four stages) and `Wavelyne Gate` (its knee'd expansion) all call these (the integration
// follow-ups, 2026-11-14: they had each mirrored it themselves). `never_two_of_the_same` holds it.
//
// | stage | where | answers |
// |---|---|---|
// | downward compression | above the threshold | [`gain_reduction_db`] |
// | upward compression | below it | [`upward_gain_db`] |
// | downward expansion | below it | [`expansion_below_db`] |
// | upward expansion | above it | [`expansion_above_db`] |

/// ⛔ **A level `d` dB under `threshold_db` read as one `d` dB over it** — the mirror every
/// stage below the threshold is drawn through, so its knee is the one curve's knee.
fn mirrored_db(level_db: f64, threshold_db: f64) -> f64 {
    2.0f64.mul_add(threshold_db, -level_db)
}

/// ⛔ **Upward compression below the threshold** — what falls `d` decibels under it is raised
/// by `d · (1 − 1/ratio)` (`Wavelyne Compressor`'s Lift, `Wavelyne Multiband`'s upward
/// stage). Unbounded by itself: the caller floors or caps it.
#[must_use]
pub(crate) fn upward_gain_db(level_db: f64, threshold_db: f64, ratio: f64, knee_db: f64) -> f64 {
    -gain_reduction_db(
        mirrored_db(level_db, threshold_db),
        threshold_db,
        ratio,
        knee_db,
    )
}

/// ⛔ **Downward expansion below the threshold** — every decibel under it takes `slope` more
/// away (a ratio of `slope + 1`:1; `1.0` is the 1:2 expander ahead of `Wavelyne Compressor`,
/// a high slope a gate). Zero or less above it.
#[must_use]
pub(crate) fn expansion_below_db(
    level_db: f64,
    threshold_db: f64,
    slope: f64,
    knee_db: f64,
) -> f64 {
    slope
        * gain_reduction_db(
            mirrored_db(level_db, threshold_db),
            threshold_db,
            f64::INFINITY,
            knee_db,
        )
}

/// ⛔ **Upward expansion above the threshold** — every decibel over it adds `slope` more
/// (`Wavelyne Compressor`'s Upward Expansion, its `slope` at most one; `Wavelyne Multiband`'s
/// transients lifted, a ratio of `slope + 1`:1). Zero below it; nothing at all at no slope.
#[must_use]
pub(crate) fn expansion_above_db(
    level_db: f64,
    threshold_db: f64,
    slope: f64,
    knee_db: f64,
) -> f64 {
    if slope <= 0.0 {
        return 0.0;
    }
    -slope * gain_reduction_db(level_db, threshold_db, f64::INFINITY, knee_db)
}

/// ⛔ **The output's guard: never past full scale** — the compressors' safety clip (TASK-622).
///
/// ⚠ A static curve with no delay line and no gain computed from its peaks (the patents file's
/// D6: never a leveller feeding a lookahead limiter). It is `bound_feedback`'s knee scaled to
/// a ceiling of exactly 1.0: the identity below two thirds of full scale (−3.5 dBFS), a `tanh`
/// shoulder above it with a continuous slope, and nothing ever over 1.0.
#[must_use]
pub(super) fn guard_clip(sample: f64) -> f64 {
    /// `bound_feedback` tops out at 1.5; this brings that to 1.0.
    const SCALE: f64 = 1.5;
    // ⚠ Below the knee the sample itself, to the bit: `x · 1.5 / 1.5` is not always `x`.
    if sample.abs() <= 1.0 / SCALE {
        return sample;
    }
    crate::devices::bound_feedback(sample * SCALE) / SCALE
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

/// ⛔ A sample a detector and a line can hold: anything not finite is silence, so one bad sample
/// from upstream is one bad sample and never a follower that answers NaN for ever.
fn finite(sample: f64) -> f64 {
    if sample.is_finite() {
        sample
    } else {
        0.0
    }
}

/// ⛔ **A block made safe to hold** — every sample that is not finite becomes silence before a
/// filter, a follower or a line can hold it, so one bad sample from upstream is one bad sample
/// and never a device that answers NaN until it is reset (nothing in the host stops one reaching
/// a device). A finite block passes to the bit.
fn hold_finite(lanes: &mut [&mut [f64]; CHANNELS]) {
    for lane in lanes.iter_mut() {
        for sample in lane.iter_mut() {
            *sample = finite(*sample);
        }
    }
}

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

    /// ⛔ Review of M12 (slice 4): **a sample that is not a number is one bad sample** in every
    /// dynamics device — never a filter, a follower or a line that answers NaN until it is reset.
    /// The Gate, the Limiter, the Transient Shaper and the De-Esser held it for ever.
    #[test]
    fn a_non_finite_sample_is_one_bad_sample_in_every_dynamics_device() {
        for type_id in [
            "compressor",
            "bus_compressor",
            "gate",
            "limiter",
            "transient_shaper",
            "de_esser",
        ] {
            let mut device = registry::build_with(type_id, &[], GATE_RATE, 512).expect("it builds");
            let mut input = crate::testing::sine(1_000.0, 0.5, 48_000, GATE_RATE);
            input[1_000] = f64::NAN;
            input[1_001] = f64::INFINITY;
            let out = crate::testing::render(device.as_mut(), &input, 480);
            let tail = &out[24_000..];
            assert!(
                tail.iter().all(|x| x.is_finite()),
                "{type_id} still answers NaN half a second on"
            );
            assert!(
                tail.iter().any(|x| x.abs() > 0.01),
                "{type_id} fell silent after it"
            );
        }
    }

    #[test]
    fn the_index_constants_name_the_controls_the_registry_has() {
        let check = |type_id: &str, ids: &[&str]| {
            let spec = registry::find(type_id).expect("in the roster");
            assert_eq!(spec.params.len(), ids.len(), "{type_id}");
            for (index, id) in ids.iter().enumerate() {
                assert_eq!(spec.params[index].id, *id, "{type_id} at {index}");
            }
        };
        // ⛔ TASK-622: the twelve the compressor had, then everything appended after them.
        let mut compressor_ids: Vec<String> = [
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
            "style",
            "voicing",
            "limit",
            "range",
            "hold",
            "auto_release",
            "auto_makeup",
            "auto_threshold",
            "input",
            "output",
            "dry",
            "character",
            "drive",
            "character_position",
            "circuit_noise",
            "trigger",
            "pulse_rate",
            "pulse_feel",
            "pulse_length",
            "sidechain_gain",
            "audition",
            "stereo_link",
            "channel_mode",
            "link_filter",
            "oversampling",
            "lookahead_max",
            "expander_threshold",
            "upward_expansion",
            "clip_guard",
            "exaggerate",
        ]
        .iter()
        .map(|id| (*id).to_owned())
        .collect();
        for band in 1..=key_eq::KEY_BANDS {
            for control in ["key_shape", "key_freq", "key_gain", "key_q", "key_place"] {
                compressor_ids.push(format!("{control}{band}"));
            }
        }
        compressor_ids.push("makeup_balance".to_owned());
        let compressor_ids: Vec<&str> = compressor_ids.iter().map(String::as_str).collect();
        check("compressor", &compressor_ids);
        assert_eq!(compressor::THRESHOLD, 0);
        assert_eq!(compressor::MAKEUP, 11);
        for (index, id) in [
            (compressor::STYLE, "style"),
            (compressor::VOICING, "voicing"),
            (compressor::LIMIT, "limit"),
            (compressor::RANGE, "range"),
            (compressor::HOLD, "hold"),
            (compressor::AUTO_RELEASE, "auto_release"),
            (compressor::AUTO_MAKEUP, "auto_makeup"),
            (compressor::AUTO_THRESHOLD, "auto_threshold"),
            (compressor::INPUT, "input"),
            (compressor::OUTPUT, "output"),
            (compressor::DRY, "dry"),
            (compressor::CHARACTER, "character"),
            (compressor::DRIVE, "drive"),
            (compressor::CHARACTER_POSITION, "character_position"),
            (compressor::CIRCUIT_NOISE, "circuit_noise"),
            (compressor::TRIGGER, "trigger"),
            (compressor::PULSE_RATE, "pulse_rate"),
            (compressor::PULSE_FEEL, "pulse_feel"),
            (compressor::PULSE_LENGTH, "pulse_length"),
            (compressor::SIDECHAIN_GAIN, "sidechain_gain"),
            (compressor::AUDITION, "audition"),
            (compressor::STEREO_LINK, "stereo_link"),
            (compressor::CHANNEL_MODE, "channel_mode"),
            (compressor::LINK_FILTER, "link_filter"),
            (compressor::OVERSAMPLING, "oversampling"),
            (compressor::LOOKAHEAD_MAX, "lookahead_max"),
            (compressor::EXPANDER_THRESHOLD, "expander_threshold"),
            (compressor::UPWARD_EXPANSION, "upward_expansion"),
            (compressor::CLIP_GUARD, "clip_guard"),
            (compressor::EXAGGERATE, "exaggerate"),
            (compressor::KEY_BAND_FIRST, "key_shape1"),
            (compressor::MAKEUP_BALANCE, "makeup_balance"),
        ] {
            assert_eq!(compressor_ids[index], id, "compressor at {index}");
        }
        assert_eq!(compressor::COUNT, compressor_ids.len());
        let spec = registry::find("compressor").expect("in the roster");
        // ⛔ Each selector's list here is the registry's, so the DSP and the panel agree.
        for (index, list) in [
            (compressor::STYLE, &compressor::STYLES[..]),
            (compressor::TRIGGER, &compressor::TRIGGERS[..]),
            (compressor::CHANNEL_MODE, &compressor::CHANNEL_MODES[..]),
            (compressor::LINK_FILTER, &compressor::LINK_FILTERS[..]),
            (compressor::AUDITION, &compressor::AUDITIONS[..]),
            (compressor::OVERSAMPLING, &compressor::OVERSAMPLINGS[..]),
            (compressor::CHARACTER, &colour::CHARACTERS[..]),
            (compressor::CIRCUIT_NOISE, &colour::NOISES[..]),
            (compressor::KEY_BAND_FIRST, &key_eq::KEY_SHAPES[..]),
            (compressor::KEY_BAND_FIRST + 4, &key_eq::KEY_PLACEMENTS[..]),
        ] {
            assert_eq!(spec.params[index].choices, list, "compressor at {index}");
        }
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
                "output",
                "topology",
                "fade",
                "fade_time",
                "analogue",
                "mode",
                "mastering_ratio",
                "peak_offset",
                "peak_release",
                "rms_release",
                "depth_timing",
                "ratio_shape",
                "ratio_shape_amount",
                "sidechain_slope",
                "stereo_sensitivity",
                "target",
                "low_colour",
                "high_colour",
                "delta",
                "trigger",
            ],
        );
        assert_eq!(bus_compressor::MAKEUP, 8);
        assert_eq!(bus_compressor::OUTPUT, 9);
        assert_eq!(bus_compressor::TRIGGER, 28);
        assert_eq!(bus_compressor::COUNT, 29);
        for (index, id) in [
            (bus_compressor::TOPOLOGY, "topology"),
            (bus_compressor::FADE, "fade"),
            (bus_compressor::FADE_TIME, "fade_time"),
            (bus_compressor::ANALOGUE, "analogue"),
            (bus_compressor::MODE, "mode"),
            (bus_compressor::MASTERING_RATIO, "mastering_ratio"),
            (bus_compressor::PEAK_OFFSET, "peak_offset"),
            (bus_compressor::PEAK_RELEASE, "peak_release"),
            (bus_compressor::RMS_RELEASE, "rms_release"),
            (bus_compressor::DEPTH_TIMING, "depth_timing"),
            (bus_compressor::RATIO_SHAPE, "ratio_shape"),
            (bus_compressor::RATIO_SHAPE_AMOUNT, "ratio_shape_amount"),
            (bus_compressor::SIDECHAIN_SLOPE, "sidechain_slope"),
            (bus_compressor::STEREO_SENSITIVITY, "stereo_sensitivity"),
            (bus_compressor::TARGET, "target"),
            (bus_compressor::LOW_COLOUR, "low_colour"),
            (bus_compressor::HIGH_COLOUR, "high_colour"),
            (bus_compressor::DELTA, "delta"),
        ] {
            let spec = registry::find("bus_compressor").expect("in the roster");
            assert_eq!(spec.params[index].id, id, "bus_compressor at {index}");
        }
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
                // ⚠ TASK-624, appended.
                "attack",
                "transient_link",
                "release_link",
                "unity_gain",
                "dc_filter",
                "bit_depth",
                "dither",
                "noise_shaping",
                "loudness_target",
                "loudness_scale",
                "loudness_view",
                "meter",
                "auto_reset",
                "multiband",
                "crossover1",
                "crossover2",
                "crossover3",
                "crossover4",
                "band1_gain",
                "band2_gain",
                "band3_gain",
                "band4_gain",
                "band5_gain",
                "band1_priority",
                "band2_priority",
                "band3_priority",
                "band4_priority",
                "band5_priority",
                "separation",
                "band_solo",
                "priority_link",
                "crossover_phase",
            ],
        );
        assert_eq!(limiter::DELTA, 6);
        assert_eq!(limiter::ATTACK, 7);
        assert_eq!(limiter::NOISE_SHAPING, 14);
        assert_eq!(
            [
                limiter::LOUDNESS_TARGET,
                limiter::LOUDNESS_SCALE,
                limiter::LOUDNESS_VIEW,
                limiter::METER,
            ],
            [15, 16, 17, 18]
        );
        assert_eq!(limiter::MULTIBAND, 20);
        assert_eq!(limiter::BAND_GAIN_1, 25);
        assert_eq!(limiter::BAND_PRIORITY_1, 30);
        assert_eq!(limiter::PRIORITY_LINK, 37);
        assert_eq!(limiter::CROSSOVER_PHASE, 38);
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
                // ⛔ TASK-626, appended.
                "detection",
                "lookahead",
                "stereo_link",
                "channels",
                "trigger",
                "detect_shape",
                "full_band",
                "oversampling",
                "split_phase",
            ],
        );
        assert_eq!(de_esser::MIX, 9);
        assert_eq!(de_esser::SPLIT_PHASE, 18);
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
    fn the_four_stages_are_the_one_curve_mirrored() {
        // ⛔ The one set of mirrors (the integration follow-ups, 2026-11-14): outside the knee each
        // stage is its formula — downward `(L − T)(1/r − 1)`, upward `(T − L)(1 − 1/r)`, downward
        // expansion `−(T − L)·s`, upward expansion `(L − T)·s` — and inside it each is the one
        // parabola, reflected: the curve at the mirrored level, to the bit.
        let (threshold, ratio, slope) = (-20.0, 4.0, 2.0);
        assert!((upward_gain_db(-32.0, threshold, ratio, 0.0) - 12.0 * 0.75).abs() < 1e-12);
        assert!(upward_gain_db(-8.0, threshold, ratio, 0.0).abs() < 1e-12);
        assert!((expansion_below_db(-32.0, threshold, slope, 0.0) + 24.0).abs() < 1e-12);
        assert!(expansion_below_db(-8.0, threshold, slope, 0.0).abs() < 1e-12);
        assert!((expansion_above_db(-8.0, threshold, slope, 0.0) - 24.0).abs() < 1e-12);
        assert!(expansion_above_db(-32.0, threshold, slope, 0.0).abs() < 1e-12);
        assert_eq!(
            expansion_above_db(-8.0, threshold, 0.0, 6.0).to_bits(),
            0.0_f64.to_bits()
        );
        for level in [-40.0, -26.0, -23.0, -21.0, -20.0, -19.0, -17.0, -14.0, 0.0] {
            let knee = 8.0;
            let mirror = 2.0f64.mul_add(threshold, -level);
            assert_eq!(
                upward_gain_db(level, threshold, ratio, knee).to_bits(),
                (-gain_reduction_db(mirror, threshold, ratio, knee)).to_bits()
            );
            assert_eq!(
                expansion_below_db(level, threshold, slope, knee).to_bits(),
                (slope * gain_reduction_db(mirror, threshold, f64::INFINITY, knee)).to_bits()
            );
            assert_eq!(
                expansion_above_db(level, threshold, slope, knee).to_bits(),
                ((1.0 - (slope + 1.0)) * gain_reduction_db(level, threshold, f64::INFINITY, knee))
                    .to_bits(),
                "Wavelyne Multiband's upward expansion, written as it always was"
            );
            // ⚠ The compressor's Upward Expansion used to ask for it as the ratio `1/(1 − s)`;
            // the same curve, a rounding apart.
            let amount = 0.37;
            let was = -gain_reduction_db(level, threshold, 1.0 / (1.0 - amount), knee);
            assert!((expansion_above_db(level, threshold, amount, knee) - was).abs() < 1e-12);
        }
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
