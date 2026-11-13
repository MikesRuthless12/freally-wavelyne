// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Clipper
// ─────────────────────────────────────────────────────────────────────────────
//
// ⛔ **Three modes over one oversampled, anti-aliased shaper** (TASK-641):
//
// - **Clip** — the four analytic knees it always had, and a Knee Width that
//   rounds the hard one.
// - **Swell** — a family of soft-saturation curves of our own that lift the
//   quiet detail and land the peaks on the ceiling with a level slope: louder
//   and denser without losing the attack. A Curve control walks the family, an
//   Internal Headroom switch gives it 6 dB of room above full scale, and Bands
//   shapes three bands apart. ⚠ The transfer function is ours, built from the
//   behaviour the reference documents, never a formula from anybody's
//   re-implementation (§ F-39).
// - **Slam** — a level-crusher: a very fast gain-reduction stage the Squash
//   drives into, whose release stretches from 1.7 s to 22 s as it is driven
//   into saturation; Grit, a make-up gain into the output stage — this
//   device's own knee curves; a high cut after the distortion. One gain path,
//   no look-ahead.

use super::{clipper, DriveChannel};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS, READINGS};
use crate::devices::{gain_reduction_db, Params, Smoothed};
use crate::filter::{Band, LinkwitzRiley, Svf};
use crate::level;
use crate::shaper::{antiderivative_step, Curve};

/// `Wavelyne Clipper`'s oversampling selector offers 2× as well as the shared three.
const CLIPPER_FACTORS: [usize; 4] = [2, 4, 8, 16];

// `Wavelyne Clipper`'s control indices, in panel order.
/// Drive.
pub(super) const DRIVE: usize = 0;
/// The ceiling it clips at.
pub(super) const CEILING: usize = 1;
/// Which analytic knee.
pub(super) const KNEE: usize = 2;
/// Oversampling factor.
pub(super) const OVERSAMPLE: usize = 3;
/// Asymmetry.
pub(super) const BIAS: usize = 4;
/// Listen to what was removed.
pub(super) const DELTA: usize = 5;
/// Dry/wet.
pub(super) const MIX: usize = 6;
/// Output.
pub(super) const OUTPUT: usize = 7;
// ⛔ TASK-641, appended — never reordered (a project stores these by position).
/// Clip, Swell or Slam.
pub(super) const MODE: usize = 8;
/// How far below the ceiling the hard knee starts to round, in decibels.
pub(super) const KNEE_WIDTH: usize = 9;
/// Where in the swell family, −50 to +50.
pub(super) const CURVE: usize = 10;
/// The swell's room above full scale: none, or 6 dB.
pub(super) const INTERNAL_HEADROOM: usize = 11;
/// One band, or three.
pub(super) const BANDS: usize = 12;
/// How hard Slam drives its gain-reduction stage.
pub(super) const SQUASH: usize = 13;
/// Slam's make-up gain into the output stage.
pub(super) const GRIT: usize = 14;
/// Slam's release: slow, or half the time.
pub(super) const RELEASE: usize = 15;
/// Slam's high cut after the distortion.
pub(super) const HIGH_CUT: usize = 16;
/// How far Slam's two channels share one gain reduction.
pub(super) const CHANNEL_LINK: usize = 17;

/// ⛔ **Where `Wavelyne Clipper` hands a face its live numbers.**
pub mod reading {
    /// The level into the curve this block, in dBFS — the input-drive meter.
    pub const DRIVE_DB: usize = 0;
    /// The output's peak this block, in dBFS.
    pub const OUTPUT_DB: usize = 1;
    /// Slam's gain reduction, in decibels (zero in the other modes).
    pub const REDUCTION_DB: usize = 2;
    /// ⛔ **What the curve is changing**: the wet's RMS against the dry's this
    /// block, in decibels — the meter of the average change being made.
    pub const CHANGE_DB: usize = 3;
    /// How many readings it hands over.
    pub const COUNT: usize = 4;
}

/// `Wavelyne Clipper`'s four knees, in its selector's order.
const CLIPPER_KNEES: [Curve; 4] = [Curve::HardClip, Curve::Cubic, Curve::Tanh, Curve::Arctan];

/// The modes, in the Mode selector's order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Mode {
    /// The analytic knees.
    #[default]
    Clip,
    /// The swell family.
    Swell,
    /// The level-crusher.
    Slam,
}

/// ⛔ **The swell family's small-signal gain at the middle of its travel** —
/// 1.5, +3.5 dB.
const SWELL_POWER: f64 = 1.5;

/// ⛔ **How far the Curve control moves the small-signal gain**: ×(4/3) per
/// 50 — from 1.125 (subtle: barely louder, the richness in the middle) to 2.0
/// (the loudest and fattest: +6 dB at the bottom). ⚠ The family stays
/// monotonic up to 2.1875 (`the_swell_family_lifts_the_quiet_and_lands_the_peaks`).
const SWELL_SPREAD: f64 = 4.0 / 3.0;

/// ⛔ **The swell's odd polynomial for a small-signal gain `g`**:
/// `S(x) = g·x + c₃x³ + c₅x⁵ + c₇x⁷`, the one odd septic with `S′(0) = g`,
/// `S(1) = 1`, `S′(1) = 0` and `S″(1) = 0` — it lands on full scale level and
/// without a bend, so the flat line beyond joins it smoothly. Solving those
/// four conditions gives `c₃ = 35/8 − 3g`, `c₅ = 3g − 21/4`, `c₇ = 15/8 − g`.
/// ⚠ Analytic everywhere inside, so the only harmonics it cannot make at
/// small levels are the ones a curvature jump at zero would.
fn swell_coefficients(gain: f64) -> [f64; 4] {
    [
        gain,
        4.375 - 3.0 * gain,
        3.0f64.mul_add(gain, -5.25),
        1.875 - gain,
    ]
}

/// ⛔ **Where the swell's three bands split**, in hertz.
const BAND_SPLITS: [f64; 2] = [250.0, 2_500.0];

/// ⛔ **Slam's gain-reduction stage**: a threshold well under full scale, a
/// ratio that locks the level, and a narrow knee.
const SLAM_THRESHOLD_DB: f64 = -12.0;
/// See [`SLAM_THRESHOLD_DB`].
const SLAM_RATIO: f64 = 20.0;
/// See [`SLAM_THRESHOLD_DB`].
const SLAM_KNEE_DB: f64 = 3.0;
/// ⛔ **Slam's attack**: about 1.3 ms, very fast.
const SLAM_ATTACK_S: f64 = 0.001_3;
/// ⛔ **Slam's release, slow**: 1.7 s, stretching to 22 s as the stage
/// saturates — the pumping and sucking.
const SLAM_RELEASE_S: [f64; 2] = [1.7, 22.0];
/// ⛔ How much gain reduction the stage takes before it saturates, and over
/// how many more decibels its release stretches all the way.
const SLAM_SATURATES_AT_DB: f64 = 6.0;
/// See [`SLAM_SATURATES_AT_DB`].
const SLAM_SATURATION_SPAN_DB: f64 = 18.0;
/// How hard the Squash drives the stage at its top, in decibels.
const SQUASH_DB: f64 = 36.0;
/// How much make-up the Grit gives at its top, in decibels.
const GRIT_DB: f64 = 30.0;

/// ⛔ **A law with a parameter** — the two this device adds to the crate's
/// [`Curve`]s, each with its antiderivative, run through the same
/// first-order step ([`antiderivative_step`]).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Law {
    /// ⛔ **The rounded hard knee**: linear to `start`, a parabola that meets
    /// full scale with a level slope at `2 − start`, flat beyond.
    Knee {
        /// Where the rounding starts, `0.0 < start < 1.0`.
        start: f64,
    },
    /// ⛔ **The swell**: [`swell_coefficients`]'s polynomial stretched to land
    /// at `room` — `S(x/room)`, flat beyond. ⚠ The +6 dB of room moves where
    /// it lands, and so takes the quiet parts down by as much: the output
    /// never passes full scale, and the family could not stay monotonic with
    /// twice the slope.
    Swell {
        /// The small-signal gain at a room of one.
        power: f64,
        /// Where it lands: 1, or 2 with the internal headroom.
        room: f64,
    },
}

/// The swell polynomial and its antiderivative at `u` in `0.0 ..= 1.0`.
fn swell_at(coefficients: [f64; 4], u: f64) -> (f64, f64) {
    let [g, c3, c5, c7] = coefficients;
    let u2 = u * u;
    let value = u * c7.mul_add(u2, c5).mul_add(u2, c3).mul_add(u2, g);
    let integral = u2
        * (c7 / 8.0)
            .mul_add(u2, c5 / 6.0)
            .mul_add(u2, c3 / 4.0)
            .mul_add(u2, g / 2.0);
    (value, integral)
}

impl Law {
    /// The law at `x`.
    fn value(self, x: f64) -> f64 {
        let magnitude = x.abs();
        let shaped = match self {
            Self::Knee { start } => {
                let end = 2.0 - start;
                if magnitude <= start {
                    magnitude
                } else if magnitude < end {
                    let into = magnitude - start;
                    magnitude - into * into / (4.0 * (1.0 - start))
                } else {
                    1.0
                }
            }
            Self::Swell { power, room } => {
                if magnitude >= room {
                    1.0
                } else {
                    swell_at(swell_coefficients(power), magnitude / room).0
                }
            }
        };
        shaped.copysign(x)
    }

    /// ⛔ **Its first antiderivative**, even, zero at zero — what makes the
    /// anti-aliasing exact. `the_laws_differentiate_back_to_themselves`.
    fn integral(self, x: f64) -> f64 {
        let magnitude = x.abs();
        match self {
            Self::Knee { start } => {
                let end = 2.0 - start;
                let span = 1.0 - start;
                let at = |m: f64| {
                    if m <= start {
                        0.5 * m * m
                    } else {
                        let into = m - start;
                        0.5f64.mul_add(m * m, -(into * into * into) / (12.0 * span))
                    }
                };
                if magnitude < end {
                    at(magnitude)
                } else {
                    at(end) + (magnitude - end)
                }
            }
            Self::Swell { power, room } => {
                // ⚠ `∫S(m/room) dm = room·F(m/room)`.
                let coefficients = swell_coefficients(power);
                if magnitude < room {
                    room * swell_at(coefficients, magnitude / room).1
                } else {
                    room.mul_add(swell_at(coefficients, 1.0).1, magnitude - room)
                }
            }
        }
    }
}

/// ⛔ **A first-order anti-aliased shaper over a [`Law`]** — the history the
/// step needs, re-evaluated when the law moves so a turned knob never spikes.
#[derive(Clone, Copy, Debug, Default)]
struct LawShaper {
    /// The previous input.
    last_x: f64,
    /// Its antiderivative under the law in force.
    last_f1: f64,
    /// The law in force.
    law: Option<Law>,
}

impl LawShaper {
    /// Run `law` from now on. ⚠ The history's antiderivative is re-taken
    /// under it: one cached from another law is a spike on the next sample.
    fn set_law(&mut self, law: Law) {
        if self.law != Some(law) {
            self.last_f1 = law.integral(self.last_x);
            self.law = Some(law);
        }
    }

    /// Put the history where a constant `x` would have left it.
    fn prime(&mut self, x: f64) {
        self.last_x = x;
        self.last_f1 = self.law.map_or(0.0, |law| law.integral(x));
    }

    /// Forget the previous sample.
    fn reset(&mut self) {
        self.prime(0.0);
    }

    /// One sample through.
    fn process(&mut self, x: f64) -> f64 {
        let Some(law) = self.law else {
            return x;
        };
        let f1 = law.integral(x);
        let output = antiderivative_step(x, self.last_x, f1, self.last_f1, |mid| law.value(mid));
        self.last_x = x;
        self.last_f1 = f1;
        output
    }
}

/// ⛔ **Three bands that sum back to an all-pass**: a crossover, a second on
/// its top half, and the second's all-pass on the low band so all three line
/// up.
#[derive(Clone, Debug, Default)]
struct ThreeBands {
    /// The low split.
    low: LinkwitzRiley,
    /// The high split.
    high: LinkwitzRiley,
    /// The high split's all-pass, on the low band.
    align: LinkwitzRiley,
}

impl ThreeBands {
    /// Built at `sample_rate` — off the audio thread.
    fn new(sample_rate: f64) -> Self {
        Self {
            low: LinkwitzRiley::new(BAND_SPLITS[0], 2, sample_rate),
            high: LinkwitzRiley::new(BAND_SPLITS[1], 2, sample_rate),
            align: LinkwitzRiley::new(BAND_SPLITS[1], 2, sample_rate),
        }
    }

    /// Re-aim at `sample_rate`, keeping the state. Allocates nothing.
    fn retune(&mut self, sample_rate: f64) {
        self.low.set_frequency(BAND_SPLITS[0], sample_rate);
        self.high.set_frequency(BAND_SPLITS[1], sample_rate);
        self.align.set_frequency(BAND_SPLITS[1], sample_rate);
    }

    /// Empty all three.
    fn reset(&mut self) {
        self.low.reset();
        self.high.reset();
        self.align.reset();
    }

    /// `(low, mid, high)`, in line with each other.
    fn split(&mut self, input: f64) -> [f64; 3] {
        let (low, rest) = self.low.split(input);
        let (mid, high) = self.high.split(rest);
        let (under, over) = self.align.split(low);
        [under + over, mid, high]
    }
}

/// ⛔ **What `Wavelyne Clipper` adds per channel** beyond the drive devices'
/// shared [`DriveChannel`].
#[derive(Clone, Debug, Default)]
struct ClipperChannel {
    /// The law shapers: the knee's or the swell's, and two more for the bands.
    laws: [LawShaper; 3],
    /// The swell's bands, at the oversampled rate.
    bands: ThreeBands,
    /// The same split at the base rate, on the dry — so a partial mix lines up.
    dry_bands: ThreeBands,
    /// The oversampling choice the oversampled split is tuned for.
    tuned_for: Option<usize>,
    /// Slam's gain reduction now, in decibels (positive is reduction).
    reduction: f64,
    /// Slam's gain per frame of this block.
    gains: Vec<f64>,
    /// Slam's high cut.
    high_cut: Svf,
}

impl ClipperChannel {
    /// Sized for `sample_rate` and `max_block` — off the audio thread.
    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.bands = ThreeBands::new(sample_rate);
        self.dry_bands = ThreeBands::new(sample_rate);
        self.tuned_for = None;
        self.gains = vec![1.0; max_block.max(1)];
        self.reset();
    }

    /// Empty it.
    fn reset(&mut self) {
        for law in &mut self.laws {
            law.reset();
        }
        self.bands.reset();
        self.dry_bands.reset();
        self.reduction = 0.0;
        self.high_cut.reset();
    }
}

/// The controls `Wavelyne Clipper` reads, once per block.
#[derive(Clone, Copy, Debug)]
struct ClipperSettings {
    /// Input gain into the shaper.
    drive: f64,
    /// Where it clips.
    ceiling: f64,
    /// Asymmetry.
    bias: f64,
    /// Which analytic knee.
    curve: Curve,
    /// The law that replaces it — the rounded knee or the swell — if any.
    law: Option<Law>,
    /// Which mode.
    mode: Mode,
    /// The swell in three bands.
    three_bands: bool,
    /// Which prepared oversampler.
    choice: usize,
    /// Listen to what was removed.
    delta: bool,
    /// Dry/wet.
    mix: f64,
    /// Slam's high cut, or `None` when it is open.
    high_cut: Option<f64>,
}

/// `Wavelyne Clipper` — the oversampled clipper.
pub(crate) struct Clipper {
    /// Its controls.
    params: Params,
    /// One set of state per channel.
    channels: [DriveChannel; CHANNELS],
    /// What this device adds per channel.
    extra: [ClipperChannel; CHANNELS],
    /// Output, smoothed. ⚠ Shared: it is a design number, not a signal one.
    output: Smoothed,
    /// The block size it was prepared for.
    max_block: usize,
    /// The rate it was prepared at.
    sample_rate: f64,
    /// The readings, per [`reading`].
    readings: [f64; reading::COUNT],
}

impl Clipper {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: core::array::from_fn(|_| DriveChannel::default()),
            extra: core::array::from_fn(|_| ClipperChannel::default()),
            output: Smoothed::glide(1.0),
            max_block: 512,
            sample_rate: 48_000.0,
            readings: [0.0; reading::COUNT],
        }
    }

    /// Which mode the Mode selector has.
    fn mode(&self) -> Mode {
        match self.params.index_at(clipper::MODE) {
            1 => Mode::Swell,
            2 => Mode::Slam,
            _ => Mode::Clip,
        }
    }

    /// ⛔ **The swell's exponent at the Curve control's setting**:
    /// `1.5·(4/3)^(curve/50)`.
    fn swell_power(&self) -> f64 {
        SWELL_POWER * SWELL_SPREAD.powf(self.params.get(clipper::CURVE) / 50.0)
    }

    /// The controls, read once.
    fn settings(&self) -> ClipperSettings {
        let mode = self.mode();
        let curve = CLIPPER_KNEES
            .get(self.params.index_at(clipper::KNEE))
            .copied()
            .unwrap_or(Curve::HardClip);
        let width = self.params.get(clipper::KNEE_WIDTH);
        let law = match mode {
            Mode::Swell => Some(Law::Swell {
                power: self.swell_power(),
                room: if self.params.on(clipper::INTERNAL_HEADROOM) {
                    2.0
                } else {
                    1.0
                },
            }),
            // ⚠ The width rounds the HARD knee; the analytic ones carry their own.
            Mode::Clip | Mode::Slam if curve == Curve::HardClip && width > 0.0 => Some(Law::Knee {
                start: 10.0_f64.powf(-width / 20.0),
            }),
            Mode::Clip | Mode::Slam => None,
        };
        let cut = self.params.get(clipper::HIGH_CUT);
        let open = self.params.spec().params[clipper::HIGH_CUT].max;
        ClipperSettings {
            drive: level::from_db(self.params.get(clipper::DRIVE)),
            ceiling: level::from_db(self.params.get(clipper::CEILING)),
            bias: self.params.get(clipper::BIAS),
            curve,
            law,
            mode,
            three_bands: mode == Mode::Swell && self.params.on(clipper::BANDS),
            choice: self.params.index_at(clipper::OVERSAMPLE),
            delta: self.params.on(clipper::DELTA),
            mix: self.params.get(clipper::MIX) / 100.0,
            high_cut: (mode == Mode::Slam && cut < open - 1e-9).then_some(cut),
        }
    }

    /// ⛔ **Slam's gain-reduction stage, both channels, this block** — each
    /// frame's gain into the output stage left in each channel's `gains`.
    ///
    /// ⛔ One gain path, no look-ahead: a level detected, a reduction computed
    /// by the crate's one gain computer, smoothed by a 1.3 ms attack and a
    /// release that stretches as the reduction deepens.
    fn slam(&mut self, block: &Block<'_>, frames: usize) {
        let rate = self.sample_rate;
        let into =
            self.params.get(clipper::DRIVE) + self.params.get(clipper::SQUASH) / 100.0 * SQUASH_DB;
        let into = level::from_db(into);
        let makeup = level::from_db(self.params.get(clipper::GRIT) / 100.0 * GRIT_DB);
        let link = self.params.get(clipper::CHANNEL_LINK) / 100.0;
        let fast = self.params.index_at(clipper::RELEASE) == 1;
        let scale = if fast { 0.5 } else { 1.0 };
        let attack = 1.0 - (-1.0 / (SLAM_ATTACK_S * rate)).exp();
        let release_base = 1.0 / (SLAM_RELEASE_S[0] * scale * rate);
        let stretch = (SLAM_RELEASE_S[1] / SLAM_RELEASE_S[0]).ln();
        for frame in 0..frames {
            let wanted: [f64; CHANNELS] = core::array::from_fn(|channel| {
                let level = (block.lanes[channel][frame] * into).abs();
                -gain_reduction_db(
                    level::to_db(level),
                    SLAM_THRESHOLD_DB,
                    SLAM_RATIO,
                    SLAM_KNEE_DB,
                )
            });
            let loudest = wanted[0].max(wanted[1]);
            for (channel, extra) in self.extra.iter_mut().enumerate() {
                let target = link.mul_add(loudest - wanted[channel], wanted[channel]);
                let coefficient = if target > extra.reduction {
                    attack
                } else {
                    // ⛔ The saturating release: the deeper the reduction, the
                    // longer it takes to let go — geometrically, 1.7 s to 22 s.
                    let saturated = ((extra.reduction - SLAM_SATURATES_AT_DB)
                        / SLAM_SATURATION_SPAN_DB)
                        .clamp(0.0, 1.0);
                    release_base * (-saturated * stretch).exp()
                };
                extra.reduction = coefficient.mul_add(target - extra.reduction, extra.reduction);
                extra.gains[frame] =
                    into * makeup * (-extra.reduction * core::f64::consts::LN_10 / 20.0).exp();
            }
        }
    }
}

impl DriveChannel {
    /// One channel of `Wavelyne Clipper`.
    #[allow(clippy::too_many_lines)]
    fn clipper(
        &mut self,
        extra: &mut ClipperChannel,
        lane: &mut [f64],
        set: ClipperSettings,
        output: &mut Smoothed,
        sample_rate: f64,
    ) -> (f64, f64, f64) {
        self.shapers[0].set_curve(set.curve);
        if let Some(law) = set.law {
            for shaper in &mut extra.laws {
                shaper.set_law(law);
            }
        }
        // ⛔ The bias's own output is subtracted, so silence in is silence out
        // at every setting — and the shaper's history is primed there, or the
        // first sample after a bias move is half full scale of click. ⚠ In
        // three bands the bias rides the low band, where DC goes.
        let key = (set.bias, 0.0, 0, 0.0);
        if key != self.primed_at {
            self.shapers[0].prime(set.bias);
            extra.laws[0].prime(set.bias);
            self.primed_at = key;
        }
        let rest = set
            .law
            .map_or_else(|| set.curve.evaluate(set.bias), |law| law.value(set.bias))
            * set.ceiling;

        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let latency = self.oversamplers.latency(set.choice).round() as usize;
        let frames = self.capture_dry(lane, latency);

        // ⛔ Slam: the gain-reduction stage's gain, frame by frame, into the
        // output stage — the drive is already in it.
        let drive = if set.mode == Mode::Slam {
            for (sample, gain) in lane.iter_mut().zip(&extra.gains[..frames]) {
                *sample *= gain;
            }
            1.0
        } else {
            set.drive
        };

        if set.three_bands && extra.tuned_for != Some(set.choice) {
            #[allow(clippy::cast_precision_loss)]
            let factor = CLIPPER_FACTORS.get(set.choice).copied().unwrap_or(1) as f64;
            extra.bands.retune(sample_rate * factor);
            extra.tuned_for = Some(set.choice);
        }

        let shaper = &mut self.shapers[0];
        let (laws, bands) = (&mut extra.laws, &mut extra.bands);
        let mut into_peak = 0.0_f64;
        self.oversamplers.run(set.choice, lane, |over| {
            for sample in over.iter_mut() {
                let driven = *sample * drive;
                into_peak = into_peak.max(driven.abs());
                let shaped = if set.three_bands {
                    let [low, mid, high] = bands.split(driven);
                    laws[0].process(low + set.bias) + laws[1].process(mid) + laws[2].process(high)
                } else if set.law.is_some() {
                    laws[0].process(driven + set.bias)
                } else {
                    shaper.process(driven + set.bias)
                };
                *sample = shaped.mul_add(set.ceiling, -rest);
            }
        });
        self.block_dc(lane);
        if let Some(cut) = set.high_cut {
            extra.high_cut.set(
                Band::low_pass(cut, core::f64::consts::FRAC_1_SQRT_2),
                sample_rate,
            );
            for sample in lane.iter_mut() {
                *sample = extra.high_cut.process(*sample);
            }
        }

        let mut energy = [0.0_f64; 2];
        let mut out_peak = 0.0_f64;
        for (sample, dry) in lane.iter_mut().zip(&self.dry_scratch[..frames]) {
            // ⚠ In three bands the dry goes through the same split's all-pass,
            // so a partial mix lines up with the wet.
            let dry = if set.three_bands {
                extra.dry_bands.split(*dry).iter().sum()
            } else {
                *dry
            };
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let wet = *sample * output.advance();
            energy[0] += dry * dry;
            energy[1] += wet * wet;
            *sample = if set.delta {
                dry - wet
            } else {
                set.mix.mul_add(wet - dry, dry)
            };
            out_peak = out_peak.max(sample.abs());
        }
        let change = if energy[0] > 1e-20 {
            10.0 * (energy[1] / energy[0]).log10()
        } else {
            0.0
        };
        (into_peak, out_peak, change)
    }
}

impl StockDevice for Clipper {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.max_block = max_block.max(1);
        self.sample_rate = sample_rate;
        for channel in &mut self.channels {
            channel.prepare(&CLIPPER_FACTORS, sample_rate, self.max_block, 5.0);
        }
        for extra in &mut self.extra {
            extra.prepare(sample_rate, self.max_block);
        }
        self.output.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(clipper::OUTPUT)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let latency = self.channels[0]
            .oversamplers
            .latency(self.params.index_at(clipper::OVERSAMPLE))
            .round() as u32;
        latency
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.reset();
        }
        for extra in &mut self.extra {
            extra.reset();
        }
        self.readings = [0.0; reading::COUNT];
    }

    fn reduction_db(&self) -> Option<f64> {
        (self.mode() == Mode::Slam).then(|| {
            -self
                .extra
                .iter()
                .map(|extra| extra.reduction)
                .fold(0.0_f64, f64::max)
        })
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        for (slot, value) in out.iter_mut().zip(self.readings) {
            #[allow(clippy::cast_possible_truncation)]
            let narrowed = value as f32;
            *slot = narrowed;
        }
        true
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let set = self.settings();
        let frames = block.frames().min(self.max_block);
        if set.mode == Mode::Slam {
            self.slam(block, frames);
        }
        self.output
            .set(level::from_db(self.params.get(clipper::OUTPUT)));
        // ⚠ The same glide for both channels: each runs a copy from where the
        // block starts — two advances of one smoother would move it at twice
        // the rate its time says.
        let from = self.output;
        let mut peaks = [0.0_f64; 2];
        let mut change = 0.0_f64;
        for ((lane, channel), extra) in block
            .lanes
            .iter_mut()
            .zip(self.channels.iter_mut())
            .zip(self.extra.iter_mut())
        {
            let mut output = from;
            let (into, out, moved) =
                channel.clipper(extra, lane, set, &mut output, self.sample_rate);
            peaks[0] = peaks[0].max(into);
            peaks[1] = peaks[1].max(out);
            change += moved * 0.5;
            self.output = output;
        }
        let db = |value: f64| level::to_db(value.max(1e-10));
        self.readings[reading::DRIVE_DB] = db(peaks[0]);
        self.readings[reading::OUTPUT_DB] = db(peaks[1]);
        self.readings[reading::REDUCTION_DB] = self.reduction_db().unwrap_or(0.0);
        self.readings[reading::CHANGE_DB] = change;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{magnitude_at, render, render_stereo, sine, GATE_RATE};

    /// A fresh clipper with `settings`, settled.
    fn clipper_with(settings: &[(usize, f64)]) -> Clipper {
        let spec = registry::find("clipper").expect("in the roster");
        let mut device = Clipper::new(spec);
        device.prepare(GATE_RATE, 512);
        for (index, value) in settings {
            device.set_param(*index, *value);
        }
        device.settle();
        device
    }

    #[test]
    fn the_oversampling_control_changes_the_latency_it_reports() {
        // ⚠ A factor knob that did not move the reported figure would be a
        // device whose compensation is right at one setting only.
        let mut device = clipper_with(&[]);
        let mut seen = Vec::new();
        for choice in 0..4 {
            device.set_param(clipper::OVERSAMPLE, f64::from(choice));
            seen.push(device.latency_samples());
        }
        for pair in seen.windows(2) {
            assert!(pair[1] > pair[0], "the factors reported {seen:?}");
        }
    }

    #[test]
    fn a_clipper_holds_its_ceiling() {
        let mut device = clipper_with(&[(clipper::DRIVE, 18.0), (clipper::CEILING, -6.0)]);
        let input = sine(500.0, 0.8, 16_384, GATE_RATE);
        let output = render(&mut device, &input, 128);
        let ceiling = level::from_db(-6.0);
        let worst = output[2_000..]
            .iter()
            .fold(0.0_f64, |acc, sample| acc.max(sample.abs()));
        // ⛔ **A clipper is not a limiter, and the overshoot is physics.**
        // Clipping makes a waveform with corners; band-limiting it back to the
        // base rate rings, and the ring overshoots by a few per cent. That is
        // true of every oversampled clipper ever made, it is exactly why
        // `Wavelyne Limiter` exists and measures TRUE peak, and a test demanding
        // otherwise would be demanding aliasing instead.
        assert!(
            worst <= ceiling * 1.15,
            "it let {worst} through against {ceiling}"
        );
        assert!(
            worst > ceiling * 0.9,
            "it did not reach its own ceiling: {worst}"
        );
    }

    #[test]
    fn the_laws_differentiate_back_to_themselves() {
        // ⛔ The check that makes the anti-aliasing exact: F′ = f for each law
        // at every setting the controls reach.
        let mut laws = vec![];
        for width in [1.0_f64, 6.0, 12.0] {
            laws.push(Law::Knee {
                start: 10.0_f64.powf(-width / 20.0),
            });
        }
        for curve in [-50.0_f64, 0.0, 50.0] {
            for room in [1.0, 2.0] {
                laws.push(Law::Swell {
                    power: SWELL_POWER * SWELL_SPREAD.powf(curve / 50.0),
                    room,
                });
            }
        }
        for law in laws {
            let mut x = -3.0;
            while x < 3.0 {
                let h = 1e-6;
                let numeric = (law.integral(x + h) - law.integral(x - h)) / (2.0 * h);
                assert!(
                    (numeric - law.value(x)).abs() < 1e-4,
                    "{law:?} at {x}: F′ = {numeric}, f = {}",
                    law.value(x)
                );
                x += 0.013;
            }
            assert_eq!(law.integral(0.0), 0.0);
        }
    }

    #[test]
    fn the_rounded_knee_is_its_formula() {
        // ⛔ **The curve against its formula**: linear to the start, the
        // parabola `|x| − (|x| − k)²/(4(1 − k))` through the knee, landing on
        // full scale with a level slope at `2 − k`, flat beyond.
        let start = 10.0_f64.powf(-6.0 / 20.0);
        let law = Law::Knee { start };
        assert_eq!(law.value(0.3), 0.3);
        let x = 1.0;
        let expected = x - (x - start).powi(2) / (4.0 * (1.0 - start));
        assert!((law.value(x) - expected).abs() < 1e-12);
        assert!((law.value(2.0 - start) - 1.0).abs() < 1e-12);
        assert_eq!(law.value(-3.0), -1.0);
        let slope = (law.value(2.0 - start) - law.value(2.0 - start - 1e-6)) / 1e-6;
        assert!(slope.abs() < 1e-5, "it landed with a slope of {slope}");
    }

    #[test]
    fn the_swell_family_lifts_the_quiet_and_lands_the_peaks() {
        // ⛔ **The swell against its formula and its promises**: the odd septic
        // `g·x + (35/8 − 3g)x³ + (3g − 21/4)x⁵ + (15/8 − g)x⁷` with
        // `g = 1.5·(4/3)^(curve/50)`; odd; monotonic; its small-signal gain IS
        // `g` (+1.0, +3.5, +6.0 dB across the travel); full scale in is full
        // scale out, level and without a bend (so a 100 % effect never passes
        // full scale); and the +6 dB of room lands it at 2, 6 dB quieter below.
        for (curve, gain_db) in [(-50.0, 1.02), (0.0, 3.52), (50.0, 6.02)] {
            let power = SWELL_POWER * SWELL_SPREAD.powf(curve / 50.0);
            for room in [1.0_f64, 2.0] {
                let law = Law::Swell { power, room };
                let small = law.value(1e-6) / 1e-6;
                let expected_db = gain_db - 20.0 * room.log10();
                assert!(
                    (20.0 * small.log10() - expected_db).abs() < 0.02,
                    "curve {curve}, room {room}: the quiet parts came up {:.2} dB",
                    20.0 * small.log10()
                );
                let mut last = 0.0;
                let mut step = 0.0;
                while step <= room * 1.5 {
                    let value = law.value(step);
                    assert!(value >= last - 1e-15, "not monotonic at {step}");
                    assert!(value <= 1.0 + 1e-15, "passed full scale at {step}");
                    assert_eq!(law.value(-step), -value);
                    if step < room {
                        let u = step / room;
                        let expected = power * u
                            + (4.375 - 3.0 * power) * u.powi(3)
                            + (3.0 * power - 5.25) * u.powi(5)
                            + (1.875 - power) * u.powi(7);
                        assert!((value - expected).abs() < 1e-12);
                    }
                    last = value;
                    step += 0.01;
                }
                assert!((law.value(room) - 1.0).abs() < 1e-12);
                // ⛔ Level and unbent at the landing: the flat line joins it.
                let h = 1e-4;
                let slope = (law.value(room) - law.value(room - h)) / h;
                assert!(slope.abs() < 1e-3, "it landed with a slope of {slope}");
            }
        }
        // ⚠ And the family's limit is past the control's reach: at 2.1875 the
        // slope just touches zero inside, beyond it the curve would turn back.
        let edge = swell_coefficients(SWELL_POWER * SWELL_SPREAD);
        assert!(edge[0] < 2.1875);
    }

    /// The worst non-harmonic component of `signal` against its fundamental,
    /// through a Blackman-Harris window.
    fn worst_alias_db(signal: &[f64], fundamental_hz: f64) -> f64 {
        use crate::complex::Complex;
        let size = 32_768.min(signal.len());
        let mut spectrum: Vec<Complex> = (0..size)
            .map(|n| {
                Complex::new(
                    signal[n] * crate::fft::Window::BlackmanHarris.value(n, size),
                    0.0,
                )
            })
            .collect();
        crate::fft::transform(&mut spectrum);
        #[allow(clippy::cast_precision_loss)]
        let bin_hz = GATE_RATE / size as f64;
        let mut fundamental = 0.0_f64;
        let mut worst = 0.0_f64;
        for (index, value) in spectrum.iter().enumerate().take(size / 2) {
            #[allow(clippy::cast_precision_loss)]
            let frequency = index as f64 * bin_hz;
            if !(100.0..=20_000.0).contains(&frequency) {
                continue;
            }
            let harmonic = frequency / fundamental_hz;
            let distance = (harmonic - harmonic.round()).abs() * fundamental_hz;
            if (harmonic - 1.0).abs() < 0.01 {
                fundamental = fundamental.max(value.abs());
            } else if distance > 150.0 {
                worst = worst.max(value.abs());
            }
        }
        level::to_db(worst / fundamental.max(1e-30))
    }

    #[test]
    fn the_new_curves_keep_their_aliases_under_ninety_decibels_at_the_default_oversampling() {
        // ⛔⛔ **TASK-641's Verify**: aliasing under −90 dB at the default
        // oversampling (4×), a 3.1 kHz tone driven 12 dB into each new curve —
        // the swell at both ends of its family and with its room, in one band
        // and in three, the rounded knee, and Slam's crush. ⚠ 3.1 kHz because
        // at 3 kHz into 48 kHz every fold lands on a harmonic and the probe
        // finds nothing however broken the shaper is.
        let tone = 3_100.0;
        for (name, settings) in [
            (
                "swell −50",
                vec![(clipper::MODE, 1.0), (clipper::CURVE, -50.0)],
            ),
            ("swell 0", vec![(clipper::MODE, 1.0)]),
            (
                "swell +50",
                vec![(clipper::MODE, 1.0), (clipper::CURVE, 50.0)],
            ),
            (
                "swell with room",
                vec![(clipper::MODE, 1.0), (clipper::INTERNAL_HEADROOM, 1.0)],
            ),
            (
                "swell in bands",
                vec![(clipper::MODE, 1.0), (clipper::BANDS, 1.0)],
            ),
            ("rounded knee", vec![(clipper::KNEE_WIDTH, 6.0)]),
            (
                "slam",
                vec![
                    (clipper::MODE, 2.0),
                    (clipper::SQUASH, 50.0),
                    (clipper::GRIT, 40.0),
                    (clipper::KNEE, 2.0),
                ],
            ),
        ] {
            let mut all = settings.clone();
            all.push((clipper::DRIVE, 12.0));
            let mut device = clipper_with(&all);
            let input = sine(tone, 1.0, 49_152, GATE_RATE);
            let output = render(&mut device, &input, 480);
            let worst = worst_alias_db(&output[16_384..], tone);
            assert!(worst < -90.0, "{name}: aliases at {worst:.1} dB");
        }
    }

    #[test]
    fn the_swell_through_the_device_is_its_curve() {
        // ⛔ **The curve the device applies, measured against the formula**: a
        // tone at each level comes out with the fundamental and the third
        // harmonic the law's own Fourier series says — `bₖ = (2/N)·Σ S(A·sin θ)·sin kθ`
        // over one cycle, computed here from `Law::value`.
        let law = Law::Swell {
            power: SWELL_POWER * SWELL_SPREAD.powf(0.5),
            room: 1.0,
        };
        let series = |amplitude: f64, harmonic: f64| {
            let steps = 4_096;
            let mut sum = 0.0;
            for n in 0..steps {
                #[allow(clippy::cast_precision_loss)]
                let theta = core::f64::consts::TAU * n as f64 / f64::from(steps);
                sum += law.value(amplitude * theta.sin()) * (harmonic * theta).sin();
            }
            (2.0 * sum / f64::from(steps)).abs()
        };
        for amplitude in [0.1, 0.5, 0.95] {
            let mut device = clipper_with(&[(clipper::MODE, 1.0), (clipper::CURVE, 25.0)]);
            let output = render(
                &mut device,
                &sine(1_000.0, amplitude, 48_000, GATE_RATE),
                480,
            );
            let settled = &output[24_000..];
            for harmonic in [1.0, 3.0] {
                let measured = magnitude_at(settled, 1_000.0 * harmonic, GATE_RATE);
                let expected = series(amplitude, harmonic);
                assert!(
                    (measured - expected).abs() < expected.max(1e-4) * 0.02 + 2e-5,
                    "at {amplitude}, harmonic {harmonic}: {measured:.6} against {expected:.6}"
                );
            }
        }
    }

    #[test]
    fn three_bands_sum_flat_and_shape_apart() {
        // ⛔ A quiet tone (no shaping to speak of) through three bands comes out
        // at the swell's small-signal gain at every frequency — the split sums
        // flat — and a loud low note no longer squeezes a quiet high one, which
        // is what shaping the bands apart is for.
        let power = SWELL_POWER;
        for freq in [80.0, 250.0, 1_000.0, 2_500.0, 8_000.0] {
            let mut device = clipper_with(&[(clipper::MODE, 1.0), (clipper::BANDS, 1.0)]);
            let measured = crate::testing::measure_db_at_level(&mut device, freq, GATE_RATE, -60.0);
            assert!(
                (measured - 20.0 * power.log10()).abs() < 0.3,
                "at {freq} Hz three bands read {measured:.2} dB"
            );
        }
        let high_through = |bands: f64| {
            let mut device = clipper_with(&[(clipper::MODE, 1.0), (clipper::BANDS, bands)]);
            let low = sine(60.0, 0.9, 48_000, GATE_RATE);
            let high = sine(6_000.0, 0.02, 48_000, GATE_RATE);
            let input: Vec<f64> = low.iter().zip(&high).map(|(a, b)| a + b).collect();
            let output = render(&mut device, &input, 480);
            magnitude_at(&output[24_000..], 6_000.0, GATE_RATE)
        };
        assert!(
            high_through(1.0) > high_through(0.0) * 1.3,
            "three bands did not free the quiet high note"
        );
    }

    #[test]
    fn slam_attacks_in_about_a_millisecond_and_releases_over_seconds() {
        // ⛔ **The level-crusher's ballistics, measured**: a step into it is
        // brought down within a few milliseconds (1.3 ms attack); when it
        // stops, the reduction lets go over the slow release — 1.7 s lightly
        // driven, much longer driven hard — and Fast halves it.
        let release_after = |squash: f64, fast: f64| {
            let mut device = clipper_with(&[
                (clipper::MODE, 2.0),
                (clipper::SQUASH, squash),
                (clipper::RELEASE, fast),
                (clipper::CHANNEL_LINK, 100.0),
            ]);
            let tone = sine(200.0, 0.5, 48_000, GATE_RATE);
            let _ = render(&mut device, &tone, 480);
            let start = -device.reduction_db().expect("slam reduces");
            // ⚠ 0.85 s of silence: half the slow time, the whole fast one.
            let _ = render(&mut device, &vec![0.0; 40_800], 480);
            let end = -device.reduction_db().expect("slam reduces");
            (start, end / start)
        };
        let (light, light_left) = release_after(0.0, 0.0);
        assert!(
            light > 3.0 && light < SLAM_SATURATES_AT_DB,
            "a light squash took {light:.2} dB"
        );
        // e^(−0.5) of it left after half its 1.7 s time constant, lightly driven.
        assert!(
            (light_left - (-0.5_f64).exp()).abs() < 0.05,
            "lightly driven, {light_left:.3} of it was left"
        );
        let (_, fast_left) = release_after(0.0, 1.0);
        assert!(
            (fast_left - (-1.0_f64).exp()).abs() < 0.05,
            "fast, {fast_left:.3} of it was left"
        );
        assert!(fast_left < light_left - 0.15, "fast left {fast_left:.3}");
        let (hard, hard_left) = release_after(100.0, 0.0);
        assert!(hard > 20.0, "a full squash took only {hard:.2} dB");
        assert!(
            hard_left > light_left + 0.15,
            "driven hard the release did not stretch: {hard_left:.3} against {light_left:.3}"
        );

        // ⛔ The attack, by its time constant: a steady level stepped in from
        // silence has 1 − e⁻¹ of its reduction 1.3 ms later (62 samples).
        let step = vec![0.5; 48_000];
        let mut settled = clipper_with(&[(clipper::MODE, 2.0), (clipper::SQUASH, 60.0)]);
        let _ = render(&mut settled, &step, 480);
        let target = -settled.reduction_db().expect("slam reduces");
        let mut device = clipper_with(&[(clipper::MODE, 2.0), (clipper::SQUASH, 60.0)]);
        let _ = render(&mut device, &step[..62], 62);
        let early = -device.reduction_db().expect("slam reduces");
        let fraction = early / target;
        assert!(
            (fraction - (1.0 - (-1.0_f64).exp())).abs() < 0.05,
            "1.3 ms in it had {fraction:.3} of its {target:.2} dB"
        );
    }

    #[test]
    fn slam_grit_drives_the_output_stage_and_the_high_cut_darkens_it() {
        let harmonics = |grit: f64, cut: f64| {
            let mut device = clipper_with(&[
                (clipper::MODE, 2.0),
                (clipper::SQUASH, 40.0),
                (clipper::GRIT, grit),
                (clipper::HIGH_CUT, cut),
            ]);
            let output = render(&mut device, &sine(500.0, 0.5, 48_000, GATE_RATE), 480);
            let settled = &output[24_000..];
            (
                magnitude_at(settled, 1_500.0, GATE_RATE) / magnitude_at(settled, 500.0, GATE_RATE),
                magnitude_at(settled, 7_500.0, GATE_RATE),
            )
        };
        let (clean, _) = harmonics(0.0, 20_000.0);
        let (gritty, bright) = harmonics(80.0, 20_000.0);
        let (_, dark) = harmonics(80.0, 2_000.0);
        assert!(gritty > clean * 5.0, "grit made {gritty} against {clean}");
        assert!(dark < bright * 0.1, "the high cut left {dark} of {bright}");
    }

    #[test]
    fn slam_links_its_channels_by_the_control() {
        let right_reduction = |link: f64| {
            let mut device = clipper_with(&[
                (clipper::MODE, 2.0),
                (clipper::SQUASH, 60.0),
                (clipper::CHANNEL_LINK, link),
            ]);
            let loud = sine(300.0, 0.5, 24_000, GATE_RATE);
            let quiet = sine(300.0, 0.001, 24_000, GATE_RATE);
            let _ = render_stereo(&mut device, &loud, &quiet, 480);
            device.extra[1].reduction
        };
        assert!(right_reduction(0.0) < 1.0);
        assert!(right_reduction(100.0) > 10.0);
    }

    #[test]
    fn slam_at_its_defaults_is_the_two_knob_edition() {
        // ⛔ The crusher with its extra controls at their defaults: the slow
        // release, the high cut open (out exactly), the mix full.
        let spec = registry::find("clipper").expect("in the roster");
        assert_eq!(spec.params[clipper::RELEASE].default, 0.0);
        assert_eq!(
            spec.params[clipper::HIGH_CUT].default,
            spec.params[clipper::HIGH_CUT].max
        );
        assert_eq!(spec.params[clipper::MIX].default, 100.0);
        let device = clipper_with(&[(clipper::MODE, 2.0)]);
        assert!(device.settings().high_cut.is_none());
    }

    #[test]
    fn the_clip_mode_at_its_defaults_is_the_clipper_it_always_was() {
        // ⚠ Back-compat: a project from before TASK-641 has none of the new
        // controls and must sound as it did — the hard knee, no law.
        let device = clipper_with(&[]);
        let set = device.settings();
        assert_eq!(set.mode, Mode::Clip);
        assert!(set.law.is_none());
        assert!(!set.three_bands && set.high_cut.is_none());
        assert!(device.reduction_db().is_none());
    }
}
