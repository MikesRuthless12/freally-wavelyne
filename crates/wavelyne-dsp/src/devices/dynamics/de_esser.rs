//! `Wavelyne De-Esser` — TASK-626: two ways of finding an "s", and three ways of taking it down.
//!
//! ## ⛔⛔ The detector was REPLACED, not upgraded (the patents file's D4)
//!
//! The detector built before TASK-626 measured the share of the sound above 5 kHz against the
//! band under it and weighted it by how often the waveform crossed zero. That reads on a live
//! patent's published claims (a spectrum feature over the voice band, a band-energy ratio, a
//! zero-crossing rate), so it is gone — and with it the sound of every project that used it:
//! **the detector changes by necessity**, the controls keep their places. What finds an "s" now:
//!
//! - **Level** (the all-round mode, for drums and whole mixes): the detection band's own level —
//!   a band-pass over Frequency and Width, or a high-pass at its lower edge — against an
//!   **absolute** threshold, the reduction its excess, held within Range.
//! - **Voice** (one voice): an *event* is a stretch where the band is over the threshold, and it is
//!   classed sibilant **by voicing**: Freally Handscore's YIN (`wavelyne_studio::yin`, the one
//!   pitch detector) reads the voice **unvoiced** across the event while **voiced** frames lie
//!   within 150 ms before or after it — an "s" sits at a syllable's edge. A cymbal in a gap has no
//!   voiced neighbour, and one under a sung vowel is not unvoiced: both are left alone. Voice
//!   Sense sets how readily a frame counts as either. ⛔ No ratio of one band's energy to
//!   another's, no spectral centroid, flux, flatness or peakiness, no zero-crossing rate, no ratio
//!   to a previous segment's envelope, no threshold moved by an impulse detector.
//!
//! ⚠ Deciding by what comes AFTER an event means seeing it: Voice mode is late by the 150 ms
//! window and a frame (about 170 ms at 48 kHz), declared. Level mode is late only by its lookahead.
//!
//! ## The reduction
//!
//! **Split** takes down the detection band alone (a bell whose depth is the reduction — TASK-411's
//! `x + (g − 1)·band(x)` with the band's Q times `√g`), **Wide** the whole signal, **Highs**
//! everything above the band's lower edge (a high shelf). **Full Band** blends a share of the
//! reduction onto the whole signal in Split and Highs. Each is the identity, to the bit, where
//! nothing is taken. **Split Phase** on Linear makes Split and Highs a zero-phase split instead —
//! the region and the rest from one short frame (about 10 ms, declared), adding back to the input —
//! so a reduction turns no phase either. Oversampling runs the reduction at 2× or 4×; the
//! detector stays at the host's rate, its gain interpolated up.

use super::de_esser;
use super::{hold_finite, key_sample};
use crate::crossover::{band_curve, BandFrames, CurveShape, FrameWork, Slope, MAX_BANDS};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS, READINGS};
use crate::devices::{DryPath, Params};
use crate::envelope::{Detection, Follower};
use crate::filter::{butterworth_q, Band, Coefficients, OnePole, Svf};
use crate::level;
use crate::oversample::Oversampler;
use wavelyne_studio::yin::Yin;

// `Wavelyne De-Esser`'s control indices, in panel order.
/// Threshold.
pub(super) const THRESHOLD: usize = 0;
/// The most it will reduce.
pub(super) const RANGE: usize = 1;
/// Where the sibilance is.
pub(super) const FREQUENCY: usize = 2;
/// How wide.
pub(super) const WIDTH: usize = 3;
/// Split the band out, duck the whole signal, or take the highs.
pub(super) const MODE: usize = 4;
/// ⚠ Its id is still `shape_sense`; since TASK-626 it is Voice Sense: how readily the voice
/// detection counts a frame unvoiced, and its neighbours voiced.
pub(super) const VOICE_SENSE: usize = 5;
/// Attack.
pub(super) const ATTACK: usize = 6;
/// Release.
pub(super) const RELEASE: usize = 7;
/// Listen to the detector or to what was removed.
pub(super) const LISTEN: usize = 8;
/// Dry/wet.
pub(super) const MIX: usize = 9;
// ── TASK-626, appended ──────────────────────────────────────────────────────
/// Level or Voice.
pub(super) const DETECTION: usize = 10;
/// The lookahead, in milliseconds.
pub(super) const LOOKAHEAD: usize = 11;
/// How linked the two sides' detectors are.
pub(super) const STEREO_LINK: usize = 12;
/// Stereo, the mid alone or the side alone.
pub(super) const CHANNELS_MODE: usize = 13;
/// The input or the external key.
pub(super) const TRIGGER: usize = 14;
/// A band-pass, or a high-pass at the band's lower edge.
pub(super) const DETECT_SHAPE: usize = 15;
/// The share of the reduction put on the whole signal (Split and Highs).
pub(super) const FULL_BAND: usize = 16;
/// Off, 2× or 4×.
pub(super) const OVERSAMPLING: usize = 17;
/// The split in minimum phase (no latency) or linear phase (a 10 ms frame).
pub(super) const SPLIT_PHASE: usize = 18;
/// How many controls in all.
#[cfg(test)]
pub(super) const COUNT: usize = SPLIT_PHASE + 1;

/// The oversampling factors the selector offers.
const FACTORS: [usize; 3] = [1, 2, 4];
/// The longest lookahead, in seconds.
const MAX_LOOKAHEAD_S: f64 = 0.015;
/// ⛔ The voicing rule's reach either side of an event, in seconds (D4).
const VOICED_WITHIN_S: f64 = 0.150;
/// The rate the voice is read at, about: 8 kHz holds a voice's pitch and its first formants.
const VOICE_RATE: f64 = 8_000.0;
/// YIN's frame, in samples at the voice rate (32 ms at 8 kHz: two periods of 70 Hz).
const VOICE_WINDOW: usize = 256;
/// The hop between voice frames, at the voice rate (4 ms at 8 kHz).
const VOICE_HOP: usize = 32;
/// The lowest and highest voice looked for, in Hz (D4's 70–1,000).
const VOICE_RANGE: (f32, f32) = (70.0, 1_000.0);
/// How many voice frames are remembered (a power of two, past twice the 150 ms reach).
const FRAME_RING: usize = 256;
/// In Voice mode with the threshold at the bottom of its travel, a frame counts as over it when
/// the band is above this: something is there.
const PRESENT_DB: f64 = -70.0;
/// ⛔ How fast the voice gate opens and closes, in seconds: no click at a frame's edge.
const GATE_S: f64 = 0.002;
/// The history the oversampled gain reaches back into, in base samples.
const GAIN_PAD: usize = 32;

/// ⛔ **The voice's frames and the voicing rule** — D4's single-vocal mode.
///
/// ▶ Every base sample goes in; the voice is low-passed and decimated to about 8 kHz, YIN reads a
/// frame every hop, and a frame `F` hops old is decided once everything within 150 ms after it is
/// known. [`Voicing::gate_at`] answers for a sample [`Voicing::latency`] old.
#[derive(Clone, Debug)]
struct Voicing {
    /// The decimation.
    decimate: usize,
    /// A hop, in base samples.
    hop: usize,
    /// The frames the 150 ms reach is.
    reach: usize,
    /// ⛔ How late a sample's answer is, in base samples: `(reach + 1)·hop` plus the half window
    /// past a span's centre.
    latency: usize,
    /// High-pass at 60 Hz, then a 4th-order low-pass under the voice rate's Nyquist.
    anti_alias: [Svf; 3],
    /// The decimated voice, as a ring.
    ring: Vec<f32>,
    /// Its write cursor.
    ring_at: usize,
    /// One frame of it, in order, for YIN.
    frame: Vec<f32>,
    /// The pitch detector.
    yin: Yin,
    /// Base samples in.
    sample: u64,
    /// Decimated samples in.
    received: u64,
    /// Frames read.
    frames: u64,
    /// Whether each span (a hop of base samples) had the band over the threshold.
    span_over: [bool; FRAME_RING],
    /// Each frame voiced.
    voiced: [bool; FRAME_RING],
    /// Each frame unvoiced and over: part of an event.
    candidate: [bool; FRAME_RING],
    /// Each event frame's stretch had a voiced frame within the reach before it.
    before: [bool; FRAME_RING],
    /// Each decided frame: sibilant.
    sibilant: [bool; FRAME_RING],
    /// Frames since the last voiced one.
    since_voiced: u64,
    /// The last frame's lowest `d′`, for the face.
    last_dip: f32,
    /// A frame is unvoiced with its lowest `d′` over this…
    unvoiced_over: f32,
    /// …and voiced under this.
    voiced_under: f32,
}

impl Voicing {
    /// A voice reader for `sample_rate`. Off the audio thread: it allocates.
    fn new(sample_rate: f64) -> Self {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let decimate = (sample_rate / VOICE_RATE).round().max(1.0) as usize;
        #[allow(clippy::cast_precision_loss)]
        let voice_rate = sample_rate / decimate as f64;
        let hop = VOICE_HOP * decimate;
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        let reach = (VOICED_WITHIN_S * sample_rate / hop as f64).ceil() as usize;
        let half_past = (VOICE_WINDOW - VOICE_HOP) / 2 * decimate;
        let corner = voice_rate * 0.35;
        #[allow(clippy::cast_possible_truncation)]
        let yin = Yin::with_range(
            voice_rate as f32,
            VOICE_WINDOW,
            VOICE_RANGE.0,
            VOICE_RANGE.1,
        );
        Self {
            decimate,
            hop,
            reach,
            latency: (reach + 1) * hop + half_past,
            anti_alias: [
                Svf::new(
                    Band::high_pass(60.0, core::f64::consts::FRAC_1_SQRT_2),
                    sample_rate,
                ),
                Svf::new(Band::low_pass(corner, butterworth_q(0, 2)), sample_rate),
                Svf::new(Band::low_pass(corner, butterworth_q(1, 2)), sample_rate),
            ],
            ring: vec![0.0; VOICE_WINDOW],
            ring_at: 0,
            frame: vec![0.0; VOICE_WINDOW],
            yin,
            sample: 0,
            received: 0,
            frames: 0,
            span_over: [false; FRAME_RING],
            voiced: [false; FRAME_RING],
            candidate: [false; FRAME_RING],
            before: [false; FRAME_RING],
            sibilant: [false; FRAME_RING],
            since_voiced: u64::MAX / 2,
            last_dip: 1.0,
            unvoiced_over: 0.33,
            voiced_under: 0.19,
        }
    }

    /// Empty it.
    fn reset(&mut self) {
        for filter in &mut self.anti_alias {
            filter.reset();
        }
        self.ring.fill(0.0);
        self.ring_at = 0;
        self.sample = 0;
        self.received = 0;
        self.frames = 0;
        self.span_over = [false; FRAME_RING];
        self.voiced = [false; FRAME_RING];
        self.candidate = [false; FRAME_RING];
        self.before = [false; FRAME_RING];
        self.sibilant = [false; FRAME_RING];
        self.since_voiced = u64::MAX / 2;
        self.last_dip = 1.0;
    }

    /// ⛔ **Voice Sense** (`0.0 ..= 1.0`): at 0.6, D4's figures — unvoiced over 0.33, voiced under
    /// 0.19; higher counts more frames as either.
    fn set_sense(&mut self, sense: f64) {
        let sense = sense.clamp(0.0, 1.0);
        #[allow(clippy::cast_possible_truncation)]
        {
            self.unvoiced_over = 0.2f64.mul_add(-sense, 0.45) as f32;
            self.voiced_under = 0.15f64.mul_add(sense, 0.10) as f32;
        }
    }

    /// ⛔ **One base sample in**: `voice` (the mono voice) and whether the band is over the
    /// threshold now. The audio thread: nothing allocated.
    fn push(&mut self, voice: f64, over: bool) {
        let span =
            usize::try_from((self.sample / self.hop as u64) % FRAME_RING as u64).unwrap_or(0);
        if self.sample.is_multiple_of(self.hop as u64) {
            self.span_over[span] = false;
        }
        self.span_over[span] |= over;
        let mut filtered = voice;
        for filter in &mut self.anti_alias {
            filtered = filter.process(filtered);
        }
        self.sample += 1;
        if !self.sample.is_multiple_of(self.decimate as u64) {
            return;
        }
        #[allow(clippy::cast_possible_truncation)]
        let narrowed = filtered as f32;
        self.ring[self.ring_at] = narrowed;
        self.ring_at = (self.ring_at + 1) % VOICE_WINDOW;
        self.received += 1;
        let offset = ((VOICE_WINDOW - VOICE_HOP) / 2) as u64;
        if self.received >= offset + VOICE_HOP as u64
            && (self.received - offset).is_multiple_of(VOICE_HOP as u64)
        {
            self.read_frame();
        }
    }

    /// ⛔ One frame read: voiced, unvoiced or neither; an event frame or not; and the frame the
    /// reach behind it decided.
    fn read_frame(&mut self) {
        for (index, slot) in self.frame.iter_mut().enumerate() {
            *slot = self.ring[(self.ring_at + index) % VOICE_WINDOW];
        }
        let (voiced, unvoiced) = match self.yin.lowest_dip(&self.frame) {
            None => (false, true),
            Some((dip, _)) => {
                self.last_dip = dip;
                (dip < self.voiced_under, dip > self.unvoiced_over)
            }
        };
        let frame = self.frames;
        let at = usize::try_from(frame % FRAME_RING as u64).unwrap_or(0);
        let candidate = unvoiced && self.span_over[at];
        let previous = (at + FRAME_RING - 1) % FRAME_RING;
        let starts = candidate && (frame == 0 || !self.candidate[previous]);
        self.before[at] = if starts {
            self.since_voiced < self.reach as u64
        } else {
            candidate && self.before[previous]
        };
        self.voiced[at] = voiced;
        self.candidate[at] = candidate;
        self.since_voiced = if voiced {
            0
        } else {
            self.since_voiced.saturating_add(1)
        };
        self.frames += 1;
        if let Some(decided) = frame.checked_sub(self.reach as u64) {
            let at = usize::try_from(decided % FRAME_RING as u64).unwrap_or(0);
            self.sibilant[at] = self.decide(decided, frame);
        }
    }

    /// ⛔⛔ **The voicing rule** for frame `which`, everything up to frame `newest` known: an
    /// event frame, with a voiced frame within the reach before its stretch began or after it
    /// ended.
    fn decide(&self, which: u64, newest: u64) -> bool {
        let slot = |frame: u64| usize::try_from(frame % FRAME_RING as u64).unwrap_or(0);
        if !self.candidate[slot(which)] {
            return false;
        }
        if self.before[slot(which)] {
            return true;
        }
        let mut end = which;
        while end < newest && self.candidate[slot(end + 1)] {
            end += 1;
        }
        if end >= newest {
            return false;
        }
        let last = (end + self.reach as u64).min(newest);
        (end + 1..=last).any(|frame| self.voiced[slot(frame)])
    }

    /// ⛔ Whether the base sample `latency` behind the newest one sits in a sibilant event.
    fn gate_now(&self) -> bool {
        let Some(at) = self.sample.checked_sub(self.latency as u64 + 1) else {
            return false;
        };
        let frame = at / self.hop as u64;
        if frame + self.reach as u64 >= self.frames {
            return false;
        }
        self.sibilant[usize::try_from(frame % FRAME_RING as u64).unwrap_or(0)]
    }
}

/// What the controls say, read once a block.
#[derive(Clone, Copy, Debug)]
struct Plan {
    /// The threshold, in dB (`-inf` in Voice mode at the bottom of its travel).
    threshold: f64,
    /// The most it takes.
    range: f64,
    /// Voice mode.
    voice: bool,
    /// 0 split, 1 wide, 2 highs.
    mode: usize,
    /// The share of the reduction put on the whole signal.
    full_band: f64,
    /// Listen: 0 off, 1 the detector, 2 what was removed.
    listen: usize,
    /// Dry/wet.
    mix: f64,
    /// Stereo link.
    link: f64,
    /// 0 stereo, 1 mid, 2 side.
    lanes: usize,
    /// The key, when one is routed.
    keyed: bool,
    /// The oversampling factor.
    factor: usize,
    /// The audio's delay before the reduction, in samples.
    delay: usize,
    /// ⛔ The linear-phase split's frame, in samples (0: the minimum-phase split).
    split: usize,
}

/// `Wavelyne De-Esser`.
pub(crate) struct DeEsser {
    /// Its controls.
    params: Params,
    /// The rate it was prepared at.
    sample_rate: f64,
    /// The longest block.
    max_block: usize,
    /// The detection band, two sections a lane.
    detect: [[Svf; 2]; CHANNELS],
    /// Whether the detection band is a high-pass (two sections) rather than a band-pass (one).
    detect_high_pass: bool,
    /// Linked (or mid, or side), then each side its own.
    followers: [Follower; 3],
    /// The audio held back by the lookahead (and the voice's decision).
    audio_delay: [DryPath; CHANNELS],
    /// Each lane's reduction held back to the voice's decision.
    over_delay: [DryPath; CHANNELS],
    /// The detector's band held back to the audio, for Listen.
    listen_delay: [DryPath; CHANNELS],
    /// The dry held back by the oversampler's round trip.
    dry_delay: [DryPath; CHANNELS],
    /// The voicing rule.
    voicing: Voicing,
    /// The voice gate, smoothed.
    gate: OnePole,
    /// Per lane, the 2× and 4× oversampler.
    oversamplers: [[Oversampler; 2]; CHANNELS],
    /// The factor last run.
    factor: usize,
    /// The split band, per lane, at the reduction's rate.
    band: [Svf; CHANNELS],
    /// The highs' shelf, per lane, at the reduction's rate.
    shelf: [Svf; CHANNELS],
    /// The block's audio, per lane.
    work: [Vec<f64>; CHANNELS],
    /// The block's gains, per lane, after [`GAIN_PAD`] samples of the last block's.
    gains: [Vec<f64>; CHANNELS],
    /// The block's dry, per channel.
    dry: [Vec<f64>; CHANNELS],
    /// The block's detector band, per channel.
    heard: [Vec<f64>; CHANNELS],
    /// ⚠ The attack and release last laid into the followers (`None`: lay them in).
    times: Option<(f64, f64)>,
    /// ⛔ The linear-phase split, per lane: the region and the rest, zero phase, a frame late.
    split_frames: [BandFrames; CHANNELS],
    /// The spectra it is worked in.
    split_work: FrameWork,
    /// The region's gain per bin, then the rest's.
    split_curves: [Vec<f64>; MAX_BANDS],
    /// What the curves were drawn for: the mode, the band, the factor.
    split_drawn: Option<(usize, u64, u64, usize)>,
    /// Each lane's gain held back by the split's frame, so it meets the audio it was taken for.
    gain_delay: [DryPath; CHANNELS],
    /// The live readings: the band's level, the reduction, the voice gate, the last `d′`.
    readings: [f32; READINGS],
}

impl DeEsser {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            sample_rate: 48_000.0,
            max_block: 0,
            detect: [[Svf::default(); 2]; CHANNELS],
            detect_high_pass: false,
            followers: [Follower::new(Detection::Rms, 0.001, 0.06, 48_000.0); 3],
            audio_delay: [DryPath::default(), DryPath::default()],
            over_delay: [DryPath::default(), DryPath::default()],
            listen_delay: [DryPath::default(), DryPath::default()],
            dry_delay: [DryPath::default(), DryPath::default()],
            voicing: Voicing::new(48_000.0),
            gate: OnePole::from_time(GATE_S, 48_000.0),
            oversamplers: core::array::from_fn(|_| {
                [Oversampler::new(2, 1), Oversampler::new(4, 1)]
            }),
            factor: 1,
            band: [Svf::default(); CHANNELS],
            shelf: [Svf::default(); CHANNELS],
            work: [Vec::new(), Vec::new()],
            gains: [Vec::new(), Vec::new()],
            dry: [Vec::new(), Vec::new()],
            heard: [Vec::new(), Vec::new()],
            times: None,
            split_frames: [BandFrames::default(), BandFrames::default()],
            split_work: FrameWork::default(),
            split_curves: core::array::from_fn(|_| Vec::new()),
            split_drawn: None,
            gain_delay: [DryPath::default(), DryPath::default()],
            readings: [0.0; READINGS],
        }
    }

    /// The oversampling factor the control asks for.
    fn factor(&self) -> usize {
        FACTORS[self
            .params
            .index_at(de_esser::OVERSAMPLING)
            .min(FACTORS.len() - 1)]
    }

    /// ⛔ The oversampler's round trip at `factor`, in samples.
    fn round_trip(factor: usize) -> usize {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = (2.0 * Oversampler::kernel_latency_at(factor)).round() as usize;
        samples
    }

    /// ⛔ Whether the split is the linear-phase one: Split Phase on Linear, in Split or Highs.
    fn linear_split(&self) -> bool {
        self.params.index_at(de_esser::SPLIT_PHASE) == 1
            && self.params.index_at(de_esser::MODE) != 1
    }

    /// ⛔ The linear-phase split's frame at `sample_rate` (about 10 ms: 512 at 44.1 and 48 kHz) —
    /// its latency. A split at 2 kHz or above has a dozen bins under its edge.
    fn split_frame(sample_rate: f64) -> usize {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = (sample_rate * 0.010) as usize;
        samples.next_power_of_two().max(64)
    }

    /// What the split adds to the latency, in samples.
    fn split_delay(&self) -> usize {
        if self.linear_split() {
            Self::split_frame(self.sample_rate)
        } else {
            0
        }
    }

    /// ⛔ How long the audio waits before its reduction: the lookahead, and in Voice mode the
    /// voicing rule's decision.
    fn core_delay(&self) -> usize {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let lookahead = (self
            .params
            .get(de_esser::LOOKAHEAD)
            .clamp(0.0, MAX_LOOKAHEAD_S * 1_000.0)
            / 1_000.0
            * self.sample_rate)
            .round() as usize;
        let voice = if self.params.index_at(de_esser::DETECTION) == 1 {
            self.voicing.latency
        } else {
            0
        };
        lookahead + voice
    }

    /// The controls, read once a block.
    fn plan(&self, keyed: bool) -> Plan {
        let p = &self.params;
        let voice = p.index_at(de_esser::DETECTION) == 1;
        let threshold = p.get(de_esser::THRESHOLD);
        let bottom = self.params.spec().params[de_esser::THRESHOLD].min;
        Plan {
            threshold: if voice && threshold <= bottom {
                f64::NEG_INFINITY
            } else {
                threshold
            },
            range: p.get(de_esser::RANGE).max(0.0),
            voice,
            mode: p.index_at(de_esser::MODE).min(2),
            full_band: p.get(de_esser::FULL_BAND) / 100.0,
            listen: p.index_at(de_esser::LISTEN),
            mix: p.get(de_esser::MIX) / 100.0,
            link: p.get(de_esser::STEREO_LINK) / 100.0,
            lanes: p.index_at(de_esser::CHANNELS_MODE).min(2),
            keyed: keyed && p.index_at(de_esser::TRIGGER) == 1,
            factor: self.factor(),
            delay: self.core_delay(),
            split: self.split_delay(),
        }
    }

    /// The band's lower edge, in Hz: Frequency over half of Width.
    fn lower_edge(&self) -> f64 {
        let frequency = self.params.get(de_esser::FREQUENCY);
        let width = self.params.get(de_esser::WIDTH);
        frequency / 2.0_f64.powf(width * 0.5)
    }

    /// ⚠ Q from octaves: the standard conversion, so "1.5 oct" means here what it does on every
    /// other panel.
    fn q(&self) -> f64 {
        let width = self.params.get(de_esser::WIDTH);
        2.0_f64.powf(width * 0.5) / (2.0_f64.powf(width) - 1.0)
    }

    /// ⛔ **The linear-phase split laid in**: its frame for the factor, and its two curves — the
    /// region (the detection band's band-pass in Split, a high-pass at its lower edge in Highs)
    /// and the rest (one less it), zero phase, so the two add back to the input a frame late.
    /// Drawn again only when the band, the shape or the factor moved. Nothing allocated.
    fn lay_in_split(&mut self, plan: &Plan) {
        let frequency = self.params.get(de_esser::FREQUENCY);
        let width = self.params.get(de_esser::WIDTH);
        let frame = plan.split * plan.factor;
        let key = (plan.mode, frequency.to_bits(), width.to_bits(), plan.factor);
        if self.split_frames[0].latency() != frame {
            for frames in &mut self.split_frames {
                frames.set_frame(frame);
            }
            self.split_drawn = None;
        }
        if self.split_drawn == Some(key) {
            return;
        }
        self.split_drawn = Some(key);
        #[allow(clippy::cast_precision_loss)]
        let high_rate = self.sample_rate * plan.factor as f64;
        let bins = frame / 2 + 1;
        let (edge, q) = (self.lower_edge(), self.q());
        let [region, rest, ..] = &mut self.split_curves;
        if plan.mode == 2 {
            let shelf =
                Band::high_pass(edge, core::f64::consts::FRAC_1_SQRT_2).coefficients(high_rate);
            #[allow(clippy::cast_precision_loss)]
            let bin_hz = high_rate / frame as f64;
            for (bin, slot) in region.iter_mut().enumerate().take(bins) {
                #[allow(clippy::cast_precision_loss)]
                let hz = bin as f64 * bin_hz;
                *slot = shelf.response_at(hz, high_rate).abs().min(1.0);
            }
        } else {
            band_curve(
                region,
                frame,
                high_rate,
                CurveShape::Floating { hz: frequency, q },
                Slope::TwentyFour,
            );
        }
        for (whole, part) in rest.iter_mut().zip(region.iter()).take(bins) {
            *whole = 1.0 - part;
        }
    }

    /// ⛔ One block (`key` routed or not). The audio thread: nothing allocated.
    #[allow(clippy::too_many_lines)]
    fn run(&mut self, left: &mut [f64], right: &mut [f64], key: Option<[&[f64]; CHANNELS]>) {
        let frames = left.len().min(right.len()).min(self.max_block);
        if frames == 0 {
            return;
        }
        let plan = self.plan(key.is_some());
        let rate = self.sample_rate;
        if plan.factor != self.factor {
            self.factor = plan.factor;
            for pair in &mut self.oversamplers {
                for oversampler in pair {
                    oversampler.reset();
                }
            }
            for filter in self.band.iter_mut().chain(self.shelf.iter_mut()) {
                filter.reset();
            }
            for gains in &mut self.gains {
                gains.fill(1.0);
            }
        }
        let round_trip = Self::round_trip(plan.factor);
        for channel in 0..CHANNELS {
            self.audio_delay[channel].set_delay(plan.delay);
            self.over_delay[channel].set_delay(if plan.voice { self.voicing.latency } else { 0 });
            // ⚠ What Listen plays lines up with what the oversampler's round trip and the
            // linear split deliver too.
            self.listen_delay[channel].set_delay(plan.delay + round_trip + plan.split);
            self.dry_delay[channel].set_delay(round_trip + plan.split);
            self.gain_delay[channel].set_delay(plan.split);
        }
        if plan.split > 0 {
            self.lay_in_split(&plan);
        }
        // ── The detection band, laid in for the block ──
        let frequency = self.params.get(de_esser::FREQUENCY);
        let q = self.q();
        let high_pass = self.params.index_at(de_esser::DETECT_SHAPE) == 1;
        let edge = self.lower_edge();
        if high_pass != self.detect_high_pass {
            for lane in &mut self.detect {
                for section in lane {
                    section.reset();
                }
            }
            self.detect_high_pass = high_pass;
        }
        let shapes = if high_pass {
            [
                Band::high_pass(edge, butterworth_q(0, 2)).coefficients(rate),
                Band::high_pass(edge, butterworth_q(1, 2)).coefficients(rate),
            ]
        } else {
            let pass = Band::band_pass(frequency, q)
                .coefficients(rate)
                .normalised_band_pass(q);
            [pass, pass]
        };
        for lane in &mut self.detect {
            lane[0].set_coefficients(shapes[0]);
            lane[1].set_coefficients(shapes[1]);
        }
        let attack = self.params.get(de_esser::ATTACK) / 1_000.0;
        let release = self.params.get(de_esser::RELEASE) / 1_000.0;
        // ⚠ Two `exp` a follower, so only when a time moved.
        if self.times != Some((attack, release)) {
            self.times = Some((attack, release));
            for follower in &mut self.followers {
                follower.set_times(attack, release, rate);
            }
        }
        self.voicing
            .set_sense(self.params.get(de_esser::VOICE_SENSE) / 100.0);

        // ── Pass 1, at the host's rate: detect, decide, delay ──
        let mut deepest = 0.0_f64;
        let mut loudest = level::SILENCE_DB;
        for index in 0..frames {
            let input = [left[index], right[index]];
            let source = match (plan.keyed, key) {
                (true, Some([l, r])) => [key_sample(l, index), key_sample(r, index)],
                _ => input,
            };
            let lanes = match plan.lanes {
                1 => [(source[0] + source[1]) * 0.5, 0.0],
                2 => [(source[0] - source[1]) * 0.5, 0.0],
                _ => source,
            };
            let mut band = [0.0; CHANNELS];
            let used = if plan.lanes == 0 { CHANNELS } else { 1 };
            for lane in 0..used {
                let [first, second] = &mut self.detect[lane];
                let once = first.process(lanes[lane]);
                band[lane] = if high_pass {
                    second.process(once)
                } else {
                    once
                };
            }
            // ⛔ The band's level: linked, each side its own, or the mid or side alone.
            let linked = self.followers[0].process(band[0].abs().max(band[1].abs()));
            let envelopes = if plan.lanes == 0 && plan.link < 1.0 {
                let own = [
                    self.followers[1].process(band[0]),
                    self.followers[2].process(band[1]),
                ];
                let link = plan.link.max(0.0);
                [
                    link.mul_add(linked - own[0], own[0]),
                    link.mul_add(linked - own[1], own[1]),
                ]
            } else {
                [linked, linked]
            };
            let levels = [level::to_db(envelopes[0]), level::to_db(envelopes[1])];
            loudest = loudest.max(levels[0].max(levels[1]));
            let over_now = |level_db: f64| -> f64 {
                if plan.threshold == f64::NEG_INFINITY {
                    if level_db > PRESENT_DB {
                        plan.range
                    } else {
                        0.0
                    }
                } else {
                    (level_db - plan.threshold).clamp(0.0, plan.range)
                }
            };
            let over = [over_now(levels[0]), over_now(levels[1])];
            let reduction = if plan.voice {
                let voice = match plan.lanes {
                    0 => (source[0] + source[1]) * 0.5,
                    _ => lanes[0],
                };
                self.voicing.push(voice, over[0] > 0.0 || over[1] > 0.0);
                let open = if self.voicing.gate_now() { 1.0 } else { 0.0 };
                let gate = self.gate.process(open);
                [
                    self.over_delay[0].tick(over[0]) * gate,
                    self.over_delay[1].tick(over[1]) * gate,
                ]
            } else {
                over
            };
            deepest = deepest.max(reduction[0].max(reduction[1]));
            let gains = [level::from_db(-reduction[0]), level::from_db(-reduction[1])];
            // ── The audio, held back, into its lanes ──
            let held = [
                self.audio_delay[0].tick(input[0]),
                self.audio_delay[1].tick(input[1]),
            ];
            let (work, gain) = match plan.lanes {
                1 => (
                    [(held[0] + held[1]) * 0.5, (held[0] - held[1]) * 0.5],
                    [gains[0], 1.0],
                ),
                2 => (
                    [(held[0] + held[1]) * 0.5, (held[0] - held[1]) * 0.5],
                    [1.0, gains[0]],
                ),
                _ => (held, gains),
            };
            for lane in 0..CHANNELS {
                self.work[lane][index] = work[lane];
                self.gains[lane][GAIN_PAD + index] = self.gain_delay[lane].tick(gain[lane]);
                self.dry[lane][index] = self.dry_delay[lane].tick(held[lane]);
                let heard = if plan.lanes == 0 { band[lane] } else { band[0] };
                self.heard[lane][index] = self.listen_delay[lane].tick(heard);
            }
        }

        // ── Pass 2, at the reduction's rate: each lane through its shape ──
        let factor = plan.factor;
        #[allow(clippy::cast_precision_loss)]
        let high_rate = rate * factor as f64;
        let band_design = Band::band_pass(frequency, q).coefficients(high_rate);
        let shelf_design =
            Band::high_shelf(edge, core::f64::consts::FRAC_1_SQRT_2, 0.0).coefficients(high_rate);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let late = Oversampler::kernel_latency_at(factor).round() as usize;
        let which = usize::from(factor == 4);
        let curves = &self.split_curves;
        let split_work = &mut self.split_work;
        for lane in 0..CHANNELS {
            let gains = &self.gains[lane];
            let band = &mut self.band[lane];
            let shelf = &mut self.shelf[lane];
            let split = &mut self.split_frames[lane];
            let mut kernel = |over: &mut [f64]| {
                #[allow(clippy::cast_precision_loss)]
                let step = 1.0 / factor as f64;
                for (at, sample) in over.iter_mut().enumerate() {
                    #[allow(clippy::cast_precision_loss)]
                    let position = (at as f64).mul_add(step, GAIN_PAD as f64) - late as f64;
                    let floor = position.floor();
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let base = (floor as usize).min(gains.len() - 1);
                    let next = (base + 1).min(gains.len() - 1);
                    let gain = (position - floor).mul_add(gains[next] - gains[base], gains[base]);
                    *sample = if plan.split > 0 {
                        // ⛔ The linear-phase split: the region and the rest, zero phase, a frame
                        // late; the gain was held back by the same frame to meet them.
                        let mut parts = [0.0; MAX_BANDS];
                        split.process(*sample, curves, 2, split_work, &mut parts);
                        let whole = parts[0] + parts[1];
                        let part = plan.full_band.mul_add(whole - parts[0], parts[0]);
                        (gain - 1.0).mul_add(part, whole)
                    } else {
                        shape(
                            *sample,
                            gain,
                            &plan,
                            band,
                            shelf,
                            band_design,
                            shelf_design,
                            q,
                        )
                    };
                }
            };
            if factor == 1 {
                kernel(&mut self.work[lane][..frames]);
            } else {
                // ⚠ Never refused: `frames` is held to the block the oversamplers were sized for.
                let _ =
                    self.oversamplers[lane][which].run(&mut self.work[lane][..frames], &mut kernel);
            }
        }

        // ── Out ──
        for index in 0..frames {
            let wet = [self.work[0][index], self.work[1][index]];
            let dry = [self.dry[0][index], self.dry[1][index]];
            let (wet, dry) = if plan.lanes == 0 {
                (wet, dry)
            } else {
                // ⚠ The lanes were mid and side; the dry was held as left and right.
                ([wet[0] + wet[1], wet[0] - wet[1]], dry)
            };
            let out = match plan.listen {
                1 => [self.heard[0][index], self.heard[1][index]],
                2 => [dry[0] - wet[0], dry[1] - wet[1]],
                _ => [
                    plan.mix.mul_add(wet[0] - dry[0], dry[0]),
                    plan.mix.mul_add(wet[1] - dry[1], dry[1]),
                ],
            };
            left[index] = out[0];
            right[index] = out[1];
        }
        for gains in &mut self.gains {
            gains.copy_within(frames..frames + GAIN_PAD, 0);
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
        {
            self.readings = [
                loudest as f32,
                -deepest as f32,
                if self.voicing.gate_now() { 1.0 } else { 0.0 },
                self.voicing.last_dip,
                (plan.delay + round_trip + plan.split) as f32,
                0.0,
                0.0,
                0.0,
            ];
        }
    }
}

/// ⛔⛔ **One sample through the reduction's shape at `gain`.**
///
/// - Split: `x + (g − 1)·band(x)`, the band's Q times `√g` — exactly the bell of depth `g`.
/// - Wide: `g·x`.
/// - Highs: a high shelf at the band's lower edge, of depth `g`.
///
/// Full Band moves a share of the reduction onto the whole signal. ⛔ At `g = 1` every shape is
/// the sample itself.
#[allow(clippy::too_many_arguments)]
fn shape(
    sample: f64,
    gain: f64,
    plan: &Plan,
    band: &mut Svf,
    shelf: &mut Svf,
    band_design: Coefficients,
    shelf_design: Coefficients,
    q: f64,
) -> f64 {
    let region = match plan.mode {
        1 => return sample * gain,
        2 => {
            shelf.set_coefficients(shelf_design.high_shelf_moved(gain.max(1e-9).sqrt()));
            shelf.process(sample)
        }
        _ => {
            band.set_coefficients(band_design.normalised_band_pass(q * gain.max(0.0).sqrt()));
            (gain - 1.0).mul_add(band.process(sample), sample)
        }
    };
    if plan.full_band <= 0.0 {
        return region;
    }
    let whole = sample * gain;
    plan.full_band.mul_add(whole - region, region)
}

impl StockDevice for DeEsser {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        let rate = crate::devices::usable_rate(sample_rate);
        let max_block = max_block.max(1);
        self.sample_rate = rate;
        self.max_block = max_block;
        self.voicing = Voicing::new(rate);
        self.gate = OnePole::from_time(GATE_S, rate);
        for follower in &mut self.followers {
            *follower = Follower::new(Detection::Rms, 0.001, 0.06, rate);
        }
        self.times = None;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let lookahead = (MAX_LOOKAHEAD_S * rate).ceil() as usize;
        let top = FACTORS[FACTORS.len() - 1];
        let split = Self::split_frame(rate);
        let longest = self.voicing.latency + lookahead + Self::round_trip(top) + split + 1;
        for channel in 0..CHANNELS {
            self.audio_delay[channel].prepare(longest);
            self.listen_delay[channel].prepare(longest);
            self.over_delay[channel].prepare(self.voicing.latency + 1);
            self.dry_delay[channel].prepare(Self::round_trip(top) + split + 1);
            self.gain_delay[channel].prepare(split + 1);
        }
        // ⛔ The linear split at its largest frame, so switching to it or to 4× allocates nothing.
        self.split_frames = [
            BandFrames::new(split * top, 1),
            BandFrames::new(split * top, 1),
        ];
        self.split_work = FrameWork::new(split * top);
        self.split_curves = core::array::from_fn(|index| {
            if index < 2 {
                vec![0.0; split * top / 2 + 1]
            } else {
                Vec::new()
            }
        });
        self.split_drawn = None;
        self.oversamplers = core::array::from_fn(|_| {
            [
                Oversampler::new(2, max_block),
                Oversampler::new(4, max_block),
            ]
        });
        self.work = [vec![0.0; max_block], vec![0.0; max_block]];
        self.gains = [
            vec![1.0; max_block + GAIN_PAD],
            vec![1.0; max_block + GAIN_PAD],
        ];
        self.dry = [vec![0.0; max_block], vec![0.0; max_block]];
        self.heard = [vec![0.0; max_block], vec![0.0; max_block]];
        self.factor = self.factor();
        self.reset();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        u32::try_from(self.core_delay() + Self::round_trip(self.factor()) + self.split_delay())
            .unwrap_or(u32::MAX)
    }

    fn reset(&mut self) {
        for lane in &mut self.detect {
            for section in lane {
                section.reset();
            }
        }
        for follower in &mut self.followers {
            follower.reset();
        }
        for line in self
            .audio_delay
            .iter_mut()
            .chain(self.over_delay.iter_mut())
            .chain(self.listen_delay.iter_mut())
            .chain(self.dry_delay.iter_mut())
            .chain(self.gain_delay.iter_mut())
        {
            line.reset();
        }
        for frames in &mut self.split_frames {
            frames.reset();
        }
        self.voicing.reset();
        self.gate.reset();
        for pair in &mut self.oversamplers {
            for oversampler in pair {
                oversampler.reset();
            }
        }
        for filter in self.band.iter_mut().chain(self.shelf.iter_mut()) {
            filter.reset();
        }
        for gains in &mut self.gains {
            gains.fill(1.0);
        }
        // ⚠ A reset device reads as a new one: its resting values, never the last block's
        // (the panel measures its level curve on the device it then reads at rest).
        self.readings = [0.0; READINGS];
    }

    fn takes_key(&self) -> bool {
        true
    }

    fn reduction_db(&self) -> Option<f64> {
        Some(f64::from(-self.readings[1]))
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        *out = self.readings;
        true
    }

    fn process(&mut self, block: &mut Block<'_>) {
        hold_finite(&mut block.lanes);
        let [left, right] = &mut block.lanes;
        let frames = left.len().min(right.len());
        let mut at = 0;
        while at < frames {
            let take = (frames - at).min(self.max_block.max(1));
            self.run(&mut left[at..at + take], &mut right[at..at + take], None);
            at += take;
        }
    }

    fn process_keyed(&mut self, block: &mut Block<'_>, key: [&[f64]; CHANNELS]) {
        hold_finite(&mut block.lanes);
        let [left, right] = &mut block.lanes;
        let frames = left.len().min(right.len());
        let mut at = 0;
        while at < frames {
            let take = (frames - at).min(self.max_block.max(1));
            let part = [
                &key[0][at.min(key[0].len())..(at + take).min(key[0].len())],
                &key[1][at.min(key[1].len())..(at + take).min(key[1].len())],
            ];
            self.run(
                &mut left[at..at + take],
                &mut right[at..at + take],
                Some(part),
            );
            at += take;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{render, render_stereo, GATE_RATE};

    /// A de-esser at the gate rate with `values` set.
    fn de_esser_with(values: &[(usize, f64)]) -> DeEsser {
        let spec = registry::find("de_esser").expect("in the roster");
        let mut device = DeEsser::new(spec);
        for (index, value) in values {
            device.set_param(*index, *value);
        }
        device.prepare(GATE_RATE, 512);
        device
    }

    /// Energy in dB of `signal`.
    fn energy_db(signal: &[f64]) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let power = signal.iter().map(|s| s * s).sum::<f64>() / signal.len().max(1) as f64;
        level::power_to_db(power)
    }

    #[test]
    fn the_control_indices_name_the_controls_the_registry_has() {
        let spec = registry::find("de_esser").expect("in the roster");
        assert_eq!(spec.params.len(), COUNT);
        for (index, id) in [
            (THRESHOLD, "threshold"),
            (MODE, "mode"),
            (VOICE_SENSE, "shape_sense"),
            (MIX, "mix"),
            (DETECTION, "detection"),
            (LOOKAHEAD, "lookahead"),
            (STEREO_LINK, "stereo_link"),
            (CHANNELS_MODE, "channels"),
            (TRIGGER, "trigger"),
            (DETECT_SHAPE, "detect_shape"),
            (FULL_BAND, "full_band"),
            (OVERSAMPLING, "oversampling"),
        ] {
            assert_eq!(spec.params[index].id, id, "at {index}");
        }
        assert_eq!(spec.params[MODE].choices, ["Split", "Wide", "Highs"]);
        assert_eq!(spec.params[DETECTION].choices, ["Level", "Voice"]);
    }

    #[test]
    fn the_de_esser_fires_on_sibilance_and_not_on_a_broadband_source() {
        // ⛔ Level mode: band-limited noise at 8 kHz (an "s") is taken down more than broadband
        // noise of the same total level — the band's own level against an absolute threshold.
        let reduction_on = |broadband: bool| {
            let mut device =
                de_esser_with(&[(THRESHOLD, -30.0), (RANGE, 18.0), (FREQUENCY, 8_000.0)]);
            let mut rng = crate::rng::stream(2, "test/de_esser");
            let mut band = Svf::new(Band::band_pass(8_000.0, 0.8), GATE_RATE);
            let raw: Vec<f64> = (0..24_000).map(|_| rng.bipolar()).collect();
            let shaped: Vec<f64> = if broadband {
                raw
            } else {
                raw.iter()
                    .map(|sample| band.process(*sample) * 3.0)
                    .collect()
            };
            #[allow(clippy::cast_precision_loss)]
            let rms = (shaped.iter().map(|s| s * s).sum::<f64>() / shaped.len() as f64).sqrt();
            let input: Vec<f64> = shaped.iter().map(|s| s * 0.3 / rms.max(1e-9)).collect();
            let output = render(&mut device, &input, 128);
            energy_db(&output[12_000..]) - energy_db(&input[12_000..])
        };
        let broadband = reduction_on(true);
        let sibilant = reduction_on(false);
        assert!(
            sibilant < broadband - 3.0,
            "sibilant {sibilant:.2} dB, broadband {broadband:.2} dB"
        );
    }

    #[test]
    fn a_de_esser_leaves_a_tone_with_no_top_end_alone() {
        let reduction = |input: &[f64]| -> f64 {
            let mut device = de_esser_with(&[(MODE, 1.0)]);
            let output = render(&mut device, input, 480);
            energy_db(&output[12_000..]) - energy_db(&input[12_000..])
        };
        let vowel: Vec<f64> = (0..48_000)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let at = n as f64 / GATE_RATE;
                (1..=8)
                    .map(|k| {
                        let k = f64::from(k);
                        0.3 / k * (core::f64::consts::TAU * 220.0 * k * at).sin()
                    })
                    .sum()
            })
            .collect();
        let on_vowel = reduction(&vowel);
        assert!(on_vowel > -0.5, "a vowel was de-essed by {on_vowel:.2} dB");
        let mut rng = crate::rng::stream(3, "test/de_esser/s");
        let mut band = Svf::new(Band::band_pass(8_000.0, 1.5), GATE_RATE);
        let sibilance: Vec<f64> = (0..48_000).map(|_| band.process(rng.bipolar())).collect();
        let on_sibilance = reduction(&sibilance);
        assert!(
            on_sibilance < -3.0,
            "sibilance came down by only {on_sibilance:.2} dB"
        );
    }

    /// ⛔ **The planted scene**: words made of a vowel (a 180 Hz voice with its harmonics under
    /// 3 kHz) and an "s" (noise from 5 to 10 kHz) at a syllable's edge — one starting a word, one
    /// ending one — a bright cymbal in a gap half a second from any voice, and the same cymbal
    /// under a sung vowel. Answers the scene and where each part sits, in samples.
    #[allow(clippy::type_complexity)]
    fn scene() -> (Vec<f64>, [(usize, usize); 2], [(usize, usize); 2]) {
        let rate = GATE_RATE;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let at = |seconds: f64| (seconds * rate) as usize;
        let total = at(4.0);
        let mut signal = vec![0.0_f64; total];
        let mut rng = crate::rng::stream(11, "test/de_esser/scene");
        // The voice.
        let vowel = |from: f64, to: f64, signal: &mut Vec<f64>| {
            for (n, slot) in signal.iter_mut().enumerate().take(at(to)).skip(at(from)) {
                #[allow(clippy::cast_precision_loss)]
                let t = n as f64 / rate;
                let mut sample = 0.0;
                for k in 1..=15 {
                    let k = f64::from(k);
                    sample += 0.25 / k * (core::f64::consts::TAU * 180.0 * k * t).sin();
                }
                *slot += sample;
            }
        };
        vowel(0.40, 0.75, &mut signal);
        vowel(1.30, 1.60, &mut signal);
        vowel(2.90, 3.45, &mut signal);
        // An "s": noise band-passed to 5–10 kHz.
        let hiss = |from: f64,
                    to: f64,
                    level: f64,
                    signal: &mut Vec<f64>,
                    rng: &mut crate::rng::Stream| {
            let mut high = Svf::new(Band::high_pass(5_000.0, 0.7), rate);
            let mut low = Svf::new(Band::low_pass(10_000.0, 0.7), rate);
            for slot in signal.iter_mut().take(at(to)).skip(at(from)) {
                *slot += level * low.process(high.process(rng.bipolar()));
            }
        };
        hiss(0.28, 0.40, 0.5, &mut signal, &mut rng);
        hiss(1.60, 1.72, 0.5, &mut signal, &mut rng);
        // The cymbal: bright noise, decaying.
        let cymbal = |from: f64, signal: &mut Vec<f64>, rng: &mut crate::rng::Stream| {
            let mut high = Svf::new(Band::high_pass(5_000.0, 0.7), rate);
            let start = at(from);
            for (n, slot) in signal
                .iter_mut()
                .enumerate()
                .take(at(from + 0.25))
                .skip(start)
            {
                #[allow(clippy::cast_precision_loss)]
                let t = (n - start) as f64 / rate;
                *slot += 0.6 * (-t / 0.15).exp() * high.process(rng.bipolar());
            }
        };
        cymbal(2.25, &mut signal, &mut rng);
        cymbal(3.05, &mut signal, &mut rng);
        (
            signal,
            [(at(0.29), at(0.39)), (at(1.61), at(1.71))],
            [(at(2.25), at(2.45)), (at(3.05), at(3.25))],
        )
    }

    /// The scene through a de-esser set to `detection`, high band energy change (dB) of each
    /// "s" and each cymbal.
    fn through(detection: f64) -> ([f64; 2], [f64; 2]) {
        through_at(detection, -40.0)
    }

    /// [`through`] at a threshold of its own.
    fn through_at(detection: f64, threshold: f64) -> ([f64; 2], [f64; 2]) {
        let (input, esses, cymbals) = scene();
        let mut device = de_esser_with(&[
            (DETECTION, detection),
            (THRESHOLD, threshold),
            (RANGE, 18.0),
            (FREQUENCY, 7_000.0),
            (WIDTH, 1.5),
        ]);
        let late = device.latency_samples() as usize;
        let output = render(&mut device, &input, 480);
        let mut high = Svf::new(Band::high_pass(4_000.0, 0.7), GATE_RATE);
        let input_high: Vec<f64> = input.iter().map(|s| high.process(*s)).collect();
        let mut high = Svf::new(Band::high_pass(4_000.0, 0.7), GATE_RATE);
        let output_high: Vec<f64> = output.iter().map(|s| high.process(*s)).collect();
        let change = |(from, to): (usize, usize)| {
            energy_db(&output_high[from + late..to + late]) - energy_db(&input_high[from..to])
        };
        (
            [change(esses[0]), change(esses[1])],
            [change(cymbals[0]), change(cymbals[1])],
        )
    }

    #[test]
    fn voice_mode_cuts_the_planted_esses_and_leaves_the_cymbals() {
        // ⛔⛔ **TASK-626's Verify — the planted "s" events cut while a bright cymbal under the same
        // band is left**, by the voicing rule (D4): the cymbal in a gap and the cymbal under a sung
        // vowel both left, both esses — one starting a word, one ending one — taken down.
        let (esses, cymbals) = through(1.0);
        for (which, db) in esses.iter().enumerate() {
            assert!(
                *db < -6.0,
                "the planted \"s\" {which} came down only {db:.2} dB"
            );
        }
        for (which, db) in cymbals.iter().enumerate() {
            assert!(db.abs() < 1.0, "the cymbal {which} moved {db:.2} dB");
        }
        // ⚠ The presence half: Level mode, the same threshold, takes the cymbals down too — so the
        // voicing rule, not the level, is what spared them.
        let (_, cymbals) = through(0.0);
        assert!(
            cymbals.iter().all(|db| *db < -3.0),
            "Level mode left the cymbals at {cymbals:?}: the scene does not test the rule"
        );
    }

    #[test]
    fn voice_mode_at_the_bottom_of_the_threshold_takes_every_s_by_the_range() {
        // ⛔ The reference's single-voice threshold at −∞: every sibilant lowered by about the same
        // amount (the Range), whatever its level — and still by the voicing rule, the cymbals left.
        let (esses, cymbals) = through_at(1.0, -60.0);
        for (which, db) in esses.iter().enumerate() {
            assert!(*db < -8.0, "the \"s\" {which} came down only {db:.2} dB");
        }
        for (which, db) in cymbals.iter().enumerate() {
            assert!(db.abs() < 1.0, "the cymbal {which} moved {db:.2} dB");
        }
    }

    #[test]
    fn the_linear_split_nulls_at_rest_and_takes_its_region_in_linear_phase() {
        // ⛔ Split Phase on Linear: nothing taken is the input one frame late (no phase anywhere);
        // a loud "s" takes the highs down by the Range; the latency is declared and measured.
        let input: Vec<f64> = (0..16_000)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let t = n as f64 / GATE_RATE;
                0.01 * (core::f64::consts::TAU * 300.0 * t).sin()
                    + 0.005 * (core::f64::consts::TAU * 9_000.0 * t).sin()
            })
            .collect();
        for mode in [0.0, 2.0] {
            let mut device = de_esser_with(&[(SPLIT_PHASE, 1.0), (MODE, mode), (THRESHOLD, 0.0)]);
            let late = device.latency_samples() as usize;
            assert_eq!(late, DeEsser::split_frame(GATE_RATE));
            let output = render(&mut device, &input, 256);
            let worst = output[late..]
                .iter()
                .zip(&input)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0_f64, f64::max);
            assert!(worst < 1e-9, "mode {mode}: {worst} of difference at rest");
        }
        let frames = 24_000;
        let trigger = crate::testing::sine(7_000.0, 0.5, frames, GATE_RATE);
        let probe = crate::testing::sine(12_000.0, 0.05, frames, GATE_RATE);
        let loud: Vec<f64> = trigger.iter().zip(&probe).map(|(a, b)| a + b).collect();
        let mut highs = de_esser_with(&[
            (SPLIT_PHASE, 1.0),
            (MODE, 2.0),
            (THRESHOLD, -50.0),
            (RANGE, 12.0),
        ]);
        let output = render(&mut highs, &loud, 256);
        let db = level::to_db(
            crate::testing::magnitude_at(&output[frames / 2..], 12_000.0, GATE_RATE) / 0.05,
        );
        assert!(
            (db + 12.0).abs() < 1.0,
            "the linear highs took {db:.2} dB off 12 kHz"
        );
        for (detection, lookahead, oversampling) in [(0.0, 0.0, 0.0), (1.0, 4.0, 2.0)] {
            let mut device = de_esser_with(&[
                (SPLIT_PHASE, 1.0),
                (DETECTION, detection),
                (LOOKAHEAD, lookahead),
                (OVERSAMPLING, oversampling),
            ]);
            let declared = device.latency_samples() as usize;
            let measured =
                crate::testing::measure_latency(&mut device, declared + 4_096).expect("an impulse");
            assert!(
                measured.abs_diff(declared) <= 1,
                "declared {declared}, measured {measured}"
            );
        }
    }

    #[test]
    fn voice_mode_declares_its_decision_window() {
        let level = de_esser_with(&[]);
        assert_eq!(
            level.latency_samples(),
            0,
            "Level mode at its defaults is zero latency"
        );
        let voice = de_esser_with(&[(DETECTION, 1.0)]);
        let late = voice.latency_samples() as usize;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reach = (VOICED_WITHIN_S * GATE_RATE) as usize;
        assert!(late >= reach && late < reach * 2, "{late} samples");
        // ⛔ And the audio lands where it says, in every mode and factor.
        for (detection, lookahead, oversampling) in [
            (0.0, 0.0, 0.0),
            (0.0, 10.0, 0.0),
            (1.0, 5.0, 1.0),
            (0.0, 0.0, 2.0),
        ] {
            let mut device = de_esser_with(&[
                (DETECTION, detection),
                (LOOKAHEAD, lookahead),
                (OVERSAMPLING, oversampling),
                (MODE, 1.0),
            ]);
            let declared = device.latency_samples() as usize;
            let measured =
                crate::testing::measure_latency(&mut device, declared + 4_096).expect("an impulse");
            assert!(
                measured.abs_diff(declared) <= 1,
                "detection {detection}, lookahead {lookahead}, oversampling {oversampling}: declared {declared}, measured {measured}"
            );
        }
    }

    #[test]
    fn nothing_taken_is_the_input_to_the_bit() {
        // ⛔ Under the threshold every shape passes the sample itself (Split, Wide, Highs).
        let input: Vec<f64> = (0..8_000)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let t = n as f64 / GATE_RATE;
                0.01 * (core::f64::consts::TAU * 300.0 * t).sin()
            })
            .collect();
        for mode in [0.0, 1.0, 2.0] {
            let mut device = de_esser_with(&[(MODE, mode), (THRESHOLD, 0.0)]);
            let output = render(&mut device, &input, 128);
            assert!(
                output
                    .iter()
                    .zip(&input)
                    .all(|(a, b)| a.to_bits() == b.to_bits()),
                "mode {mode} moved a sample it was not reducing"
            );
        }
    }

    #[test]
    fn the_highs_mode_takes_everything_above_the_edge_and_full_band_the_rest() {
        // ⚠ A loud "s" over the threshold: Highs takes 12 kHz down as much as 7 kHz; Split takes
        // 12 kHz down less (it is outside the band); Full Band at 100 % takes 1 kHz down too.
        let run = |mode: f64, full: f64, probe: f64| {
            let mut device = de_esser_with(&[
                (MODE, mode),
                (FULL_BAND, full),
                (THRESHOLD, -50.0),
                (RANGE, 12.0),
                (FREQUENCY, 7_000.0),
                (WIDTH, 1.0),
            ]);
            let frames = 24_000;
            let trigger = crate::testing::sine(7_000.0, 0.5, frames, GATE_RATE);
            let probe_tone = crate::testing::sine(probe, 0.05, frames, GATE_RATE);
            let input: Vec<f64> = trigger
                .iter()
                .zip(&probe_tone)
                .map(|(a, b)| a + b)
                .collect();
            let output = render(&mut device, &input, 256);
            level::to_db(
                crate::testing::magnitude_at(&output[frames / 2..], probe, GATE_RATE) / 0.05,
            )
        };
        let highs = run(2.0, 0.0, 12_000.0);
        let split = run(0.0, 0.0, 12_000.0);
        assert!(highs < -10.0, "Highs took {highs:.2} dB off 12 kHz");
        assert!(
            split > highs + 3.0,
            "Split took {split:.2} dB off 12 kHz, Highs {highs:.2}"
        );
        let low_split = run(0.0, 0.0, 1_000.0);
        let low_full = run(0.0, 100.0, 1_000.0);
        assert!(low_split > -0.5, "Split took {low_split:.2} dB off 1 kHz");
        assert!(
            low_full < -10.0,
            "Full Band took only {low_full:.2} dB off 1 kHz"
        );
    }

    #[test]
    fn the_key_and_the_link_and_the_mid_reach_the_detector() {
        let frames = 24_000;
        let loud = crate::testing::sine(7_000.0, 0.5, frames, GATE_RATE);
        let quiet = crate::testing::sine(7_000.0, 0.005, frames, GATE_RATE);
        // ⛔ The key: a quiet input keyed by a loud "s" is taken down; unkeyed, it is not.
        let mut keyed = de_esser_with(&[(TRIGGER, 1.0), (THRESHOLD, -30.0), (MODE, 1.0)]);
        let mut left = quiet.clone();
        let mut right = quiet.clone();
        let mut block = Block {
            lanes: [&mut left, &mut right],
            notes: &[],
            context: crate::device::Context::default(),
        };
        keyed.process_keyed(&mut block, [&loud, &loud]);
        let db = level::to_db(
            crate::testing::magnitude_at(&left[frames / 2..], 7_000.0, GATE_RATE) / 0.005,
        );
        assert!(db < -6.0, "the key took only {db:.2} dB");
        // ⛔ Link at zero: a loud left does not take the quiet right down; linked, it does.
        let right_of = |link: f64| {
            let mut device = de_esser_with(&[(STEREO_LINK, link), (THRESHOLD, -30.0), (MODE, 1.0)]);
            let (_, r) = render_stereo(&mut device, &loud, &quiet, 256);
            level::to_db(crate::testing::magnitude_at(&r[frames / 2..], 7_000.0, GATE_RATE) / 0.005)
        };
        assert!(
            right_of(0.0).abs() < 0.2,
            "unlinked, the right moved {:.2}",
            right_of(0.0)
        );
        assert!(
            right_of(100.0) < -6.0,
            "linked, the right moved only {:.2}",
            right_of(100.0)
        );
        // ⛔ Mid only: an "s" all in the side is left alone; in the mid, taken.
        let negated: Vec<f64> = loud.iter().map(|s| -s).collect();
        let mut mid = de_esser_with(&[(CHANNELS_MODE, 1.0), (THRESHOLD, -30.0), (MODE, 1.0)]);
        let (l, _) = render_stereo(&mut mid, &loud, &negated, 256);
        let side =
            level::to_db(crate::testing::magnitude_at(&l[frames / 2..], 7_000.0, GATE_RATE) / 0.5);
        assert!(
            side.abs() < 0.2,
            "a mid-only de-esser moved the side by {side:.2} dB"
        );
    }

    #[test]
    fn listen_plays_the_detector_and_what_was_taken() {
        let frames = 24_000;
        let loud = crate::testing::sine(7_000.0, 0.5, frames, GATE_RATE);
        let mut detector = de_esser_with(&[(LISTEN, 1.0), (FREQUENCY, 7_000.0)]);
        let heard = render(&mut detector, &loud, 256);
        let db = level::to_db(
            crate::testing::magnitude_at(&heard[frames / 2..], 7_000.0, GATE_RATE) / 0.5,
        );
        assert!(
            db.abs() < 0.5,
            "the detector at its own centre read {db:.2} dB"
        );
        let mut delta = de_esser_with(&[(LISTEN, 2.0), (THRESHOLD, -30.0), (MODE, 1.0)]);
        let taken = render(&mut delta, &loud, 256);
        let mut wet = de_esser_with(&[(THRESHOLD, -30.0), (MODE, 1.0)]);
        let kept = render(&mut wet, &loud, 256);
        for n in frames / 2..frames {
            assert!(
                (taken[n] + kept[n] - loud[n]).abs() < 1e-9,
                "delta and output do not sum to the input at {n}"
            );
        }
    }

    #[test]
    fn oversampling_takes_the_same_amount() {
        let frames = 24_000;
        let loud = crate::testing::sine(7_000.0, 0.5, frames, GATE_RATE);
        let taken = |factor: f64| {
            let mut device =
                de_esser_with(&[(OVERSAMPLING, factor), (THRESHOLD, -30.0), (RANGE, 12.0)]);
            let out = render(&mut device, &loud, 256);
            level::to_db(crate::testing::magnitude_at(&out[frames / 2..], 7_000.0, GATE_RATE) / 0.5)
        };
        let base = taken(0.0);
        for factor in [1.0, 2.0] {
            let over = taken(factor);
            assert!(
                (over - base).abs() < 0.3,
                "{factor}: {over:.2} against {base:.2}"
            );
        }
    }

    /// ⚠ **What the heaviest settings cost**, printed (`--ignored --nocapture`): a measurement for
    /// the report and TASK-636's budget, not a gate.
    #[test]
    #[ignore = "a measurement, read by hand"]
    fn what_the_heaviest_settings_cost() {
        let (input, _, _) = scene();
        #[allow(clippy::cast_precision_loss)]
        let seconds = input.len() as f64 / GATE_RATE;
        for (name, settings) in [
            ("Level, Split (defaults)", vec![]),
            ("Voice, Split", vec![(DETECTION, 1.0)]),
            (
                "Voice, Highs, full band, 4x",
                vec![
                    (DETECTION, 1.0),
                    (MODE, 2.0),
                    (FULL_BAND, 30.0),
                    (OVERSAMPLING, 2.0),
                ],
            ),
        ] {
            let mut device = de_esser_with(&settings);
            let started = std::time::Instant::now();
            let _ = render(&mut device, &input, 128);
            let spent = started.elapsed().as_secs_f64();
            println!(
                "{name}: {:.2} % of one core in real time",
                100.0 * spent / seconds
            );
        }
    }
}
