//! `Wavelyne Limiter` — the true-peak limiter and mastering maximizer (TASK-624: the eight
//! algorithms, the links apart, true peak to 32×, unity gain, the loudness meter, dither, the DC
//! filter, the multiband mode, delta and an outside key).
//!
//! ## ⛔⛔ The design-arounds it is built to (the patents check, M12–M14)
//!
//! - **D6, one gain path** ([`envelope`]): the true-peak detector on the input, one sliding-window
//!   minimum over the look-ahead, one envelope (its transient and release recoveries both read
//!   that one held gain), one ramp, one gain on the delayed input. ⛔ Never a gain whose delayed
//!   output is searched again for a second, faster gain. The only thing after the gain is a
//!   static clipper with no delay line and no gain of its own.
//! - **D6b, the multiband mode**: each band's gain from its own INPUT split (its detector hearing
//!   the other bands' input splits by the Separation), the bands summed, then the static
//!   oversampled clipper as the final guard. ⛔ No look-ahead gain over the summed bands.
//!   ⚠ **Its honest limit**: at no Separation the five gains are one and the ceiling holds as the
//!   wideband limiter's does; apart, the bands can sum over it, and a clip then a band-limit
//!   rings past the level it clipped at — so the guard sits `2.2·√separation` dB under the
//!   ceiling (measured: programme held by BS.1770 at 25, 50 and 100 %, at a few tenths of a
//!   decibel of loudness), samples are held exactly, and the test set's pathological signals can
//!   still ring a little over (`with_separation_the_guard_holds_the_sum` prints them). A joint
//!   solution over the bands is the reference's way and waits on the attorney (D6b).
//! - **D7, the algorithms**: the producer picks one of eight fixed envelope laws. ⛔ Nothing makes
//!   several candidate envelopes and scores them against a model of hearing.
//!
//! ## ⛔⛔ Its detector and its hold are the studio's — TASK-411
//!
//! *"The name stays, the better DSP goes inside"* (the owner, 2026-11-04). The detector is the
//! BS.1770 meter's interpolator (`wavelyne_studio::loudness::TruePeak`) at the panel's factor —
//! 4× is the meter's own, tap for tap, and 8×, 16× and 32× read every point it reads and more —
//! aimed 0.02 dB under the ceiling, the needed gain held from the first sample a between-sample
//! peak is made of to the last (the look-ahead and the interpolator's eleven-sample span) and
//! ramped down over the look-ahead less that span, so it is down before the first of those
//! samples comes out. ⚠ 1× reads the samples alone and 2× the points halfway between them: the
//! sample-peak and the halfway domains, for a producer who asks for them.
//!
//! ## ⛔ Old projects sound as they did
//!
//! Every control past `delta` is appended, and its default is the limiter as it was: full links,
//! no attack, no unity gain, no DC filter, no requantisation, wideband. The algorithms' first
//! three are the three characters it had, at their indices, with their law to the bit
//! (`the_three_old_characters_render_as_they_always_did`).
//!
//! ## ⛔ The multiband split is the crate's one crossover (`crate::crossover`)
//!
//! Five bands on four fourth-order Linkwitz-Riley corners: in **minimum** phase the tree with its
//! all-pass corrections (`crossover::Tree`, the five summing to an all-pass of the input, no
//! latency — the same bits the limiter's own tree had); in **linear** phase the same magnitudes
//! as zero-phase gains on a frame's bins (`crossover::BandFrames`, `Wavelyne Multiband`'s), the
//! five summing to the input itself one frame (about 85 ms) late. ⛔ Never a crossover of its
//! own (the integration follow-ups, 2026-11-14; `never_two_of_the_same`).

mod detector;
mod envelope;
#[cfg(test)]
mod tests;

use super::{
    coefficient, gain_reduction_db, hold_finite, key_sample, ms_to_samples, MAX_LOOKAHEAD_MS,
};
use crate::crossover::{
    band_curve, linear_frame, BandFrames, CurveShape, FrameWork, Slope, Tree, MAX_BANDS,
    MAX_CORNERS,
};
use crate::device::{identity_seed, Block, DeviceSpec, StockDevice, CHANNELS, READINGS};
use crate::devices::{DryPath, Params, Smoothed};
use crate::dither::{Noise, Requantiser, Shaping};
use crate::filter::DcBlocker;
use crate::level;
use crate::oversample::Oversampler;
use crate::rng;
use crate::shaper::Curve;
use detector::{Detector, FACTORS};
use envelope::{Law, Pair, Voicing, MAX_HOLD_MS, VOICINGS};
use wavelyne_studio::loudness::{LoudnessMeter, TruePeak};

// `Wavelyne Limiter`'s control indices, in panel order. ⛔ Never reordered: a project keeps its
// controls by position.
/// The true-peak ceiling.
pub(super) const CEILING: usize = 0;
/// Input gain.
pub(super) const GAIN: usize = 1;
/// Release.
pub(super) const RELEASE: usize = 2;
/// Look-ahead.
pub(super) const LOOKAHEAD: usize = 3;
/// The algorithm ([`VOICINGS`]).
pub(super) const CHARACTER: usize = 4;
/// The factor the true peak is read at ([`FACTORS`]).
pub(super) const OVERSAMPLE: usize = 5;
/// Listen to what was removed.
pub(super) const DELTA: usize = 6;
/// How soon the release stage engages.
pub(super) const ATTACK: usize = 7;
/// How much each channel's transient stage hears the other.
pub(super) const TRANSIENT_LINK: usize = 8;
/// How much each channel's release stage hears the other.
pub(super) const RELEASE_LINK: usize = 9;
/// The output lowered by the gain, to hear the limiting at the input's level.
pub(super) const UNITY_GAIN: usize = 10;
/// The DC-offset filter on the input.
pub(super) const DC_FILTER: usize = 11;
/// The word length the output is requantised to ([`BIT_DEPTHS`]).
pub(super) const BIT_DEPTH: usize = 12;
/// Which dither.
pub(super) const DITHER: usize = 13;
/// Where the requantisation noise is moved.
pub(super) const NOISE_SHAPING: usize = 14;
// ⚠ The next three are the face's to read (the target, the scale and the view it draws the
// meter in): the DSP never needs them, and they are named here so the index test holds them.
/// The loudness the meter is read against (the face's).
#[allow(dead_code)]
pub(super) const LOUDNESS_TARGET: usize = 15;
/// The meter's scale (the face's).
#[allow(dead_code)]
pub(super) const LOUDNESS_SCALE: usize = 16;
/// Absolute or relative to the target (the face's).
#[allow(dead_code)]
pub(super) const LOUDNESS_VIEW: usize = 17;
/// Run, pause or reset the loudness meter.
pub(super) const METER: usize = 18;
/// The meter starts again when playback does.
pub(super) const AUTO_RESET: usize = 19;
/// The multiband mode.
pub(super) const MULTIBAND: usize = 20;
/// The first of the four crossovers.
pub(super) const CROSSOVER_1: usize = 21;
/// The first of the five band gains.
pub(super) const BAND_GAIN_1: usize = CROSSOVER_1 + CROSSOVERS;
/// The first of the five band priorities.
pub(super) const BAND_PRIORITY_1: usize = BAND_GAIN_1 + BANDS;
/// How much each band's detector hears only its own band.
pub(super) const SEPARATION: usize = BAND_PRIORITY_1 + BANDS;
/// One band alone.
pub(super) const BAND_SOLO: usize = SEPARATION + 1;
/// A band's gain lifts its priority with it.
pub(super) const PRIORITY_LINK: usize = BAND_SOLO + 1;
/// ⛔ The integration follow-ups (2026-11-14), appended: the multiband split's phase — minimum
/// (the tree, no latency) or linear (zero-phase bands, a frame late).
pub(super) const CROSSOVER_PHASE: usize = PRIORITY_LINK + 1;

/// How many bands the multiband mode splits into.
pub(super) const BANDS: usize = 5;
/// How many crossovers that takes.
pub(super) const CROSSOVERS: usize = BANDS - 1;
/// ⚠ The smallest ratio between two neighbouring crossovers: dragged past each other, they stop.
const MIN_SPREAD: f64 = 1.05;
/// ⛔ The split's slope: fourth-order Linkwitz-Riley, what the multiband mode always had.
const SLOPE: Slope = Slope::TwentyFour;

/// ⛔ The corners in order, each at least [`MIN_SPREAD`] above the last and under Nyquist.
pub(super) fn ordered(corners: [f64; CROSSOVERS], sample_rate: f64) -> [f64; CROSSOVERS] {
    let top = sample_rate * 0.45;
    let mut out = corners;
    for index in 0..CROSSOVERS {
        let floor = if index == 0 {
            10.0
        } else {
            out[index - 1] * MIN_SPREAD
        };
        out[index] = out[index].max(floor).min(top);
    }
    out
}

/// The word lengths the Bit Depth selector offers after Off, in its order.
const BIT_DEPTHS: [u32; 7] = [24, 22, 20, 18, 16, 12, 8];

/// ⛔ How far under the ceiling the gain aims, dB — the studio's margin, for what a gain changing
/// under the interpolator's taps adds between samples (TASK-411).
const CEILING_MARGIN_DB: f64 = 0.02;

/// The factor the static clippers (Dense's pre-clip, the multiband guard) run at.
const CLIP_FACTOR: usize = 4;

/// ⚠ Dense's pre-clip: linear to the ceiling, then a soft curve that never passes this many dB
/// over it — the envelope after it takes the rest.
const PRE_CLIP_HEADROOM_DB: f64 = 3.0;

/// ⚠ The multiband guard: linear to this many dB under its top, then a soft curve into it.
const GUARD_KNEE_DB: f64 = 0.5;

/// ⚠ How far under the ceiling the guard's top sits at full Separation, dB (`× √separation`).
const GUARD_MARGIN_DB: f64 = 2.2;

/// The DC filter's corner, Hz — the crate's DC blocker, where every other device has it.
const DC_HZ: f64 = 5.0;

/// ⚠ The multiband mode's release across the bands, low to high, at full Separation: the lows
/// let go slower than the highs. At no Separation every band releases alike (`spread^separation`),
/// so the five gains are one and the sum holds the ceiling as the wideband limiter does.
const BAND_RELEASE_SPREAD: [f64; BANDS] = [2.0, 1.4, 1.0, 0.7, 0.5];

/// The domains the dither streams are drawn from, one a channel.
const DITHER_DOMAINS: [&str; CHANNELS] = ["fx/limiter/dither/left", "fx/limiter/dither/right"];

/// ⛔ **The seed a limiter's dither is drawn from**: the project's, with the instance's own
/// identity folded in — so two limiters in one project draw two noises (the integration
/// follow-ups, 2026-11-14), and one limiter draws the same noise on every render. ⚠ An identity
/// of zero is the project's seed itself: the noise every limiter drew before.
fn dither_seed(project: u64, identity: u64) -> u64 {
    project ^ identity.wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

/// What the static clipper does this block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Clipping {
    /// Nothing: no clipper, no latency.
    None,
    /// Dense's soft pre-clip, before the detector and the line.
    Before,
    /// The multiband mode's hard guard at the ceiling, after the sum.
    Guard,
}

/// ⛔ The static soft clip: linear up to `knee`, then `tanh` into `top`, never past it.
fn soft_clip(x: f64, knee: f64, top: f64) -> f64 {
    let magnitude = x.abs();
    if magnitude <= knee {
        return x;
    }
    let span = top - knee;
    if span <= 0.0 {
        return x.clamp(-top, top);
    }
    (span.mul_add(Curve::Tanh.evaluate((magnitude - knee) / span), knee)).copysign(x)
}

/// The knee an algorithm limits through, as levels against the target: where it starts and
/// where it ends.
#[derive(Clone, Copy, Debug)]
struct Knee {
    /// Its width, dB; zero is none.
    db: f64,
    /// Its start and end as ratios of the target (`∓ half its width`).
    start: f64,
    end: f64,
}

/// ⛔ **The needed gain for a true peak**: `target ÷ peak` over the target, through the one gain
/// computer's knee (at an infinite ratio, so the output never passes the target) where the
/// algorithm has one; one under it. ⚠ Past the knee the curve at an infinite ratio IS
/// `target ÷ peak`, so the logarithms are taken only inside it — they were ten a sample in the
/// multiband mode, every sample it limited.
fn needed(peak: f64, target: f64, knee: Knee) -> f64 {
    if knee.db <= 0.0 {
        return if peak > target { target / peak } else { 1.0 };
    }
    if peak <= target * knee.start {
        return 1.0;
    }
    if peak >= target * knee.end {
        return target / peak;
    }
    let reduction = gain_reduction_db(
        level::to_db(peak),
        level::to_db(target),
        f64::INFINITY,
        knee.db,
    );
    level::from_db(reduction).min(1.0)
}

/// Everything the panel says, read once a block.
#[derive(Clone, Copy, Debug)]
struct Settings {
    /// The look-ahead in samples.
    lookahead: usize,
    /// The detector's factor's index.
    choice: usize,
    delta: bool,
    dc: bool,
    multiband: bool,
    /// The multiband split in linear phase (only ever with `multiband`).
    linear: bool,
    clipping: Clipping,
    law: Law,
    band_laws: [Law; BANDS],
    /// The multiband detectors' priority weights.
    weights: [f64; BANDS],
    /// `0 ..= 1`.
    separation: f64,
    /// A soloed band.
    solo: Option<usize>,
    /// The algorithm's knee.
    knee: Knee,
}

/// `Wavelyne Limiter` — the true-peak limiter. See the module's note.
pub(crate) struct Limiter {
    /// Its controls.
    params: Params,
    /// ⛔ The true-peak detectors — per channel, each holding its interpolator at every factor
    /// ([`FACTORS`]), all built here so the selector never allocates.
    detectors: [Detector; CHANNELS],
    /// The multiband mode's, per band.
    band_detectors: [[Detector; CHANNELS]; BANDS],
    /// The selector position the detectors were last run at.
    active_choice: usize,
    /// Whether the multiband path ran the last block.
    active_multiband: bool,
    /// What the clippers did the last block.
    active_clipping: Clipping,
    /// Whether the DC filter ran the last block.
    active_dc: bool,
    /// The look-ahead line — per channel, because it is memory.
    delay: [DryPath; CHANNELS],
    /// The multiband mode's lines, per band.
    band_delay: [[DryPath; CHANNELS]; BANDS],
    /// ⛔ The reference delta is taken against: the input (after the gain and the DC filter;
    /// in the multiband mode its five bands at unity), delayed to the output.
    reference: [DryPath; CHANNELS],
    /// ⚠ An outside key delayed by Dense's pre-clip, so it stays level with the audio.
    key_align: [DryPath; CHANNELS],
    /// ⚠ The guard's way round when the bands share one gain: a delay as long as its round trip.
    guard_bypass: [DryPath; CHANNELS],
    /// The wideband envelope.
    envelope: Pair,
    /// The multiband mode's, per band.
    band_envelopes: [Pair; BANDS],
    /// ⛔ The multiband split in minimum phase, per channel — the audio's and an outside key's
    /// (`crate::crossover`'s tree). ⚠ In linear phase the key still splits here, a frame late
    /// ([`Self::key_align`]): a detector reads a band's level, which the two phases share.
    trees: [Tree; CHANNELS],
    key_trees: [Tree; CHANNELS],
    /// The corners the trees and the linear curves were laid at, ordered.
    tree_corners: Option<[f64; CROSSOVERS]>,
    curves_for: Option<[f64; CROSSOVERS]>,
    /// ⛔ The multiband split in linear phase: both channels through one frame's transform
    /// (`crate::crossover::BandFrames`, `Wavelyne Multiband`'s), the bands' zero-phase gains
    /// in `curves`, the spectra worked in `frame_work`. All sized at `prepare`.
    frames: BandFrames,
    frame_work: FrameWork,
    curves: [Vec<f64>; MAX_BANDS],
    /// Whether the split ran in linear phase the last block.
    active_linear: bool,
    /// The frame the key's alignment line was last sized for (`provision_linear`).
    key_align_for: Option<usize>,
    /// The DC filter, per channel.
    dc: [DcBlocker; CHANNELS],
    /// The static clippers' oversamplers, per channel.
    clippers: [Oversampler; CHANNELS],
    /// The requantisers, per channel.
    requantisers: [Requantiser; CHANNELS],
    /// The seed the dither was last drawn under ([`dither_seed`]).
    seeded_with: Option<u64>,
    /// ⛔ The instance's identity, folded into the dither's seed ([`Self::set_identity_seed`]).
    identity: u64,
    /// ⛔ The loudness meter on the output (BS.1770-5, EBU Tech 3341 and 3342) — the studio's.
    meter: LoudnessMeter,
    /// The loudest momentary and short-term readings since the meter's reset, LUFS.
    loudest_momentary: f32,
    loudest_short_term: f32,
    /// Whether the transport was rolling the last block.
    was_rolling: bool,
    /// Per-chunk scratch, sized at `prepare`: the reference, the key, the gain, the meter's
    /// samples.
    reference_scratch: [Vec<f64>; CHANNELS],
    key_scratch: [Vec<f64>; CHANNELS],
    gain_scratch: Vec<f64>,
    meter_scratch: [Vec<f32>; CHANNELS],
    /// Smoothed: the input gain, the ceiling and the target under it (linear), unity gain's
    /// blend, and the band gains (linear).
    gain: Smoothed,
    ceiling: Smoothed,
    target: Smoothed,
    unity: Smoothed,
    band_gains: [Smoothed; BANDS],
    /// The deepest gain of the last block, for the trace (dB, zero or less).
    last_reduction_db: f64,
    /// ⛔ TASK-635: each band's deepest gain in the block being run (linear), and the last
    /// block's in dB for the face's gain-over-frequency picture — `band_readings`.
    band_deepest: [f64; BANDS],
    last_band_db: [f64; BANDS],
    /// The rate and block it was prepared at.
    sample_rate: f64,
    max_block: usize,
}

impl Limiter {
    /// ⛔ **The instance's identity, as one seed** — folded into the dither's ([`dither_seed`]),
    /// so two limiters in one project draw different noise. The dither starts again from it on the
    /// next block.
    ///
    /// ⛔ The device's project identity reaches it through `StockDevice::set_identity`
    /// (`Wavelyne Channel Strip`'s, TASK-629), which `identity_seed` folds into this one number;
    /// an identity of zero is the project's dither, as before.
    pub(crate) fn set_identity_seed(&mut self, identity: u64) {
        self.identity = identity;
        self.seeded_with = None;
    }

    /// A new one at its defaults. ⚠ Builds every detector and its buffers, so it allocates: off
    /// the audio thread, as every device is built.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        let mut limiter = Self {
            params: Params::new(spec),
            detectors: core::array::from_fn(|_| Detector::new()),
            band_detectors: core::array::from_fn(|_| core::array::from_fn(|_| Detector::new())),
            active_choice: 0,
            active_multiband: false,
            active_clipping: Clipping::None,
            active_dc: false,
            delay: core::array::from_fn(|_| DryPath::default()),
            band_delay: core::array::from_fn(|_| core::array::from_fn(|_| DryPath::default())),
            reference: core::array::from_fn(|_| DryPath::default()),
            key_align: core::array::from_fn(|_| DryPath::default()),
            guard_bypass: core::array::from_fn(|_| DryPath::default()),
            envelope: Pair::default(),
            band_envelopes: core::array::from_fn(|_| Pair::default()),
            trees: core::array::from_fn(|_| Tree::default()),
            key_trees: core::array::from_fn(|_| Tree::default()),
            tree_corners: None,
            curves_for: None,
            frames: BandFrames::default(),
            frame_work: FrameWork::default(),
            curves: core::array::from_fn(|_| Vec::new()),
            active_linear: false,
            key_align_for: None,
            dc: [DcBlocker::default(); CHANNELS],
            clippers: core::array::from_fn(|_| Oversampler::new(CLIP_FACTOR, 1)),
            requantisers: DITHER_DOMAINS.map(|domain| Requantiser::new(rng::stream(0, domain))),
            seeded_with: None,
            identity: 0,
            meter: LoudnessMeter::new(48_000.0),
            loudest_momentary: wavelyne_studio::util::FLOOR_DB,
            loudest_short_term: wavelyne_studio::util::FLOOR_DB,
            was_rolling: false,
            reference_scratch: core::array::from_fn(|_| Vec::new()),
            key_scratch: core::array::from_fn(|_| Vec::new()),
            gain_scratch: Vec::new(),
            meter_scratch: core::array::from_fn(|_| Vec::new()),
            gain: Smoothed::glide(1.0),
            ceiling: Smoothed::glide(1.0),
            target: Smoothed::glide(1.0),
            unity: Smoothed::glide(0.0),
            band_gains: [Smoothed::glide(1.0); BANDS],
            last_reduction_db: 0.0,
            band_deepest: [1.0; BANDS],
            last_band_db: [0.0; BANDS],
            sample_rate: 48_000.0,
            max_block: 0,
        };
        limiter.prepare(48_000.0, 512);
        limiter
    }

    /// The selector's position, in range.
    fn choice(&self) -> usize {
        self.params.index_at(OVERSAMPLE).min(FACTORS.len() - 1)
    }

    /// The algorithm.
    fn voicing(&self) -> Voicing {
        VOICINGS[self.params.index_at(CHARACTER).min(VOICINGS.len() - 1)]
    }

    /// What the static clipper does, from the panel.
    fn clipping(&self) -> Clipping {
        if self.params.on(MULTIBAND) {
            Clipping::Guard
        } else if self.voicing().pre_clip {
            Clipping::Before
        } else {
            Clipping::None
        }
    }

    /// ⛔ **The look-ahead, in samples** — the panel's, and never under the interpolator's span
    /// and one: a between-sample peak is made of the samples either side of it, and every one of
    /// them has to be turned down.
    fn lookahead(&self) -> usize {
        ms_to_samples(self.params.get(LOOKAHEAD), self.sample_rate).max(TruePeak::SPAN + 1)
    }

    /// The static clippers' delay, in samples.
    fn clipper_latency(&self) -> usize {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = self.clippers[0].latency_samples().round() as usize;
        samples
    }

    /// Whether the multiband split runs in linear phase. ⚠ And only with its bank built
    /// ([`Self::provision_linear`]), so the split never runs on rings it does not have and its
    /// latency is never declared for a frame that is not there.
    fn linear(&self) -> bool {
        self.params.on(MULTIBAND)
            && self.params.index_at(CROSSOVER_PHASE) == 1
            && self.frames.latency() > 0
    }

    /// ⛔⛔ **The linear-phase split's bank, held only while Crossover Phase asks for it** —
    /// TASK-679D's RAM rule. About 0.75 MB at 48 kHz (the frame's rings for two lanes and every
    /// band, its planned transform, its spectra, the band curves, and the key's alignment line
    /// sized for a frame), which every limiter held in Minimum phase too — and every master builds
    /// one. Built when Linear is chosen, at the rate's frame, and let go when it is not.
    ///
    /// ⚠ **Allocates and frees**: called by `prepare` and by `set_param` for Crossover Phase only,
    /// which [`StockDevice::param_is_realtime`] keeps off the audio thread (the graph builds the
    /// device fresh when it moves, as an instrument whose controls changed is built).
    fn provision_linear(&mut self) {
        let frame = if self.params.index_at(CROSSOVER_PHASE) == 1 {
            linear_frame(self.sample_rate)
        } else {
            0
        };
        if self.frames.latency() == frame && self.key_align_for == Some(frame) {
            return;
        }
        if frame == 0 {
            self.frames = BandFrames::default();
            self.frame_work = FrameWork::default();
            self.curves = core::array::from_fn(|_| Vec::new());
        } else {
            self.frames = BandFrames::new(frame, CHANNELS);
            self.frame_work = FrameWork::new(frame);
            self.curves = core::array::from_fn(|_| vec![0.0; frame / 2 + 1]);
        }
        self.curves_for = None;
        let clipper = self.clipper_latency();
        for path in &mut self.key_align {
            path.prepare(clipper.max(frame) + 2);
        }
        self.key_align_for = Some(frame);
    }

    /// ⛔ What the split itself delays: a frame in linear phase, nothing in minimum.
    fn split_latency(&self) -> usize {
        if self.linear() {
            self.frames.latency()
        } else {
            0
        }
    }

    /// ⛔ The whole delay: the look-ahead, the static clipper's oversampler when one runs, and
    /// the linear-phase split's frame.
    fn latency(&self) -> usize {
        let clipper = if self.clipping() == Clipping::None {
            0
        } else {
            self.clipper_latency()
        };
        self.lookahead() + clipper + self.split_latency()
    }

    /// The ceiling's linear level, the target under it, the input gain, unity gain's blend and
    /// the band gains, as the panel says.
    fn aims(&self) -> ([f64; 4], [f64; BANDS]) {
        let ceiling_db = self.params.get(CEILING);
        let unity = if self.params.on(UNITY_GAIN) { 1.0 } else { 0.0 };
        let bands =
            core::array::from_fn(|band| level::from_db(self.params.get(BAND_GAIN_1 + band)));
        (
            [
                level::from_db(ceiling_db),
                level::from_db(ceiling_db - CEILING_MARGIN_DB),
                level::from_db(self.params.get(GAIN)),
                unity,
            ],
            bands,
        )
    }

    /// Every smoother aimed at the panel.
    fn aim(&mut self) {
        let ([ceiling, target, gain, unity], bands) = self.aims();
        self.ceiling.set(ceiling);
        self.target.set(target);
        self.gain.set(gain);
        self.unity.set(unity);
        for (smoothed, value) in self.band_gains.iter_mut().zip(bands) {
            smoothed.set(value);
        }
    }

    /// Every smoother at the panel, now.
    fn jump(&mut self) {
        let ([ceiling, target, gain, unity], bands) = self.aims();
        self.ceiling.jump(ceiling);
        self.target.jump(target);
        self.gain.jump(gain);
        self.unity.jump(unity);
        for (smoothed, value) in self.band_gains.iter_mut().zip(bands) {
            smoothed.jump(value);
        }
    }

    /// One law, for a release scaled by `spread`.
    fn law(&self, voicing: Voicing, lookahead: usize, spread: f64) -> Law {
        let rate = self.sample_rate;
        let release_s = self.params.get(RELEASE) / 1_000.0;
        let attack_s = (self.params.get(ATTACK) + voicing.attack_ms) / 1_000.0;
        // ⚠ `× spread` is exact at one: the wideband law is the always-had one to the bit.
        let fast = release_s * voicing.fast * spread;
        let fast_light = coefficient(fast, rate);
        let fast_deep = if voicing.adaptive > 0.0 {
            coefficient(fast * 4.0f64.mul_add(voicing.adaptive, 1.0), rate)
        } else {
            fast_light
        };
        let slow = release_s * voicing.slow * spread;
        Law {
            hold_window: lookahead + 1 + ms_to_samples(voicing.hold_ms, rate),
            ramp_window: lookahead - TruePeak::SPAN,
            shape: voicing.shape,
            fast_light,
            fast_deep,
            slow_attack: coefficient(attack_s, rate),
            slow_release: coefficient(slow, rate),
            transient_link: self.params.get(TRANSIENT_LINK) / 100.0,
            release_link: self.params.get(RELEASE_LINK) / 100.0,
        }
    }

    /// The panel, read once a block.
    fn settings(&self) -> Settings {
        let voicing = self.voicing();
        let lookahead = self.lookahead();
        let separation = self.params.get(SEPARATION) / 100.0;
        let link = self.params.on(PRIORITY_LINK);
        let solo = self.params.index_at(BAND_SOLO);
        Settings {
            lookahead,
            choice: self.choice(),
            delta: self.params.on(DELTA),
            dc: self.params.on(DC_FILTER),
            multiband: self.params.on(MULTIBAND),
            linear: self.linear(),
            clipping: self.clipping(),
            law: self.law(voicing, lookahead, 1.0),
            band_laws: core::array::from_fn(|band| {
                self.law(
                    voicing,
                    lookahead,
                    BAND_RELEASE_SPREAD[band].powf(separation),
                )
            }),
            weights: core::array::from_fn(|band| {
                let gain = if link {
                    self.params.get(BAND_GAIN_1 + band)
                } else {
                    0.0
                };
                level::from_db(self.params.get(BAND_PRIORITY_1 + band) + gain)
            }),
            separation,
            solo: (1..=BANDS).contains(&solo).then(|| solo - 1),
            knee: Knee {
                db: voicing.knee_db,
                start: level::from_db(-0.5 * voicing.knee_db),
                end: level::from_db(0.5 * voicing.knee_db),
            },
        }
    }

    /// The crossovers, as the panel says, in order.
    fn corners(&self) -> [f64; CROSSOVERS] {
        ordered(
            core::array::from_fn(|index| self.params.get(CROSSOVER_1 + index)),
            self.sample_rate,
        )
    }

    /// ⛔ **The split laid at `corners`**: the trees (their state kept — a corner being dragged
    /// does not click) and, for the linear phase, each band's zero-phase gains. Each only when its
    /// corners moved; the curves only when the linear phase reads them. Allocates nothing.
    fn lay_split(&mut self, corners: [f64; CROSSOVERS], linear: bool) {
        let rate = self.sample_rate;
        if self.tree_corners != Some(corners) {
            for tree in self.trees.iter_mut().chain(self.key_trees.iter_mut()) {
                tree.design(&corners, SLOPE, rate);
            }
            self.tree_corners = Some(corners);
        }
        if linear && self.curves_for != Some(corners) {
            let mut padded = [0.0; MAX_CORNERS];
            padded[..CROSSOVERS].copy_from_slice(&corners);
            let frame = self.frames.latency();
            for (index, curve) in self.curves.iter_mut().enumerate().take(BANDS) {
                band_curve(
                    curve,
                    frame,
                    rate,
                    CurveShape::Split {
                        corners: padded,
                        count: CROSSOVERS,
                        index,
                    },
                    SLOPE,
                );
            }
            self.curves_for = Some(corners);
        }
    }

    /// ⛔ The meter's own state follows the panel and the transport: a reset held while Reset is
    /// selected, and on the start of playback when Auto Reset is on.
    fn follow_meter(&mut self, rolling: bool) {
        let started = rolling && !self.was_rolling;
        self.was_rolling = rolling;
        let reset = self.params.index_at(METER) == 2 || (started && self.params.on(AUTO_RESET));
        if reset {
            self.reset_meter();
        }
    }

    /// The meter back to nothing measured.
    fn reset_meter(&mut self) {
        self.meter.reset();
        self.loudest_momentary = wavelyne_studio::util::FLOOR_DB;
        self.loudest_short_term = wavelyne_studio::util::FLOOR_DB;
    }

    /// ⛔ The block's settings into the parts that keep state: a part switched in starts from
    /// silence rather than whatever it held when it was last switched out.
    fn switch(&mut self, settings: &Settings) {
        if settings.choice != self.active_choice {
            // ⚠ The new factor's interpolator brought up to date from the last twelve samples,
            // where a reset would read a silence that was never there.
            for detector in self
                .detectors
                .iter_mut()
                .chain(self.band_detectors.iter_mut().flatten())
            {
                detector.switch_to(settings.choice);
            }
            self.active_choice = settings.choice;
        }
        let split_moved = settings.multiband && settings.linear != self.active_linear;
        if settings.multiband != self.active_multiband || split_moved {
            if settings.multiband {
                // ⚠ The split switched in, or from one phase to the other: every band's state
                // starts from silence rather than another split's.
                for tree in self.trees.iter_mut().chain(self.key_trees.iter_mut()) {
                    tree.reset();
                }
                self.frames.reset();
                for envelope in &mut self.band_envelopes {
                    envelope.reset();
                }
                for line in self.band_delay.iter_mut().flatten() {
                    line.reset();
                }
                for detector in self.band_detectors.iter_mut().flatten() {
                    detector.reset();
                }
            } else {
                self.envelope.reset();
                for line in &mut self.delay {
                    line.reset();
                }
                for detector in &mut self.detectors {
                    detector.reset();
                }
            }
            self.active_multiband = settings.multiband;
            self.active_linear = settings.linear;
        }
        if settings.clipping != self.active_clipping {
            for clipper in &mut self.clippers {
                clipper.reset();
            }
            for line in self
                .key_align
                .iter_mut()
                .chain(self.guard_bypass.iter_mut())
            {
                line.reset();
            }
            self.active_clipping = settings.clipping;
        }
        if settings.dc && !self.active_dc {
            for filter in &mut self.dc {
                filter.reset();
            }
        }
        self.active_dc = settings.dc;
        let lookahead = settings.lookahead;
        for line in self
            .delay
            .iter_mut()
            .chain(self.band_delay.iter_mut().flatten())
        {
            line.set_delay(lookahead);
        }
        // ⚠ The multiband reference is the bands at unity, which the linear split has already
        // delayed by its frame.
        let reference = self.latency() - self.split_latency();
        for line in &mut self.reference {
            line.set_delay(reference);
        }
        // ⚠ An outside key kept level with the audio: past Dense's pre-clip, or past the linear
        // split's frame (the key itself splits in the tree).
        let align = if settings.clipping == Clipping::Before {
            self.clipper_latency()
        } else {
            self.split_latency()
        };
        for line in &mut self.key_align {
            line.set_delay(align);
        }
        if settings.multiband {
            self.lay_split(self.corners(), settings.linear);
        }
        let bits = self.params.index_at(BIT_DEPTH);
        let bits = if bits == 0 {
            0
        } else {
            BIT_DEPTHS[(bits - 1).min(BIT_DEPTHS.len() - 1)]
        };
        let noise = match self.params.index_at(DITHER) {
            0 => None,
            1 => Some(Noise::Triangular),
            _ => Some(Noise::Rectangular),
        };
        let shaping = match self.params.index_at(NOISE_SHAPING) {
            0 => Shaping::Flat,
            1 => Shaping::Gentle,
            2 => Shaping::Steep,
            _ => Shaping::Ear,
        };
        for requantiser in &mut self.requantisers {
            // ⚠ Dither Off still requantises, with no noise: the error stays correlated with
            // the signal, which is what a producer turning it off is asking to hear.
            requantiser.set(
                bits,
                noise.unwrap_or(Noise::Triangular),
                shaping,
                self.sample_rate,
            );
            requantiser.set_undithered(noise.is_none());
        }
    }

    /// ⛔ **One stretch of at most `max_block` frames** through every pass.
    #[allow(clippy::too_many_lines)]
    fn run_chunk(
        &mut self,
        lanes: [&mut [f64]; CHANNELS],
        key: Option<[&[f64]; CHANNELS]>,
        settings: &Settings,
    ) -> f64 {
        let [left, right] = lanes;
        let frames = left.len().min(right.len());
        let mut deepest = 1.0_f64;

        // ── Pass A: the gain and the DC filter; the reference and the key taken. ──
        for index in 0..frames {
            let gain = self.gain.advance();
            self.gain_scratch[index] = gain;
            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let mut sample = lane[index] * gain;
                if settings.dc {
                    sample = self.dc[channel].process(sample);
                }
                lane[index] = sample;
                self.reference_scratch[channel][index] = sample;
                if let Some(key) = key {
                    let keyed = key_sample(key[channel], index) * gain;
                    self.key_scratch[channel][index] = self.key_align[channel].tick(keyed);
                }
            }
        }

        // ── Pass B: Dense's pre-clip, oversampled. ──
        if settings.clipping == Clipping::Before {
            let knee = self.ceiling.now();
            let top = knee * level::from_db(PRE_CLIP_HEADROOM_DB);
            for (clipper, lane) in self.clippers.iter_mut().zip([&mut *left, &mut *right]) {
                // ⚠ The chunk is never longer than the oversampler was built for.
                let _ = clipper.run(&mut lane[..frames], |over| {
                    for sample in over.iter_mut() {
                        *sample = soft_clip(*sample, knee, top);
                    }
                });
            }
        }

        // ── Pass C: the one gain path — wideband, or per band. ──
        let choice = settings.choice;
        let knee = settings.knee;
        if settings.multiband {
            let separation = settings.separation;
            let weights = settings.weights;
            for index in 0..frames {
                let target = self.target.advance();
                // ⚠ Advanced in step; the multiband clamp reads it after the guard.
                self.ceiling.advance();
                let knee_start = target * knee.start;
                let band_gain: [f64; BANDS] =
                    core::array::from_fn(|band| self.band_gains[band].advance());
                let mut gained = [[0.0_f64; CHANNELS]; BANDS];
                let mut required = [[1.0_f64; CHANNELS]; BANDS];
                // ⛔ The split: the tree, or the linear frames (both channels at once).
                let mut splits = [[0.0_f64; MAX_BANDS]; CHANNELS];
                if settings.linear {
                    self.frames.process_pair(
                        [left[index], right[index]],
                        &self.curves,
                        BANDS,
                        &mut self.frame_work,
                        &mut splits,
                    );
                } else {
                    for (tree, (split, lane)) in self
                        .trees
                        .iter_mut()
                        .zip(splits.iter_mut().zip([&*left, &*right]))
                    {
                        tree.split(lane[index], split);
                    }
                }
                for (channel, split) in splits.iter().enumerate() {
                    let mut sensed = *split;
                    if key.is_some() {
                        self.key_trees[channel]
                            .split(self.key_scratch[channel][index], &mut sensed);
                    }
                    // ⚠ The reference: the five at unity (the soloed one alone).
                    self.reference_scratch[channel][index] = match settings.solo {
                        Some(band) => split[band],
                        None => split[..BANDS].iter().sum(),
                    };
                    let mut weighted = [0.0_f64; BANDS];
                    for band in 0..BANDS {
                        gained[band][channel] = split[band] * band_gain[band];
                        // ⚠ What the detector hears is the band's INPUT split at its gain — never
                        // a limited output (D6b) — weighted by its priority. ⚠ A solo changes
                        // what is heard, never what is measured.
                        weighted[band] = sensed[band] * band_gain[band] * weights[band];
                    }
                    let everything: f64 = weighted.iter().sum();
                    for band in 0..BANDS {
                        let heard = separation.mul_add(weighted[band] - everything, everything)
                            / weights[band];
                        #[allow(clippy::cast_possible_truncation)]
                        let peak = self.band_detectors[band][channel].push(
                            heard as f32,
                            choice,
                            knee_start,
                        );
                        required[band][channel] = needed(peak, target, knee);
                    }
                }
                let mut summed = [0.0_f64; CHANNELS];
                for band in 0..BANDS {
                    let gains =
                        self.band_envelopes[band].step(required[band], &settings.band_laws[band]);
                    let heard = settings.solo.is_none_or(|solo| solo == band);
                    for channel in 0..CHANNELS {
                        let delayed = self.band_delay[band][channel].tick(gained[band][channel]);
                        if heard {
                            summed[channel] += delayed * gains[channel];
                        }
                        deepest = deepest.min(gains[channel]);
                        self.band_deepest[band] = self.band_deepest[band].min(gains[channel]);
                    }
                }
                left[index] = summed[0];
                right[index] = summed[1];
            }
        } else {
            for index in 0..frames {
                let target = self.target.advance();
                let ceiling = self.ceiling.advance();
                let knee_start = target * knee.start;
                let mut required = [1.0_f64; CHANNELS];
                for (channel, lane) in [&*left, &*right].into_iter().enumerate() {
                    let sensed = if key.is_some() {
                        self.key_scratch[channel][index]
                    } else {
                        lane[index]
                    };
                    // ⛔ The meter's interpolator reads `f32`, as a print is written. ⚠ Under
                    // `knee_start` no gain is needed, which is what lets it skip (`detector`).
                    #[allow(clippy::cast_possible_truncation)]
                    let peak = self.detectors[channel].push(sensed as f32, choice, knee_start);
                    required[channel] = needed(peak, target, knee);
                }
                let gains = self.envelope.step(required, &settings.law);
                for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                    let delayed = self.delay[channel].tick(lane[index]);
                    // ⚠ The clamp is the sample-peak backstop, not the limiter: with the gain
                    // above it very rarely moves.
                    lane[index] = (delayed * gains[channel]).clamp(-ceiling, ceiling);
                    deepest = deepest.min(gains[channel]);
                }
            }
        }

        // ── Pass D: the multiband guard, oversampled, at the ceiling. ──
        if settings.clipping == Clipping::Guard {
            // ⚠ With no separation and every priority alike, the five bands' detectors hear the
            // same thing through the same law: their gains are one, bit for bit, and the sum is
            // held by the envelope as the wideband limiter's is. The guard would only low-pass
            // what is already held (its round trip rings a little on a step the detector saw
            // whole), so the sum leaves through a plain delay of the same length instead. ⚠ Both
            // paths are always fed, so moving Separation off zero is seamless.
            let shared = settings.separation <= 0.0
                && settings
                    .weights
                    .iter()
                    .all(|weight| weight.to_bits() == settings.weights[0].to_bits());
            // ⚠ Static, but placed by the Separation: a clip then a band-limit rings about 0.8 dB
            // over the level it clipped at, and the further apart the bands, the more the sum
            // comes in over the ceiling for it to clip. Measured (`with_separation_the_guard_holds
            // _the_sum`), the guard sits `GUARD_MARGIN_DB·√separation` under the ceiling: the
            // programme's true peak held, at a few tenths of a decibel of loudness, and only
            // while the bands are apart.
            let top = self.ceiling.now()
                * level::from_db(-GUARD_MARGIN_DB * settings.separation.max(0.0).sqrt());
            let knee = top * level::from_db(-GUARD_KNEE_DB);
            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                // ⚠ Into the key's scratch, which pass C has finished with.
                for (index, sample) in lane[..frames].iter().enumerate() {
                    self.key_scratch[channel][index] = self.guard_bypass[channel].tick(*sample);
                }
                let _ = self.clippers[channel].run(&mut lane[..frames], |over| {
                    for sample in over.iter_mut() {
                        *sample = soft_clip(*sample, knee, top);
                    }
                });
                if shared {
                    lane[..frames].copy_from_slice(&self.key_scratch[channel][..frames]);
                }
            }
        }

        // ── Pass E: unity gain, the requantiser, the meter, delta. ──
        let ceiling = self.ceiling.now();
        for index in 0..frames {
            let blend = self.unity.advance();
            let scale = if blend == 0.0 {
                1.0
            } else {
                blend.mul_add(1.0 / self.gain_scratch[index].max(1e-12) - 1.0, 1.0)
            };
            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let mut limited = lane[index];
                if settings.multiband {
                    limited = limited.clamp(-ceiling, ceiling);
                }
                let out = self.requantisers[channel].process(limited * scale);
                let reference =
                    self.reference[channel].tick(self.reference_scratch[channel][index]);
                #[allow(clippy::cast_possible_truncation)]
                {
                    self.meter_scratch[channel][index] = out as f32;
                }
                lane[index] = if settings.delta {
                    reference * scale - out
                } else {
                    out
                };
            }
        }
        if self.params.index_at(METER) == 0 {
            self.meter.push(
                &self.meter_scratch[0][..frames],
                &self.meter_scratch[1][..frames],
            );
            self.loudest_momentary = self.loudest_momentary.max(self.meter.momentary());
            self.loudest_short_term = self.loudest_short_term.max(self.meter.short_term());
        }
        deepest
    }

    /// ⛔ **One block** — through [`Self::run_chunk`] a stretch at a time, never longer than every
    /// buffer was built for.
    fn run(&mut self, block: &mut Block<'_>, key: Option<[&[f64]; CHANNELS]>) {
        hold_finite(&mut block.lanes);
        let frames = block.frames();
        if frames == 0 || self.max_block == 0 {
            return;
        }
        let context = block.context;
        let seed = dither_seed(context.seed, self.identity);
        if self.seeded_with != Some(seed) {
            for (requantiser, domain) in self.requantisers.iter_mut().zip(DITHER_DOMAINS) {
                requantiser.reset(rng::stream(seed, domain));
            }
            self.seeded_with = Some(seed);
        }
        self.follow_meter(context.rolling);
        self.aim();
        let settings = self.settings();
        self.switch(&settings);
        let [left, right] = &mut block.lanes;
        let mut deepest = 1.0_f64;
        self.band_deepest = [1.0; BANDS];
        let mut start = 0;
        while start < frames {
            let end = (start + self.max_block).min(frames);
            let key_chunk = key
                .map(|lanes| lanes.map(|lane| &lane[start.min(lane.len())..end.min(lane.len())]));
            let gain = self.run_chunk(
                [&mut left[start..end], &mut right[start..end]],
                key_chunk,
                &settings,
            );
            deepest = deepest.min(gain);
            start = end;
        }
        // ⚠ The trace reads the block's deepest gain, converted once here rather than a `log10`
        // every sample (425.1) — so a label at a reduction's peak reads its peak.
        self.last_reduction_db = level::to_db(deepest);
        self.last_band_db = self.band_deepest.map(level::to_db);
    }
}

impl StockDevice for Limiter {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn set_identity(&mut self, identity: [u8; 16]) {
        self.set_identity_seed(identity_seed(identity));
    }

    fn reduction_db(&self) -> Option<f64> {
        Some(self.last_reduction_db)
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        self.max_block = max_block.max(1);
        // ⚠ The detectors hold nothing that depends on the rate or the block: they were built
        // with the device, and are emptied by `reset`.
        let longest = ms_to_samples(MAX_LOOKAHEAD_MS, sample_rate).max(TruePeak::SPAN + 1);
        let hold = longest + ms_to_samples(MAX_HOLD_MS, sample_rate) + 2;
        self.clippers = core::array::from_fn(|_| Oversampler::new(CLIP_FACTOR, self.max_block));
        let clipper = self.clipper_latency();
        for path in self
            .delay
            .iter_mut()
            .chain(self.band_delay.iter_mut().flatten())
        {
            path.prepare(longest + 2);
        }
        // ⛔ The linear split, sized for the rate (its frame is its latency), and only while
        // Crossover Phase asks for it (TASK-679D's RAM rule; see `provision_linear`).
        self.key_align_for = None;
        self.provision_linear();
        for path in &mut self.reference {
            path.prepare(longest + clipper + 2);
        }
        for path in &mut self.guard_bypass {
            path.prepare(clipper + 2);
            path.set_delay(clipper);
        }
        for envelope in core::iter::once(&mut self.envelope).chain(self.band_envelopes.iter_mut()) {
            envelope.prepare(hold, longest + 2);
        }
        // ⚠ Laid from silence; the linear curves drawn now if they are in use, else when the
        // phase is first switched to them (as a corner move draws them).
        self.tree_corners = None;
        self.curves_for = None;
        self.lay_split(self.corners(), self.linear());
        self.dc = [DcBlocker::new(DC_HZ, sample_rate); CHANNELS];
        #[allow(clippy::cast_possible_truncation)]
        {
            self.meter = LoudnessMeter::new(sample_rate as f32);
        }
        self.reference_scratch = core::array::from_fn(|_| vec![0.0; self.max_block]);
        self.key_scratch = core::array::from_fn(|_| vec![0.0; self.max_block]);
        self.gain_scratch = vec![0.0; self.max_block];
        self.meter_scratch = core::array::from_fn(|_| vec![0.0; self.max_block]);
        for smoothed in [
            &mut self.gain,
            &mut self.ceiling,
            &mut self.target,
            &mut self.unity,
        ]
        .into_iter()
        .chain(self.band_gains.iter_mut())
        {
            smoothed.prepare(sample_rate);
        }
        self.jump();
        self.reset_meter();
        self.was_rolling = false;
        self.reset();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        if index == CROSSOVER_PHASE {
            // ⚠ Off the audio thread only (`param_is_realtime`): it builds or lets go the bank.
            self.provision_linear();
        }
    }

    fn param_is_realtime(&self, index: usize) -> bool {
        // ⛔ Crossover Phase builds or lets go the linear split's bank, so the graph moves it by
        // building the limiter fresh, off the audio thread.
        index != CROSSOVER_PHASE
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn settle(&mut self) {
        self.jump();
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **The look-ahead, and the static clipper's oversampler where one runs** — TASK-411:
        // the detector's six samples sit inside the look-ahead, at every factor.
        u32::try_from(self.latency()).unwrap_or(u32::MAX)
    }

    fn reset(&mut self) {
        for path in self
            .delay
            .iter_mut()
            .chain(self.band_delay.iter_mut().flatten())
            .chain(self.reference.iter_mut())
            .chain(self.key_align.iter_mut())
            .chain(self.guard_bypass.iter_mut())
        {
            path.reset();
        }
        for detector in self
            .detectors
            .iter_mut()
            .chain(self.band_detectors.iter_mut().flatten())
        {
            detector.reset();
        }
        self.envelope.reset();
        for envelope in &mut self.band_envelopes {
            envelope.reset();
        }
        for tree in self.trees.iter_mut().chain(self.key_trees.iter_mut()) {
            tree.reset();
        }
        self.frames.reset();
        for filter in &mut self.dc {
            filter.reset();
        }
        for clipper in &mut self.clippers {
            clipper.reset();
        }
        // ⚠ The dither starts again from its seed on the next block.
        self.seeded_with = None;
        self.last_reduction_db = 0.0;
        self.band_deepest = [1.0; BANDS];
        self.last_band_db = [0.0; BANDS];
        // ⚠ The meter is NOT emptied: a transport stop keeps the integrated reading on screen
        // until the producer resets it, or playback starts with Auto Reset on.
    }

    fn process(&mut self, block: &mut Block<'_>) {
        self.run(block, None);
    }

    fn takes_key(&self) -> bool {
        true
    }

    fn process_keyed(&mut self, block: &mut Block<'_>, key: [&[f64]; CHANNELS]) {
        self.run(block, Some(key));
    }

    /// ⛔ **The loudness meter's readings** ([`reading`]): momentary, short-term, integrated,
    /// the range, the output's true peak, PLR, and the loudest momentary and short-term since the
    /// meter's reset.
    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        let integrated = self.meter.integrated();
        let true_peak = self.meter.true_peak_db();
        out[reading::MOMENTARY] = self.meter.momentary();
        out[reading::SHORT_TERM] = self.meter.short_term();
        out[reading::INTEGRATED] = integrated;
        out[reading::RANGE] = self.meter.range();
        out[reading::TRUE_PEAK] = true_peak;
        out[reading::PLR] = if integrated > wavelyne_studio::util::FLOOR_DB {
            true_peak - integrated
        } else {
            0.0
        };
        out[reading::LOUDEST_MOMENTARY] = self.loudest_momentary;
        out[reading::LOUDEST_SHORT_TERM] = self.loudest_short_term;
        true
    }

    /// ⛔ TASK-635: **each band's reduction in the last block**, dB, low band first — only
    /// while the multiband path ran it.
    fn band_readings(&self, out: &mut [f32; READINGS]) -> bool {
        if !self.active_multiband {
            return false;
        }
        for (slot, db) in out.iter_mut().zip(self.last_band_db) {
            #[allow(clippy::cast_possible_truncation)]
            {
                *slot = db as f32;
            }
        }
        true
    }
}

/// ⛔⛔ **WHERE EACH OF THE LIMITER'S READINGS SITS** in the eight [`StockDevice::readings`] hands
/// over — the face reads them by these. Loudness in LUFS, the range and PLR in LU, the true peak
/// in dBTP; silence and the not-yet-measurable at the studio's floor (−120).
pub mod reading {
    /// The last 400 ms.
    pub const MOMENTARY: usize = 0;
    /// The last 3 s.
    pub const SHORT_TERM: usize = 1;
    /// Gated, since the meter's reset.
    pub const INTEGRATED: usize = 2;
    /// The loudness range (EBU Tech 3342).
    pub const RANGE: usize = 3;
    /// The output's highest true peak since the reset.
    pub const TRUE_PEAK: usize = 4;
    /// The true peak less the integrated loudness; zero before there is one.
    pub const PLR: usize = 5;
    /// The loudest 400 ms since the reset.
    pub const LOUDEST_MOMENTARY: usize = 6;
    /// The loudest 3 s since the reset.
    pub const LOUDEST_SHORT_TERM: usize = 7;
}
