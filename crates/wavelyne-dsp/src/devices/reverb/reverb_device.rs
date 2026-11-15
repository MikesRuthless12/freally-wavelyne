// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Reverb
// ─────────────────────────────────────────────────────────────────────────────
//
// ⛔⛔ TASK-643 — **the flagship reverb**: twenty-two modes and three colour eras
// of ours over the crate's one network (`voicing`), early reflections, a
// build-up, input and output echoes and a shaped multitap (`early`), a
// decay-rate EQ in the tank (`crate::fdn`'s decay bands) and a six-band post EQ
// (`post_eq`), distance, character, thickness, brightness, width, ducking,
// compression, a de-esser on the input, an auto gate, a sweep filter (its LFO
// free or synced), freeze,
// a dry delay, trims, balance and a click-free bypass — and every one of them
// at rest by default, so an old project sounds as it did
// (`the_defaults_sound_as_they_did_before_the_flagship`).

use super::early::{BuildUp, Early, Shaped, ECHO_PATTERNS, LONGEST_ECHO, LONGEST_PATTERN_S};
use super::post_eq::{Placement, PostBand, PostEq, PostShape, POST_BANDS};
use super::voicing::{coarsen, quantise, saturate, Motion, Movement, ERAS, MODES};
use super::{reverb_device, widen, Chorus, ReverbChannel};
use crate::delay::{AllPass, DelayLine};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS, READINGS};
use crate::devices::{bound_feedback, gain_reduction_db, DryPath, Params, Smoothed, DIVISIONS};
use crate::envelope::{Detection, Follower};
use crate::fdn::{DecayBand, DecayShape, Fdn, DECAY_BANDS, LINES};
use crate::filter::{butterworth_q, Band, Svf};
use crate::level;

// `Wavelyne Reverb`'s control indices, in panel order.
/// How big the space is.
pub(super) const SIZE: usize = 0;
/// How long the tail is.
pub(super) const DECAY: usize = 1;
/// The gap before the tail starts.
pub(super) const PREDELAY: usize = 2;
/// How smeared the input is.
pub(super) const DIFFUSION: usize = 3;
/// Where the tail's top starts coming off.
pub(super) const DAMPING: usize = 4;
/// How much longer the bass rings than the rest.
pub(super) const LOW_DECAY: usize = 5;
/// How much the lines wander.
pub(super) const MODULATION: usize = 6;
/// How wide the two taps are.
pub(super) const WIDTH: usize = 7;
/// Low cut on the wet path.
pub(super) const LOW_CUT: usize = 8;
/// High cut on the wet path.
pub(super) const HIGH_CUT: usize = 9;
/// Hold the tail.
pub(super) const FREEZE: usize = 10;
/// Dry/wet.
pub(super) const MIX: usize = 11;
// ── TASK-643, appended ──────────────────────────────────────────────────────
/// Which of the twenty-two modes.
pub(super) const MODE: usize = 12;
/// Which colour era.
pub(super) const ERA: usize = 13;
/// Seconds, or the room's own decay scaled.
pub(super) const DECAY_MODE: usize = 14;
/// The room's own decay, scaled.
pub(super) const DECAY_SCALE: usize = 15;
/// How slowly it builds, in milliseconds.
pub(super) const ATTACK: usize = 16;
/// How dense the tail's echoes are.
pub(super) const LATE_DIFFUSION: usize = 17;
/// How fast the lines wander.
pub(super) const RATE: usize = 18;
/// Where Low Decay's band ends.
pub(super) const BASS_CROSSOVER: usize = 19;
/// The early reflections' level, against the mode's own.
pub(super) const EARLY_LEVEL: usize = 20;
/// The tail's level.
pub(super) const LATE_LEVEL: usize = 21;
/// Which early-reflection pattern.
pub(super) const EARLY_PATTERN: usize = 22;
/// How far the early reflections spread.
pub(super) const EARLY_SIZE: usize = 23;
/// How much of the early field is fed round again.
pub(super) const EARLY_FEEDBACK: usize = 24;
/// How different the two sides' reflections are.
pub(super) const REFLECTION_SPREAD: usize = 25;
/// The early reflections' top: the walls' material.
pub(super) const EARLY_TONE: usize = 26;
/// The pre-delay, free or synced.
pub(super) const PREDELAY_SYNC: usize = 27;
/// A synced pre-delay's dotted and triplet offset.
pub(super) const PREDELAY_OFFSET: usize = 28;
/// How late the dry is, so the reverb can come first.
pub(super) const DRY_DELAY: usize = 29;
/// Close to far.
pub(super) const DISTANCE: usize = 30;
/// Transparent, through reflections and echoes, to a chorus.
pub(super) const CHARACTER: usize = 31;
/// Airy and sparse to thick.
pub(super) const THICKNESS: usize = 32;
/// The balance of the top against the bottom.
pub(super) const BRIGHTNESS: usize = 33;
/// How much each input feeds the other side.
pub(super) const CROSS_FEED: usize = 34;
/// How far the tail ducks under the input.
pub(super) const DUCK: usize = 35;
/// How fast the ducking lets go.
pub(super) const DUCK_RELEASE: usize = 36;
/// How hard the tail is compressed.
pub(super) const COMPRESSION: usize = 37;
/// How hard the input's sibilance is held back from the tank.
pub(super) const DE_ESS: usize = 38;
/// Cut the tail after a hit.
pub(super) const AUTO_GATE: usize = 39;
/// How long the gate holds open.
pub(super) const GATE_HOLD: usize = 40;
/// The hold, free or synced.
pub(super) const GATE_SYNC: usize = 41;
/// The shaped tail: reverse, gated, natural.
pub(super) const TAIL_SHAPE: usize = 42;
/// Where a natural shaped tail's second slope begins.
pub(super) const BREAK_TIME: usize = 43;
/// How far it has fallen there.
pub(super) const BREAK_LEVEL: usize = 44;
/// Which input-echo pattern.
pub(super) const INPUT_ECHOES: usize = 45;
/// The input echoes' time.
pub(super) const ECHO_TIME: usize = 46;
/// Their level.
pub(super) const ECHO_LEVEL: usize = 47;
/// Out, or into the reverb.
pub(super) const ECHO_ROUTE: usize = 48;
/// How much of the reverb comes back as echoes.
pub(super) const OUTPUT_ECHOES: usize = 49;
/// How far apart.
pub(super) const ECHO_SPACING: usize = 50;
/// Their top.
pub(super) const ECHO_TONE: usize = 51;
/// The input's clipper.
pub(super) const DRIVE: usize = 52;
/// The analogue output stage.
pub(super) const ANALOG: usize = 53;
/// The tank's word length.
pub(super) const BIT_DEPTH: usize = 54;
/// Amplitude movement on the input.
pub(super) const INPUT_MOTION: usize = 55;
/// A pitch-moved copy of the tail.
pub(super) const OUTPUT_CHORUS: usize = 56;
/// The sweep filter: off, an envelope or an LFO.
pub(super) const SWEEP: usize = 57;
/// Where it sits.
pub(super) const SWEEP_FREQUENCY: usize = 58;
/// How resonant.
pub(super) const RESONANCE: usize = 59;
/// How far it moves, in either direction.
pub(super) const SWEEP_DEPTH: usize = 60;
/// How fast its LFO runs.
pub(super) const SWEEP_RATE: usize = 61;
/// The input trim.
pub(super) const INPUT: usize = 62;
/// The output trim.
pub(super) const OUTPUT: usize = 63;
/// The input's pan.
pub(super) const PAN: usize = 64;
/// The tail's balance.
pub(super) const BALANCE: usize = 65;
/// The click-free bypass.
pub(super) const BYPASS: usize = 66;
/// The decay-rate EQ's first control: four per band.
pub(super) const DECAY_EQ: usize = 67;
/// The post EQ's first control: six per band.
pub(super) const POST_EQ: usize = DECAY_EQ + 4 * DECAY_BANDS;
/// The post EQ's Auto Gain.
pub(super) const AUTO_GAIN: usize = POST_EQ + 6 * POST_BANDS;
/// The sweep's LFO, free or locked to the tempo.
pub(super) const SWEEP_SYNC: usize = AUTO_GAIN + 1;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = SWEEP_SYNC + 1;

/// ⛔ **How long the pre-delay line is, in seconds** — the longest pre-delay
/// (a synced one, capped at a second), plus the furthest early reflection,
/// build-up or input echo read from it.
const LINE_S: f64 = 3.2;
/// The longest synced pre-delay, in seconds.
const MAX_SYNCED_PREDELAY_S: f64 = 1.0;
/// The longest output-echo line, in seconds: four echoes at 500 ms.
const ECHO_LINE_S: f64 = 2.1;
/// How many samples between a sweep filter's coefficient updates.
const SWEEP_EVERY: usize = 16;

/// ⛔ **The decay a size calls its own**, in seconds — Decay Mode's Follow
/// Size: two metres a 0.2 s ambience, sixty a 10 s cathedral, log-spaced
/// between, so the one Size control glides through every room and the decay
/// follows it.
fn own_decay(size_m: f64) -> f64 {
    let travel = (size_m.clamp(2.0, 60.0) / 2.0).ln() / 30.0_f64.ln();
    0.2 * 50.0_f64.powf(travel)
}

/// A level control in decibels as a gain, with its bottom as silence.
fn level_or_off(db: f64) -> f64 {
    if db <= -40.0 {
        0.0
    } else {
        level::from_db(db)
    }
}

/// ⛔ **The auto gate** — the tail cut after a hit.
///
/// ▶ **Threshold and timing are automatic**, tuned for single drum hits: the
/// gate opens while the input is within 24 dB of its own recent peak, holds
/// for the Gate Hold after it falls below, then closes in an eighth of the
/// hold (10–80 ms). A gated reverb with nothing to tune but how long.
#[derive(Clone, Copy, Debug)]
struct AutoGate {
    /// The input's level.
    level: Follower,
    /// Its recent peak, falling slowly.
    peak: f64,
    /// How much of the peak is kept per sample.
    peak_fall: f64,
    /// Samples of hold left.
    hold_left: usize,
    /// The gain on the tail.
    gain: f64,
}

impl AutoGate {
    /// Closed.
    fn new(sample_rate: f64) -> Self {
        Self {
            level: Follower::new(Detection::Peak, 0.0005, 0.03, sample_rate),
            peak: 0.0,
            peak_fall: (-1.0 / sample_rate.max(1.0)).exp(),
            hold_left: 0,
            gain: 0.0,
        }
    }

    /// Closed again.
    fn reset(&mut self) {
        self.level.reset();
        self.peak = 0.0;
        self.hold_left = 0;
        self.gain = 0.0;
    }

    /// One sample: `input` heard, the tail's gain out.
    fn process(&mut self, input: f64, hold: usize, sample_rate: f64) -> f64 {
        let level = self.level.process(input);
        self.peak = level.max(self.peak * self.peak_fall);
        let open = level > 1e-5 && level > self.peak * 0.063;
        if open {
            self.hold_left = hold;
        } else {
            self.hold_left = self.hold_left.saturating_sub(1);
        }
        let target = if open || self.hold_left > 0 { 1.0 } else { 0.0 };
        #[allow(clippy::cast_precision_loss)]
        let release_s = (hold as f64 / sample_rate / 8.0).clamp(0.01, 0.08);
        let seconds = if target > self.gain { 0.001 } else { release_s };
        let pole = (-1.0 / (seconds * sample_rate)).exp();
        self.gain = crate::filter::flush_denormal(pole.mul_add(self.gain - target, target));
        self.gain
    }
}

/// `Wavelyne Reverb` — the algorithmic room and hall.
pub(crate) struct Reverb {
    /// Its controls.
    params: Params,
    /// The tank.
    tank: Fdn,
    /// The front and back ends, per channel.
    channels: [ReverbChannel; CHANNELS],
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// Width, smoothed.
    width: Smoothed,
    /// Where the slow modulation has got to, in cycles.
    phase: f64,
    /// The rate it was prepared at.
    sample_rate: f64,
    // ── TASK-643 ─────────────────────────────────────────────────────────────
    /// ⛔ The lines' movement, for every law but the plain sine.
    movement: Movement,
    /// The early reflections.
    early: Early,
    /// The early reflections' wall material, per side.
    early_tone: [Svf; CHANNELS],
    /// The room machine's early diffusers, per side.
    early_diffusers: [[AllPass; 2]; CHANNELS],
    /// The early field last heard, for its feedback.
    early_last: [f64; CHANNELS],
    /// The build-up ramp.
    build: BuildUp,
    /// The shaped multitap.
    shaped: Shaped,
    /// The input trim.
    input_gain: Smoothed,
    /// The output trim.
    output_gain: Smoothed,
    /// The early level.
    early_gain: Smoothed,
    /// The late level.
    late_gain: Smoothed,
    /// ⛔ What reaches the tank: one, or nothing while frozen.
    feed: Smoothed,
    /// The bypass, `0` processing and `1` dry.
    bypass: Smoothed,
    /// The dry, delayed by the Dry Delay — per channel.
    dry: [DryPath; CHANNELS],
    /// The era's band limit on the way in, two sections per channel.
    era_in: [[Svf; 2]; CHANNELS],
    /// The era's band limit on the way out, two sections per channel.
    era_out: [[Svf; 2]; CHANNELS],
    /// The era's held samples, in and out.
    held: [[f64; CHANNELS]; 2],
    /// Where the hold has got to.
    hold_at: usize,
    /// The aperture's brightening, per channel.
    aperture: [Svf; CHANNELS],
    /// The cathedral's and the distance's roll-off, per channel.
    air: [Svf; CHANNELS],
    /// Brightness: a low and a high shelf per channel.
    tilt: [[Svf; 2]; CHANNELS],
    /// The de-esser's band, per channel.
    sibilance: [Svf; CHANNELS],
    /// The de-esser's level.
    sibilance_level: Follower,
    /// The ducker's ear on the dry.
    ducker: Follower,
    /// The compressor's ear on the tail.
    squeeze: Follower,
    /// The auto gate.
    gate: AutoGate,
    /// The sweep filter, per channel.
    sweep: [Svf; CHANNELS],
    /// The sweep's envelope.
    sweep_level: Follower,
    /// The sweep's LFO, in cycles.
    sweep_phase: f64,
    /// Samples until the sweep's next update.
    sweep_countdown: usize,
    /// The output echoes' lines.
    echo_lines: [DelayLine; CHANNELS],
    /// The output echoes' tone.
    echo_tone: [Svf; CHANNELS],
    /// The output chorus — the reverbs' one.
    chorus: Chorus,
    /// The input motion's phase, in cycles.
    motion_phase: f64,
    /// The analogue stage's roll-off, per channel.
    analog_tone: [Svf; CHANNELS],
    /// The post EQ.
    post: PostEq,
    /// ⛔ **The face's live readings** — see [`StockDevice::readings`]: the
    /// RT60 the tank is set to (Follow Size's "resulting time"), the early
    /// level, the most the tail's dynamics took off (dB), the auto gate's
    /// gain, the input and output peaks, the mode and the era.
    readings: [f32; READINGS],
    /// ⛔ TASK-679C: where the last block placed the early field — the pre-delay it is read
    /// behind (s) and its Early Size — for [`Self::early_taps`].
    early_place: (f64, f64),
}

impl Reverb {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        let rate = 48_000.0;
        Self {
            params: Params::new(spec),
            tank: Fdn::new(rate),
            channels: [
                ReverbChannel::with_line(rate, LINE_S),
                ReverbChannel::with_line(rate, LINE_S),
            ],
            mix: Smoothed::glide(0.25),
            width: Smoothed::glide(1.0),
            phase: 0.0,
            sample_rate: rate,
            movement: Movement::new(),
            early: Early::new(),
            early_tone: [Svf::default(); CHANNELS],
            early_diffusers: Self::early_diffusers(rate),
            early_last: [0.0; CHANNELS],
            build: BuildUp::new(),
            shaped: Shaped::new(rate),
            input_gain: Smoothed::glide(1.0),
            output_gain: Smoothed::glide(1.0),
            early_gain: Smoothed::glide(0.0),
            late_gain: Smoothed::glide(1.0),
            feed: Smoothed::glide(1.0),
            bypass: Smoothed::glide(0.0),
            dry: [DryPath::default(), DryPath::default()],
            era_in: [[Svf::default(); 2]; CHANNELS],
            era_out: [[Svf::default(); 2]; CHANNELS],
            held: [[0.0; CHANNELS]; 2],
            hold_at: 0,
            aperture: [Svf::default(); CHANNELS],
            air: [Svf::default(); CHANNELS],
            tilt: [[Svf::default(); 2]; CHANNELS],
            sibilance: [Svf::default(); CHANNELS],
            sibilance_level: Follower::new(Detection::Peak, 0.001, 0.06, rate),
            ducker: Follower::new(Detection::Peak, 0.002, 0.15, rate),
            squeeze: Follower::new(Detection::Rms, 0.01, 0.15, rate),
            gate: AutoGate::new(rate),
            sweep: [Svf::default(); CHANNELS],
            sweep_level: Follower::new(Detection::Peak, 0.005, 0.2, rate),
            sweep_phase: 0.0,
            sweep_countdown: 0,
            echo_lines: [DelayLine::new(8), DelayLine::new(8)],
            echo_tone: [Svf::default(); CHANNELS],
            chorus: Chorus::new(0.0),
            motion_phase: 0.0,
            analog_tone: [Svf::default(); CHANNELS],
            post: PostEq::new(),
            readings: [0.0; READINGS],
            early_place: (0.0, 1.0),
        }
    }

    /// The room machine's two short diffusers per side, at `rate`.
    fn early_diffusers(rate: f64) -> [[AllPass; 2]; CHANNELS] {
        let scale = rate / 48_000.0;
        core::array::from_fn(|side| {
            core::array::from_fn(|index| {
                let base = [131.0, 191.0][index];
                #[allow(clippy::cast_precision_loss)]
                let skew = 1.0 + 0.11 * side as f64;
                AllPass::new((base * scale * skew).round(), 0.0)
            })
        })
    }

    /// ⛔ **The RT60 the tank is asked for**, in seconds — the Decay control,
    /// or in Follow Size the size's own decay scaled by Decay Scale.
    fn decay_s(&self) -> f64 {
        if self.params.index_at(reverb_device::DECAY_MODE) == 1 {
            own_decay(self.params.get(reverb_device::SIZE))
                * self.params.get(reverb_device::DECAY_SCALE)
                / 100.0
        } else {
            self.params.get(reverb_device::DECAY)
        }
    }

    /// The decay-rate EQ's bands, as their controls say.
    fn decay_bands(&self) -> [DecayBand; DECAY_BANDS] {
        core::array::from_fn(|band| {
            let at = DECAY_EQ + band * 4;
            DecayBand {
                shape: match self.params.index_at(at) {
                    1 => DecayShape::Bell,
                    2 => DecayShape::LowShelf,
                    3 => DecayShape::HighShelf,
                    4 => DecayShape::Notch,
                    _ => DecayShape::Off,
                },
                freq_hz: self.params.get(at + 1),
                multiplier: self.params.get(at + 2),
                q: self.params.get(at + 3),
            }
        })
    }

    /// The post EQ's bands, as their controls say.
    fn post_bands(&self) -> [PostBand; POST_BANDS] {
        core::array::from_fn(|band| {
            let at = POST_EQ + band * 6;
            PostBand {
                shape: PostShape::at(self.params.index_at(at)),
                freq_hz: self.params.get(at + 1),
                gain_db: self.params.get(at + 2),
                q: self.params.get(at + 3),
                slope: self.params.index_at(at + 4),
                placement: Placement::at(self.params.index_at(at + 5)),
            }
        })
    }

    /// ⛔ **A tempo-synced time**, in samples: the division at `index` of
    /// [`DIVISIONS`] at `tempo`, or `None` when the selector is on Free.
    fn synced(index: usize, tempo_bpm: f64, sample_rate: f64) -> Option<f64> {
        let quarters = *DIVISIONS.get(index)?;
        (quarters > 0.0).then(|| quarters * 60.0 / tempo_bpm.max(1.0) * sample_rate)
    }

    /// ⛔ **The early reflections' level** — the mode's own, trimmed by Early
    /// Level, quietened by Distance and raised by Character's reflections.
    fn early_target(&self) -> f64 {
        let voicing = MODES[self.params.index_at(MODE).min(MODES.len() - 1)];
        let distance = self.params.get(DISTANCE) / 100.0;
        let echoes = (self.params.get(CHARACTER) / 100.0).min(0.5) / 0.5;
        voicing.early
            * level_or_off(self.params.get(EARLY_LEVEL))
            * 0.8f64.mul_add(-distance, 1.0)
            * 2.0f64.mul_add(echoes, 1.0)
    }

    /// Dry delay in samples.
    fn dry_delay_samples(&self) -> usize {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = (self.params.get(reverb_device::DRY_DELAY) / 1_000.0 * self.sample_rate)
            .round() as usize;
        samples
    }

    /// ⛔ TASK-679C, **the early reflections as the last block played them** — each one's
    /// arrival after the hit (s) and its gain, per side, the mode's level, Early Level, Distance
    /// and Character in it. The count written: none while the early field is off.
    pub(crate) fn early_taps(
        &self,
        out: &mut [[(f64, f64); super::EARLY_TAPS]; CHANNELS],
    ) -> usize {
        let level = self.early_target();
        if level <= 0.0 {
            return 0;
        }
        let (base_s, size) = self.early_place;
        self.early.taps(base_s, size, level, out)
    }

    /// ⛔ TASK-654, **what the face draws at `freq_hz`**, as the last block set the device: how
    /// long the tank rings there (s) and what the post EQ does there (dB, Auto Gain's return
    /// included) — `crate::devices::m13b_curves`.
    pub(crate) fn drawn_at(&self, freq_hz: f64) -> (f64, f64) {
        (
            self.tank.rt60_at(freq_hz),
            self.post.response_db(freq_hz) + self.post.makeup_db(),
        )
    }
}

impl StockDevice for Reverb {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.tank = Fdn::new(sample_rate);
        self.channels = [
            ReverbChannel::with_line(sample_rate, LINE_S),
            ReverbChannel::with_line(sample_rate, LINE_S),
        ];
        self.mix.prepare(sample_rate);
        self.width.prepare(sample_rate);
        for smoothed in [
            &mut self.input_gain,
            &mut self.output_gain,
            &mut self.early_gain,
            &mut self.late_gain,
            &mut self.feed,
            &mut self.bypass,
        ] {
            smoothed.prepare(sample_rate);
        }
        self.early_diffusers = Self::early_diffusers(sample_rate);
        self.shaped = Shaped::new(sample_rate);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let dry_reserve = (0.161 * sample_rate) as usize + 2;
        for path in &mut self.dry {
            path.prepare(dry_reserve);
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let echo = (ECHO_LINE_S * sample_rate) as usize + 8;
        self.echo_lines = [DelayLine::new(echo), DelayLine::new(echo)];
        self.chorus = Chorus::new(sample_rate);
        self.sibilance_level = Follower::new(Detection::Peak, 0.001, 0.06, sample_rate);
        self.ducker = Follower::new(Detection::Peak, 0.002, 0.15, sample_rate);
        self.squeeze = Follower::new(Detection::Rms, 0.01, 0.15, sample_rate);
        self.gate = AutoGate::new(sample_rate);
        self.sweep_level = Follower::new(Detection::Peak, 0.005, 0.2, sample_rate);
        self.settle();
        self.reset();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(reverb_device::MIX) / 100.0);
        self.width
            .jump(self.params.get(reverb_device::WIDTH) / 100.0);
        self.input_gain
            .jump(level::from_db(self.params.get(reverb_device::INPUT)));
        self.output_gain
            .jump(level::from_db(self.params.get(reverb_device::OUTPUT)));
        self.late_gain
            .jump(level_or_off(self.params.get(reverb_device::LATE_LEVEL)));
        self.early_gain.jump(self.early_target());
        self.feed.jump(if self.params.on(reverb_device::FREEZE) {
            0.0
        } else {
            1.0
        });
        self.bypass.jump(if self.params.on(reverb_device::BYPASS) {
            1.0
        } else {
            0.0
        });
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **A pre-delay is not latency.** It is the gap a producer asked for
        // between the sound and its reflection, and compensating it would move
        // every other track back to remove exactly the thing that was set. The
        // wet path is late on purpose; the dry path is not late at all.
        //
        // ⛔ TASK-643: **unless the Dry Delay makes it so.** A pre-delay below
        // zero — the reverb before its source — is the DRY held back, and a dry
        // held back is a device that is late: declared, so the graph pulls the
        // whole output early and the tail arrives ahead of the note.
        u32::try_from(self.dry_delay_samples()).unwrap_or(u32::MAX)
    }

    fn reset(&mut self) {
        self.tank.reset();
        for channel in &mut self.channels {
            channel.reset();
        }
        self.phase = 0.0;
        self.movement.restart();
        self.early.reset();
        self.early_last = [0.0; CHANNELS];
        for filter in self
            .early_tone
            .iter_mut()
            .chain(self.aperture.iter_mut())
            .chain(self.air.iter_mut())
            .chain(self.sibilance.iter_mut())
            .chain(self.sweep.iter_mut())
            .chain(self.echo_tone.iter_mut())
            .chain(self.analog_tone.iter_mut())
            .chain(self.era_in.iter_mut().flatten())
            .chain(self.era_out.iter_mut().flatten())
            .chain(self.tilt.iter_mut().flatten())
        {
            filter.reset();
        }
        for stage in self.early_diffusers.iter_mut().flatten() {
            stage.reset();
        }
        self.shaped.reset();
        for path in &mut self.dry {
            path.reset();
        }
        self.held = [[0.0; CHANNELS]; 2];
        self.hold_at = 0;
        self.sibilance_level.reset();
        self.ducker.reset();
        self.squeeze.reset();
        self.gate.reset();
        self.sweep_level.reset();
        self.sweep_phase = 0.0;
        self.sweep_countdown = 0;
        for line in &mut self.echo_lines {
            line.reset();
        }
        self.chorus.reset();
        self.motion_phase = 0.0;
        self.post.reset();
    }

    #[allow(clippy::too_many_lines)]
    fn process(&mut self, block: &mut Block<'_>) {
        let rate = self.sample_rate;
        let voicing = MODES[self.params.index_at(MODE).min(MODES.len() - 1)];
        let era = ERAS[self.params.index_at(ERA).min(ERAS.len() - 1)];
        self.movement.seed(block.context.seed);

        // ── The tank ────────────────────────────────────────────────────────
        let size = self.params.get(reverb_device::SIZE) / 20.0;
        self.tank.set_size(size * voicing.size);
        let decay = self.decay_s();
        self.tank.set_decay(decay, self.sample_rate);
        let brightness = self.params.get(BRIGHTNESS) / 100.0;
        let mut damping = self.params.get(reverb_device::DAMPING) * 1_000.0 * voicing.damping;
        if brightness != 0.0 {
            damping *= (2.0 * brightness).exp2();
        }
        self.tank.set_damping(damping, self.sample_rate);
        let low_decay = if voicing.low_decay {
            self.params.get(reverb_device::LOW_DECAY)
        } else {
            1.0
        };
        self.tank
            .set_low_decay(low_decay, self.params.get(BASS_CROSSOVER), self.sample_rate);
        let frozen = self.params.on(reverb_device::FREEZE);
        self.tank.set_frozen(frozen);
        let character = self.params.get(CHARACTER) / 100.0;
        let thickness = self.params.get(THICKNESS) / 100.0;
        let distance = self.params.get(DISTANCE) / 100.0;
        // ⛔ Density: Late Diffusion, thinned by Thickness below its middle and
        // by Character's late echoes up to its middle, and the mode's own.
        let echoes = character.min(0.5) / 0.5;
        let density = self.params.get(LATE_DIFFUSION) / 100.0
            * (thickness / 0.5).min(1.0)
            * 0.6f64.mul_add(-echoes, 1.0)
            * voicing.density;
        self.tank.set_density(density);
        self.tank.set_decay_bands(&self.decay_bands());

        // ⚠ Thickness at its middle is no factor at all, not one computed.
        let thick_diffusion = if thickness == 0.5 {
            1.0
        } else {
            0.8f64.mul_add(thickness, 0.6)
        };
        let diffusion = self.params.get(reverb_device::DIFFUSION) / 100.0
            * 0.85
            * voicing.diffusion
            * thick_diffusion;
        let low_cut = self.params.get(reverb_device::LOW_CUT);
        let high_cut = self.params.get(reverb_device::HIGH_CUT);
        for channel in &mut self.channels {
            channel.set_diffusion(diffusion);
            channel.set_tone(low_cut, high_cut, self.sample_rate);
        }

        // ⛔ The pre-delay, free or synced.
        let predelay = match Self::synced(
            self.params.index_at(PREDELAY_SYNC),
            block.context.tempo_bpm,
            rate,
        ) {
            Some(samples) => (samples * self.params.get(PREDELAY_OFFSET) / 100.0)
                .min(MAX_SYNCED_PREDELAY_S * rate),
            None => self.params.get(reverb_device::PREDELAY) / 1_000.0 * self.sample_rate,
        };
        // ⚠ Up to two samples of wander. More is a chorus on the tail, which is
        // a different device; less does not stop a long tail ringing.
        let chorus_depth = (character - 0.5).max(0.0) / 0.5 * 8.0;
        let modulation = (self.params.get(reverb_device::MODULATION) / 100.0 * 2.0)
            .mul_add(voicing.depth, chorus_depth);
        let step = self.params.get(RATE) / self.sample_rate;
        let plain_motion = voicing.motion == Motion::Sine && era.jitter == 0.0;
        let era_scale = rate / 48_000.0;

        // ── What is in front of it ──────────────────────────────────────────
        let attack =
            (self.params.get(ATTACK) + voicing.build_ms + distance * 40.0) / 1_000.0 * rate;
        let early_level = self.early_target();
        self.early_gain.set(early_level);
        let early_on = early_level > 0.0 || !self.early_gain.rests_at(0.0);
        if early_on {
            self.early.design(
                self.params.index_at(EARLY_PATTERN),
                self.params.index_at(REFLECTION_SPREAD),
            );
            let tone = Band::high_shelf(3_000.0, 0.7, self.params.get(EARLY_TONE));
            for filter in &mut self.early_tone {
                filter.set(tone, rate);
            }
            for stage in self.early_diffusers.iter_mut().flatten() {
                stage.set_gain(if voicing.early_diffused {
                    diffusion
                } else {
                    0.0
                });
            }
        }
        let early_size = self.params.get(EARLY_SIZE) / 100.0;
        let early_feedback = self.params.get(EARLY_FEEDBACK) / 100.0;
        let early_tone_on = self.params.get(EARLY_TONE) != 0.0;
        let line_room = self.channels[0].predelay.max_delay();
        let early_base = predelay.min(line_room - LONGEST_PATTERN_S * 4.0 * rate);
        self.early_place = (early_base / rate, early_size);

        let shaped_length = if voicing.shaped {
            self.shaped.draw(
                self.params.get(TAIL_SHAPE) / 100.0,
                self.params.get(BREAK_TIME) / 100.0,
                self.params.get(BREAK_LEVEL),
            );
            (decay.min(super::early::SHAPED_LONGEST_S) * rate).min(self.shaped.capacity())
        } else {
            0.0
        };

        let echo_pattern = self.params.index_at(INPUT_ECHOES);
        let echo_taps: &[(f64, f64)] = if echo_pattern > 0 {
            ECHO_PATTERNS[(echo_pattern - 1).min(ECHO_PATTERNS.len() - 1)]
        } else {
            &[]
        };
        let echo_time =
            (self.params.get(ECHO_TIME) / 1_000.0 * rate).min((line_room - 8.0) / LONGEST_ECHO);
        let echo_level = level::from_db(self.params.get(ECHO_LEVEL));
        let echo_into = self.params.index_at(ECHO_ROUTE) == 1;

        // ── The input stage ─────────────────────────────────────────────────
        self.input_gain
            .set(level::from_db(self.params.get(reverb_device::INPUT)));
        let pan = self.params.get(PAN) / 100.0;
        let (pan_left, pan_right) = level::balance_gains(pan);
        let cross = self.params.get(CROSS_FEED) / 100.0 * 0.5;
        let drive = level::from_db(self.params.get(DRIVE));
        let bits = self.params.get(BIT_DEPTH);
        let grit = voicing.grit;
        let motion = self.params.get(INPUT_MOTION) / 100.0;
        let de_ess = self.params.get(DE_ESS) / 100.0;
        if de_ess > 0.0 {
            let band = Band::high_pass(5_000.0, core::f64::consts::FRAC_1_SQRT_2);
            for filter in &mut self.sibilance {
                filter.set(band, rate);
            }
        }
        let thick_drive = (thickness - 0.5).max(0.0) * 2.0;
        let saturation = thick_drive.mul_add(0.6, voicing.saturation);
        self.feed.set(if frozen { 0.0 } else { 1.0 });

        // ── The era ─────────────────────────────────────────────────────────
        let band_limited = era.band_hz > 0.0;
        if band_limited {
            for filters in self.era_in.iter_mut().chain(self.era_out.iter_mut()) {
                for (section, filter) in filters.iter_mut().enumerate() {
                    filter.set(
                        Band::low_pass(era.band_hz.min(rate * 0.45), butterworth_q(section, 2)),
                        rate,
                    );
                }
            }
        }
        let hold = era.hold.max(1);
        let aperture = voicing.aperture && band_limited;
        if aperture {
            for filter in &mut self.aperture {
                filter.set(Band::high_shelf(5_000.0, 0.7, 4.0), rate);
            }
        }
        let air_hz = match (voicing.air_hz > 0.0, distance > 0.0) {
            (false, false) => 0.0,
            (true, false) => voicing.air_hz,
            (false, true) => 20_000.0 * 0.7f64.mul_add(-distance, 1.0),
            (true, true) => voicing
                .air_hz
                .min(20_000.0 * 0.7f64.mul_add(-distance, 1.0)),
        };
        if air_hz > 0.0 {
            for filter in &mut self.air {
                filter.set(
                    Band::low_pass(air_hz.min(rate * 0.45), core::f64::consts::FRAC_1_SQRT_2),
                    rate,
                );
            }
        }
        if brightness != 0.0 {
            for pair in &mut self.tilt {
                pair[0].set(Band::low_shelf(400.0, 0.7, -6.0 * brightness), rate);
                pair[1].set(Band::high_shelf(3_000.0, 0.7, 6.0 * brightness), rate);
            }
        }

        // ── After the tank ──────────────────────────────────────────────────
        self.late_gain
            .set(level_or_off(self.params.get(LATE_LEVEL)));
        let duck_db = self.params.get(DUCK);
        self.ducker
            .set_times(0.002, self.params.get(DUCK_RELEASE) / 1_000.0, rate);
        let compression = thick_drive
            .mul_add(0.4, self.params.get(COMPRESSION) / 100.0)
            .min(1.0);
        let gated = self.params.on(AUTO_GATE);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let gate_hold = Self::synced(
            self.params.index_at(GATE_SYNC),
            block.context.tempo_bpm,
            rate,
        )
        .unwrap_or(self.params.get(GATE_HOLD) / 1_000.0 * rate)
        .max(1.0) as usize;
        let sweep_mode = self.params.index_at(SWEEP);
        let sweep_hz = self.params.get(SWEEP_FREQUENCY);
        let sweep_q = 0.7 + self.params.get(RESONANCE) / 100.0 * 11.3;
        let sweep_depth = self.params.get(SWEEP_DEPTH) / 100.0 * 3.0;
        // ⛔ The sweep's LFO: one cycle a division when synced, else its rate.
        let sweep_step = Self::synced(
            self.params.index_at(SWEEP_SYNC),
            block.context.tempo_bpm,
            rate,
        )
        .map_or(self.params.get(SWEEP_RATE) / rate, |period| 1.0 / period);
        let output_echoes = self.params.get(OUTPUT_ECHOES) / 100.0;
        let echo_spacing = (self.params.get(ECHO_SPACING) / 1_000.0 * rate).max(1.0);
        if output_echoes > 0.0 {
            let tone = Band::low_pass(
                self.params.get(ECHO_TONE).min(rate * 0.45),
                core::f64::consts::FRAC_1_SQRT_2,
            );
            for filter in &mut self.echo_tone {
                filter.set(tone, rate);
            }
        }
        let chorus = self.params.get(OUTPUT_CHORUS) / 100.0;
        let analog = self.params.on(ANALOG);
        if analog {
            for filter in &mut self.analog_tone {
                filter.set(
                    Band::low_pass(
                        16_000.0_f64.min(rate * 0.45),
                        core::f64::consts::FRAC_1_SQRT_2,
                    ),
                    rate,
                );
            }
        }
        self.post
            .set(&self.post_bands(), self.params.on(AUTO_GAIN), rate);
        let (balance_left, balance_right) = level::balance_gains(self.params.get(BALANCE));
        let balanced = self.params.get(BALANCE) != 0.0;
        self.output_gain
            .set(level::from_db(self.params.get(reverb_device::OUTPUT)));
        self.bypass
            .set(if self.params.on(BYPASS) { 1.0 } else { 0.0 });
        let dry_delay = self.dry_delay_samples();
        for path in &mut self.dry {
            path.set_delay(dry_delay);
        }

        self.mix.set(self.params.get(reverb_device::MIX) / 100.0);
        self.width
            .set(self.params.get(reverb_device::WIDTH) / 100.0);

        let mut offsets = [0.0_f64; LINES];
        let mut reduction_db = 0.0_f64;
        let mut in_peak = 0.0_f64;
        let mut out_peak = 0.0_f64;
        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let mix = self.mix.advance();
            let width = self.width.advance();
            let dry = [left[index], right[index]];
            in_peak = in_peak.max(dry[0].abs()).max(dry[1].abs());

            // ── The input stage, each step skipped at rest ──────────────────
            let mut source = dry;
            let input_gain = self.input_gain.advance();
            if input_gain != 1.0 {
                source = [source[0] * input_gain, source[1] * input_gain];
            }
            if pan != 0.0 {
                source = [source[0] * pan_left, source[1] * pan_right];
            }
            if cross > 0.0 {
                source = [
                    cross.mul_add(source[1] - source[0], source[0]),
                    cross.mul_add(source[0] - source[1], source[1]),
                ];
            }
            if drive > 1.0 {
                // ⛔ A clipper that is transparent when quiet: tanh of the
                // driven signal, back down by the drive.
                source = [
                    (source[0] * drive).tanh() / drive.sqrt(),
                    (source[1] * drive).tanh() / drive.sqrt(),
                ];
            }
            if motion > 0.0 {
                self.motion_phase = (self.motion_phase + 0.25 / rate).fract();
                let sweep = (self.motion_phase * core::f64::consts::TAU).sin();
                source = [
                    source[0] * (motion * 0.5).mul_add(-(1.0 + sweep), 1.0),
                    source[1] * (motion * 0.5).mul_add(-(1.0 - sweep), 1.0),
                ];
            }
            if de_ess > 0.0 {
                let high = [
                    self.sibilance[0].process(source[0]),
                    self.sibilance[1].process(source[1]),
                ];
                // ⛔ D4: a band's level against an ABSOLUTE threshold — never
                // one band's energy against another's.
                let heard = self
                    .sibilance_level
                    .process(high[0].abs().max(high[1].abs()));
                let cut = gain_reduction_db(
                    level::to_db(heard.max(1e-9)),
                    -36.0 + 12.0 * (1.0 - de_ess),
                    de_ess.mul_add(7.0, 1.0),
                    6.0,
                );
                let keep = level::from_db(cut) - 1.0;
                source = [
                    keep.mul_add(high[0], source[0]),
                    keep.mul_add(high[1], source[1]),
                ];
            }

            // ── The pre-delay line, and what is read from it ────────────────
            let feed = self.feed.advance();
            let mut into = [0.0_f64; CHANNELS];
            let mut early = [0.0_f64; CHANNELS];
            let mut echoed = [0.0_f64; CHANNELS];
            for (channel, &sample) in source.iter().enumerate() {
                let mut write = sample;
                if early_feedback > 0.0 {
                    write = bound_feedback(early_feedback.mul_add(self.early_last[channel], write));
                }
                self.channels[channel].predelay.write(write);
            }
            if early_on {
                let lines = [&self.channels[0].predelay, &self.channels[1].predelay];
                early =
                    self.early
                        .read(lines, early_base, early_size, voicing.drifting_early, rate);
                for (channel, slot) in early.iter_mut().enumerate() {
                    let mut sample = *slot;
                    if voicing.early_diffused {
                        for stage in &mut self.early_diffusers[channel] {
                            sample = stage.process(sample);
                        }
                    }
                    if early_tone_on {
                        sample = self.early_tone[channel].process(sample);
                    }
                    self.early_last[channel] = sample;
                    *slot = sample;
                }
            }
            if !echo_taps.is_empty() {
                for (channel, slot) in echoed.iter_mut().enumerate() {
                    let line = &self.channels[channel].predelay;
                    *slot = echo_taps.iter().fold(0.0, |sum, (at, gain)| {
                        line.read((at * echo_time).max(1.0))
                            .mul_add(gain * echo_level, sum)
                    });
                }
            }
            for (channel, slot) in into.iter_mut().enumerate() {
                let front = &mut self.channels[channel];
                let mut signal = if attack > 0.0 {
                    self.build.read(&front.predelay, predelay.max(0.0), attack)
                } else {
                    front.predelay.read(predelay.max(0.0))
                };
                if echo_into {
                    signal += echoed[channel];
                }
                // ⚠ The shaped tail smears its own taps after them; the long
                // input diffusers in front would ring on past where it is drawn
                // to end.
                if !voicing.shaped {
                    for stage in &mut front.diffusers {
                        signal = stage.process(signal);
                    }
                }
                *slot = signal;
            }

            // ── Into the tank: the era, the grit, the freeze ─────────────────
            if feed != 1.0 {
                into = [into[0] * feed, into[1] * feed];
            }
            if saturation > 0.0 {
                into = [saturate(into[0], saturation), saturate(into[1], saturation)];
            }
            if bits < 24.0 {
                into = [quantise(into[0], bits), quantise(into[1], bits)];
            }
            if grit {
                into = [coarsen(into[0], 10), coarsen(into[1], 10)];
            }
            if band_limited {
                for (channel, sample) in into.iter_mut().enumerate() {
                    for filter in &mut self.era_in[channel] {
                        *sample = filter.process(*sample);
                    }
                }
            }
            if hold > 1 {
                // ⛔ The early era's half rate: each value held, the images and
                // the grain of a slow converter left in.
                if self.hold_at == 0 {
                    self.held[0] = into;
                }
                into = self.held[0];
            }

            let late = if voicing.shaped {
                // ⚠ The tank still runs, on nothing, so a move back to a tank
                // mode finds it empty rather than frozen mid-tail.
                let _ = self.tank.process([0.0, 0.0], 0.0, 0.0);
                self.shaped.process(into, shaped_length)
            } else if plain_motion {
                self.tank.process(into, modulation, self.phase)
            } else {
                // ⚠ The depth in samples, as the plain sine has always had it.
                self.movement.offsets(
                    voicing.motion,
                    modulation,
                    self.params.get(RATE),
                    self.phase,
                    era,
                    era_scale,
                    rate,
                    &mut offsets,
                );
                self.tank.process_offsets(into, &offsets)
            };
            self.phase = (self.phase + step).fract();

            // ── Out of the tank ──────────────────────────────────────────────
            let late_gain = self.late_gain.advance();
            let mut wet = late;
            if late_gain != 1.0 {
                wet = [wet[0] * late_gain, wet[1] * late_gain];
            }
            if early_on {
                let gain = self.early_gain.advance();
                wet = [
                    early[0].mul_add(gain, wet[0]),
                    early[1].mul_add(gain, wet[1]),
                ];
            }
            if !echo_into && !echo_taps.is_empty() {
                wet = [wet[0] + echoed[0], wet[1] + echoed[1]];
            }
            if hold > 1 {
                if self.hold_at == 0 {
                    self.held[1] = wet;
                }
                wet = self.held[1];
                self.hold_at = (self.hold_at + 1) % hold;
            }
            let mut toned = [
                self.channels[0].out_of_tank(wet[0]),
                self.channels[1].out_of_tank(wet[1]),
            ];
            if band_limited {
                for (channel, sample) in toned.iter_mut().enumerate() {
                    for filter in &mut self.era_out[channel] {
                        *sample = filter.process(*sample);
                    }
                    if aperture {
                        *sample = self.aperture[channel].process(*sample);
                    }
                }
            }
            if grit {
                toned = [coarsen(toned[0], 12), coarsen(toned[1], 12)];
            }
            if air_hz > 0.0 {
                toned = [self.air[0].process(toned[0]), self.air[1].process(toned[1])];
            }
            if brightness != 0.0 {
                for (channel, sample) in toned.iter_mut().enumerate() {
                    for filter in &mut self.tilt[channel] {
                        *sample = filter.process(*sample);
                    }
                }
            }
            if saturation > 0.0 {
                toned = [
                    saturate(toned[0], saturation),
                    saturate(toned[1], saturation),
                ];
            }

            // ── The tail's dynamics ─────────────────────────────────────────
            let mut gain = 1.0_f64;
            if duck_db > 0.0 {
                // ⛔ From the DRY input, as `Wavelyne Delay`'s ducker hears it.
                let loudest = dry[0].abs().max(dry[1].abs());
                let loudest = if loudest.is_finite() { loudest } else { 0.0 };
                let envelope = self.ducker.process(loudest);
                gain *= level::from_db(-duck_db * envelope.min(1.0));
            }
            if compression > 0.0 {
                let heard = self.squeeze.process(toned[0].abs().max(toned[1].abs()));
                let cut = gain_reduction_db(
                    level::to_db(heard.max(1e-9)),
                    (-30.0f64).mul_add(compression, -10.0),
                    compression.mul_add(3.0, 1.0),
                    6.0,
                );
                gain *= level::from_db(cut);
            }
            if gated {
                let loudest = dry[0].abs().max(dry[1].abs());
                let loudest = if loudest.is_finite() { loudest } else { 0.0 };
                gain *= self.gate.process(loudest, gate_hold, rate);
            }
            if gain != 1.0 {
                reduction_db = reduction_db.min(level::to_db(gain.max(1e-9)));
                toned = [toned[0] * gain, toned[1] * gain];
            }

            // ── The sweep, the echoes and the chorus ────────────────────────
            if sweep_mode > 0 {
                if self.sweep_countdown == 0 {
                    self.sweep_countdown = SWEEP_EVERY;
                    let moved = if sweep_mode == 1 {
                        self.sweep_level.value().min(1.0)
                    } else {
                        (self.sweep_phase * core::f64::consts::TAU).sin()
                    };
                    let hz = (sweep_hz * (sweep_depth * moved).exp2()).clamp(30.0, rate * 0.45);
                    for filter in &mut self.sweep {
                        filter.set(Band::low_pass(hz, sweep_q), rate);
                    }
                }
                self.sweep_countdown -= 1;
                let loudest = dry[0].abs().max(dry[1].abs());
                self.sweep_level
                    .process(if loudest.is_finite() { loudest } else { 0.0 });
                self.sweep_phase = (self.sweep_phase + sweep_step).fract();
                toned = [
                    self.sweep[0].process(toned[0]),
                    self.sweep[1].process(toned[1]),
                ];
            }
            if output_echoes > 0.0 {
                for (channel, sample) in toned.iter_mut().enumerate() {
                    let line = &mut self.echo_lines[channel];
                    line.write(*sample);
                    let mut echoes_sum = 0.0;
                    let mut level = 1.0;
                    for echo in 1..=4 {
                        #[allow(clippy::cast_precision_loss)]
                        let at = echo_spacing * f64::from(echo);
                        echoes_sum = line
                            .read(at.min(line.max_delay()))
                            .mul_add(level, echoes_sum);
                        level *= 0.65;
                    }
                    *sample = self.echo_tone[channel]
                        .process(echoes_sum)
                        .mul_add(output_echoes, *sample);
                }
            }
            if chorus > 0.0 {
                toned = self.chorus.process(toned, chorus, rate);
            }

            // ── The post EQ, the width, the balance, the trims ──────────────
            if !self.post.is_flat() {
                toned = self.post.process(toned);
            }
            let mut wet = widen(toned, width);
            if balanced {
                wet = [wet[0] * balance_left, wet[1] * balance_right];
            }
            let output_gain = self.output_gain.advance();
            if output_gain != 1.0 {
                wet = [wet[0] * output_gain, wet[1] * output_gain];
            }
            if analog {
                for (channel, sample) in wet.iter_mut().enumerate() {
                    *sample = self.analog_tone[channel].process((*sample * 1.2).tanh() / 1.2);
                }
            }

            // ── The mix, the dry delay and the bypass ───────────────────────
            let aligned = if dry_delay > 0 {
                [self.dry[0].tick(dry[0]), self.dry[1].tick(dry[1])]
            } else {
                dry
            };
            let mut out = [
                mix.mul_add(wet[0] - aligned[0], aligned[0]),
                mix.mul_add(wet[1] - aligned[1], aligned[1]),
            ];
            let bypass = self.bypass.advance();
            if bypass != 0.0 {
                out = [
                    bypass.mul_add(aligned[0] - out[0], out[0]),
                    bypass.mul_add(aligned[1] - out[1], out[1]),
                ];
            }
            out_peak = out_peak.max(out[0].abs()).max(out[1].abs());
            left[index] = out[0];
            right[index] = out[1];
        }

        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
        {
            self.readings = [
                self.tank.rt60() as f32,
                self.early_gain.now() as f32,
                reduction_db as f32,
                self.gate.gain as f32,
                in_peak as f32,
                out_peak as f32,
                self.params.index_at(MODE) as f32,
                self.params.index_at(ERA) as f32,
            ];
        }
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        *out = self.readings;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::reverb::test_util::reverb;
    use crate::registry;
    use crate::testing::{render, render_stereo, GATE_RATE};

    /// ⛔ **Energy per second of `device`'s answer to a 100 Hz burst**, for
    /// six seconds.
    fn bass_tail(device: &mut dyn StockDevice) -> Vec<f64> {
        let second = GATE_RATE as usize;
        let mut input = vec![0.0_f64; second * 6];
        for (index, slot) in input.iter_mut().take(2_400).enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * 100.0 * index as f64 / GATE_RATE;
            *slot = 0.5 * phase.sin();
        }
        let output = render(device, &input, 480);
        output
            .chunks(second)
            .map(|chunk| chunk.iter().map(|s| s * s).sum::<f64>())
            .collect()
    }

    #[test]
    fn reverb_at_its_defaults_lets_a_bass_note_die_away() {
        // ⛔⛔ **CRD2, END TO END.** At its own defaults — Low Decay 1.2 —
        // `Wavelyne Reverb` fed a bass note back louder on every pass round the tank
        // and ran it to infinity. Nobody had to touch a control.
        let mut reverb = reverb("reverb");
        reverb.set_param(reverb_device::MIX, 100.0);
        let sums = bass_tail(reverb.as_mut());
        assert!(sums.iter().all(|sum| sum.is_finite()), "{sums:?}");
        for pair in sums.windows(2) {
            assert!(pair[1] < pair[0], "the tail grew: {sums:?}");
        }
    }

    /// ⛔ When a reverb's answer to an impulse first arrives, in seconds after
    /// it, at `rate`.
    fn first_arrival_s(type_id: &str, rate: f64, settings: &[(usize, f64)]) -> f64 {
        let mut device = registry::build(type_id, rate, 512).expect("built");
        for (index, value) in settings {
            device.set_param(*index, *value);
        }
        let context = crate::device::Context {
            sample_rate: rate,
            rolling: true,
            ..crate::device::Context::default()
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (impulse_at, frames) = ((rate * 0.25) as usize, (rate * 0.9) as usize);
        let block = 512;
        let mut scratch = vec![0.0_f64; block * CHANNELS];
        let mut at = 0;
        while at < frames {
            scratch.fill(0.0);
            if (at..at + block).contains(&impulse_at) {
                scratch[impulse_at - at] = 1.0;
                scratch[block + impulse_at - at] = 1.0;
            }
            {
                let (head, rest) = scratch.split_at_mut(block);
                let mut frame = Block {
                    lanes: [&mut head[..], &mut rest[..]],
                    notes: &[],
                    context,
                };
                device.process(&mut frame);
            }
            if at > impulse_at {
                if let Some(offset) = scratch[..block].iter().position(|s| s.abs() > 1e-6) {
                    #[allow(clippy::cast_precision_loss)]
                    return (at + offset - impulse_at) as f64 / rate;
                }
            }
            at += block;
        }
        f64::INFINITY
    }

    #[test]
    fn a_long_pre_delay_is_a_long_pre_delay_at_every_rate() {
        // ⛔ **CRD20 — the pre-delay line was 32 768 samples at every rate.**
        // That is 680 ms at 48 kHz and 170 ms at 192 kHz, where the control
        // still offers 250: the top of its travel was silently clipped.
        // ⚠ TASK-643: and now the top of a 500 ms travel.
        for rate in [48_000.0, 192_000.0] {
            let short = first_arrival_s(
                "reverb",
                rate,
                &[(reverb_device::MIX, 100.0), (reverb_device::PREDELAY, 50.0)],
            );
            let long = first_arrival_s(
                "reverb",
                rate,
                &[
                    (reverb_device::MIX, 100.0),
                    (reverb_device::PREDELAY, 500.0),
                ],
            );
            assert!(
                ((long - short) - 0.45).abs() < 0.002,
                "at {rate} Hz, 450 ms more pre-delay moved the first arrival by {:.1} ms",
                (long - short) * 1_000.0
            );
        }
    }

    // ── TASK-643 ─────────────────────────────────────────────────────────────

    #[test]
    fn the_defaults_sound_as_they_did_before_the_flagship() {
        // ⛔⛔ **An old project sounds as it was saved.** Every TASK-643
        // control at its default is at rest, and mode 0 is the old tank.
        crate::devices::reverb::test_util::assert_unchanged(
            "reverb",
            &[],
            (768.131_245_095_076_8, 332.904_196_796_805_76),
            &[
                -0.156_679_714_047_633_92,
                -0.044_714_807_745_056_886,
                -0.177_972_606_445_462_37,
                -0.030_908_978_519_040_214,
                0.084_971_029_255_235_56,
                -0.002_013_576_131_391_629_8,
                -0.007_469_330_877_207_405,
                -0.002_478_083_753_308_964,
                -0.001_567_253_187_041_131,
                -0.000_138_849_986_539_989_37,
            ],
        );
    }

    /// A device with `settings`, fully wet, built at the gate rate.
    fn wet(settings: &[(usize, f64)]) -> Box<dyn StockDevice> {
        let mut device = reverb("reverb");
        device.set_param(reverb_device::MIX, 100.0);
        for (index, value) in settings {
            device.set_param(*index, *value);
        }
        device.settle();
        device
    }

    /// ⛔ **How one octave of the tail decays** — an impulse in, the answer through
    /// two band-passes an octave wide at `hz`, then Schroeder's backward
    /// integration, T30 extrapolated: the way a room's octave-band RT60 is
    /// measured.
    ///
    /// ⚠ **An impulse, an octave.** A tone burst excites only the few modes
    /// within a few hertz of it, and a decay measured on five modes beats: the
    /// first version of this test read a tail 6–16 % long or short at random
    /// by mode. An octave holds hundreds. ⚠ A quarter-scale impulse, so the
    /// saturating modes measure their tank rather than their clipper.
    fn rt60_at(device: &mut dyn StockDevice, hz: f64, seconds: f64) -> f64 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = (seconds * GATE_RATE) as usize;
        let mut input = vec![0.0_f64; frames];
        input[0] = 0.25;
        let output = render(device, &input, 512);
        let mut first = Svf::new(Band::band_pass(hz, core::f64::consts::SQRT_2), GATE_RATE);
        let mut second = Svf::new(Band::band_pass(hz, core::f64::consts::SQRT_2), GATE_RATE);
        let energy: Vec<f64> = output
            .iter()
            .map(|sample| {
                let filtered = second.process(first.process(*sample));
                filtered * filtered
            })
            .collect();
        let total: f64 = energy.iter().sum();
        assert!(total > 0.0, "nothing came out");
        let mut running = total;
        let mut from = None;
        for (index, value) in energy.iter().enumerate() {
            let db = 10.0 * (running / total).max(1e-300).log10();
            if from.is_none() && db <= -5.0 {
                from = Some(index);
            }
            if db <= -35.0 {
                #[allow(clippy::cast_precision_loss)]
                return (index - from.unwrap_or(0)) as f64 / GATE_RATE * 2.0;
            }
            running -= value;
        }
        panic!("the tail never fell 35 dB at {hz} Hz");
    }

    #[test]
    fn the_rt60_is_the_decay_in_every_mode() {
        // ⛔⛔ **TASK-643's Verify: RT60 against the control within 5 %**, in
        // every mode that has a tank (the shaped tail is finite by design and
        // is tested for its shape). In the 1 kHz octave, under every mode's
        // damping.
        let mut wrong = Vec::new();
        for (mode, voicing) in MODES.iter().enumerate() {
            if voicing.shaped {
                continue;
            }
            #[allow(clippy::cast_precision_loss)]
            let mut device = wet(&[
                (MODE, mode as f64),
                (reverb_device::DECAY, 2.0),
                (reverb_device::LOW_DECAY, 1.0),
                (reverb_device::DAMPING, 20.0),
                (EARLY_LEVEL, -40.0),
            ]);
            let measured = rt60_at(device.as_mut(), 1_000.0, 2.4);
            if (measured - 2.0).abs() / 2.0 >= 0.05 {
                wrong.push(format!("{} {measured:.3} s", voicing.name));
            }
        }
        assert!(
            wrong.is_empty(),
            "a 2 s decay in the 1 kHz octave rang: {wrong:?}"
        );
    }

    #[test]
    fn the_rt60_is_the_decay_across_its_range() {
        // ⛔ From a half-second room to a forty-second wash — the size goes
        // with the decay, as in `crate::fdn`'s own test.
        // ⚠ The input diffusers out: at 80 % they smear an impulse over a
        // quarter of a second, which a half-second tail is measured through.
        for (decay, size) in [(0.5_f64, 8.0_f64), (4.0, 20.0), (40.0, 40.0)] {
            let mut device = wet(&[
                (reverb_device::DECAY, decay),
                (reverb_device::SIZE, size),
                (reverb_device::LOW_DECAY, 1.0),
                (reverb_device::DAMPING, 20.0),
                (reverb_device::DIFFUSION, 0.0),
            ]);
            // ⚠ In the 500 Hz octave: even the Damping at its top (a 20 kHz
            // pole) takes 0.003 dB a pass at 1 kHz, and a forty-second tail is
            // only 0.07 dB a pass — the damping's own 4 %. At 500 Hz it is 1 %.
            let measured = rt60_at(device.as_mut(), 500.0, decay * 1.1);
            assert!(
                (measured - decay).abs() / decay < 0.05,
                "a {decay} s decay rang {measured:.3} s"
            );
        }
    }

    /// The largest normalised autocorrelation of `tail` at a lag from 2 ms to
    /// 80 ms — a ring's period stands out as a peak there.
    fn ring(tail: &[f64]) -> f64 {
        let power: f64 = tail.iter().map(|s| s * s).sum();
        let mut worst = 0.0_f64;
        for lag in (96..3_840).step_by(3) {
            let sum: f64 = tail.iter().zip(&tail[lag..]).map(|(a, b)| a * b).sum();
            worst = worst.max((sum / power).abs());
        }
        worst
    }

    #[test]
    fn no_metallic_ring_the_modulation_test() {
        // ⛔⛔ **TASK-643's Verify: no metallic ring.** A small, long, still
        // tank rings at its loop periods — its tail correlates with itself a
        // few milliseconds on. Moving the lines (Modulation, a faster Rate and
        // Character's chorus) smears those periods: the tail's strongest
        // self-correlation falls.
        let tail = |settings: &[(usize, f64)]| -> f64 {
            let mut base = vec![
                (reverb_device::SIZE, 6.0),
                (reverb_device::DECAY, 6.0),
                (reverb_device::DAMPING, 20.0),
                (reverb_device::LOW_DECAY, 1.0),
                (reverb_device::PREDELAY, 0.0),
            ];
            base.extend_from_slice(settings);
            let mut device = wet(&base);
            let mut input = vec![0.0_f64; 96_000];
            input[0] = 1.0;
            let output = render(device.as_mut(), &input, 512);
            ring(&output[24_000..72_000])
        };
        let still = tail(&[(reverb_device::MODULATION, 0.0)]);
        let moving = tail(&[
            (reverb_device::MODULATION, 100.0),
            (RATE, 2.0),
            (CHARACTER, 100.0),
        ]);
        assert!(
            moving < still * 0.75,
            "the moving tail correlates {moving:.4} with itself against the still tail's {still:.4}"
        );
    }

    #[test]
    fn freeze_holds_its_energy_with_the_input_still_playing() {
        // ⛔⛔ **Freeze holds** — TASK-643's Verify. The tank is lossless and,
        // since TASK-643, the input no longer reaches it: a frozen tail neither
        // fades nor grows while the source keeps playing.
        let mut device = wet(&[(reverb_device::DECAY, 3.0)]);
        let second = GATE_RATE as usize;
        let mut noise = crate::rng::stream(21, "test/reverb/freeze");
        let input: Vec<f64> = (0..second).map(|_| noise.bipolar() * 0.3).collect();
        let _ = render(device.as_mut(), &input, 480);
        device.set_param(reverb_device::FREEZE, 1.0);
        let _ = render(device.as_mut(), &input[..4_800], 480);
        let mut sums = Vec::new();
        for _ in 0..10 {
            let more: Vec<f64> = (0..second).map(|_| noise.bipolar() * 0.3).collect();
            let output = render(device.as_mut(), &more, 480);
            sums.push(output.iter().map(|s| s * s).sum::<f64>());
        }
        for sum in &sums {
            let db = 10.0 * (sum / sums[0]).log10();
            assert!(db.abs() < 0.5, "a frozen tail moved {db:.2} dB: {sums:?}");
        }
    }

    #[test]
    fn the_eras_band_limit_where_they_say() {
        // ⛔ The three eras of ours: full bandwidth, about 15 kHz, about 8 kHz.
        let above = |era: f64, hz: f64| -> f64 {
            let mut device = wet(&[(ERA, era), (reverb_device::HIGH_CUT, 20_000.0)]);
            let mut noise = crate::rng::stream(5, "test/reverb/era");
            let input: Vec<f64> = (0..24_000).map(|_| noise.bipolar() * 0.3).collect();
            let output = render(device.as_mut(), &input, 512);
            // ⚠ 48 dB/oct, so what is measured above the corner is above it,
            // not the band below leaking through a gentle slope.
            let mut high = crate::filter::Cascade::butterworth(
                crate::filter::Shape::HighPass,
                hz,
                4,
                GATE_RATE,
            );
            let top: f64 = output[4_800..]
                .iter()
                .map(|s| {
                    let h = high.process(*s);
                    h * h
                })
                .sum();
            let all: f64 = output[4_800..].iter().map(|s| s * s).sum();
            10.0 * (top / all).log10()
        };
        let modern = above(0.0, 12_000.0);
        let early = above(2.0, 12_000.0);
        assert!(
            early < modern - 20.0,
            "above 12 kHz: modern {modern:.1} dB, early {early:.1} dB"
        );
        let classic = above(1.0, 19_000.0);
        let modern_top = above(0.0, 19_000.0);
        assert!(
            classic < modern_top - 8.0,
            "above 19 kHz: modern {modern_top:.1} dB, classic {classic:.1} dB"
        );
    }

    #[test]
    fn every_mode_sounds_unlike_every_other() {
        // ⛔ Twenty-two modes, twenty-two sounds: no two answer an impulse
        // alike.
        let answers: Vec<Vec<f64>> = (0..MODES.len())
            .map(|mode| {
                #[allow(clippy::cast_precision_loss)]
                let mut device = wet(&[(MODE, mode as f64)]);
                let mut input = vec![0.0_f64; 24_000];
                input[100] = 1.0;
                render(device.as_mut(), &input, 512)
            })
            .collect();
        for (first, a) in answers.iter().enumerate() {
            for (second, b) in answers.iter().enumerate().skip(first + 1) {
                let difference: f64 = a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum();
                let size: f64 = a.iter().map(|x| x * x).sum::<f64>().max(1e-30);
                assert!(
                    difference / size > 1e-4,
                    "{} and {} answer alike",
                    MODES[first].name,
                    MODES[second].name
                );
            }
        }
    }

    #[test]
    fn a_seed_re_renders_the_same_tail() {
        // ⛔ § F-43: every random movement seeded. The drifting and warped
        // modes draw their lines' wander from the project's seed: the same
        // seed is the same tail, another seed another.
        let render_with = |seed: u64| -> Vec<f64> {
            let mut device = wet(&[(MODE, 5.0)]);
            let context = crate::device::Context {
                sample_rate: GATE_RATE,
                rolling: true,
                seed,
                ..crate::device::Context::default()
            };
            let mut out = Vec::new();
            for block in 0..40 {
                let mut lanes = vec![0.0_f64; 1_024];
                if block == 0 {
                    lanes[10] = 1.0;
                    lanes[522] = 1.0;
                }
                let (head, rest) = lanes.split_at_mut(512);
                let mut frame = Block {
                    lanes: [head, rest],
                    notes: &[],
                    context,
                };
                device.process(&mut frame);
                out.extend_from_slice(&lanes[..512]);
            }
            out
        };
        assert_eq!(render_with(7), render_with(7));
        assert_ne!(render_with(7), render_with(8));
    }

    #[test]
    fn the_shaped_tail_ends_rises_or_falls_as_it_is_drawn() {
        // ⛔ The Shaped Tail mode: gated holds then stops, reverse rises.
        let thirds = |shape: f64| -> [f64; 3] {
            let mut device = wet(&[
                (MODE, 14.0),
                (TAIL_SHAPE, shape),
                (reverb_device::DECAY, 0.6),
                (reverb_device::PREDELAY, 0.0),
            ]);
            let mut input = vec![0.0_f64; 48_000];
            input[0] = 1.0;
            let output = render(device.as_mut(), &input, 512);
            let energy = |range: core::ops::Range<usize>| -> f64 {
                output[range].iter().map(|s| s * s).sum()
            };
            [
                energy(0..9_600),
                energy(9_600..28_800),
                energy(33_600..48_000),
            ]
        };
        let gated = thirds(0.0);
        assert!(
            gated[2] < gated[1] * 1e-4,
            "the gated tail did not stop: {gated:?}"
        );
        let reverse = thirds(-100.0);
        assert!(
            reverse[1] > reverse[0],
            "the reverse tail did not rise: {reverse:?}"
        );
        let natural = thirds(100.0);
        assert!(
            natural[1] < natural[0],
            "the natural tail did not fall: {natural:?}"
        );
    }

    #[test]
    fn a_decay_eq_band_moves_the_decay_where_it_is_set() {
        // ⛔ TASK-643's decay-rate EQ, through the device: a bell at 1 kHz at
        // ×2 rings about twice the Decay there.
        let mut device = wet(&[
            (reverb_device::DECAY, 1.0),
            (reverb_device::LOW_DECAY, 1.0),
            (reverb_device::DAMPING, 20.0),
            (DECAY_EQ, 1.0),
            (DECAY_EQ + 1, 1_000.0),
            (DECAY_EQ + 2, 2.0),
            (DECAY_EQ + 3, 0.7),
        ]);
        let measured = rt60_at(device.as_mut(), 1_000.0, 2.6);
        assert!(
            (measured - 2.0).abs() / 2.0 < 0.15,
            "×2 at 1 kHz rang {measured:.3} s"
        );
    }

    #[test]
    fn ducking_dips_the_tail_while_the_input_plays() {
        let level = |duck: f64| -> (f64, f64) {
            let mut device = reverb("reverb");
            device.set_param(reverb_device::MIX, 50.0);
            device.set_param(DUCK, duck);
            device.settle();
            let input: Vec<f64> = (0..72_000)
                .map(|n| {
                    if n < 48_000 {
                        #[allow(clippy::cast_precision_loss)]
                        let t = n as f64 / GATE_RATE;
                        0.9 * (core::f64::consts::TAU * 220.0 * t).sin()
                    } else {
                        0.0
                    }
                })
                .collect();
            let output = render(device.as_mut(), &input, 512);
            let during: f64 = output[24_000..48_000]
                .iter()
                .zip(&input[24_000..48_000])
                .map(|(o, i)| (o - 0.5 * i) * (o - 0.5 * i))
                .sum();
            let after: f64 = output[60_000..].iter().map(|s| s * s).sum();
            (during, after)
        };
        let (plain_during, _) = level(0.0);
        let (ducked_during, ducked_after) = level(24.0);
        assert!(
            ducked_during < plain_during * 0.1,
            "24 dB of ducking left {:.1} dB of the tail under the input",
            10.0 * (ducked_during / plain_during).log10()
        );
        assert!(ducked_after > 0.0, "the tail never came back");
    }

    #[test]
    fn the_auto_gate_cuts_the_tail_after_the_hold() {
        let tail = |gated: bool| -> f64 {
            let mut device = wet(&[
                (reverb_device::DECAY, 4.0),
                (AUTO_GATE, if gated { 1.0 } else { 0.0 }),
                (GATE_HOLD, 150.0),
            ]);
            let mut input = vec![0.0_f64; 48_000];
            for (index, slot) in input.iter_mut().take(480).enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let t = index as f64 / GATE_RATE;
                *slot = 0.6 * (core::f64::consts::TAU * 180.0 * t).sin();
            }
            let output = render(device.as_mut(), &input, 512);
            output[24_000..].iter().map(|s| s * s).sum()
        };
        let open = tail(false);
        let gated = tail(true);
        assert!(gated < open * 1e-4, "the gate left {gated:e} of {open:e}");
    }

    #[test]
    fn the_dry_delay_is_declared_and_the_dry_arrives_there() {
        // ⛔ A pre-delay below zero: the dry held back, declared as latency.
        let mut device = reverb("reverb");
        device.set_param(DRY_DELAY, 100.0);
        device.set_param(reverb_device::MIX, 0.0);
        device.settle();
        assert_eq!(device.latency_samples(), 4_800);
        let mut input = vec![0.0_f64; 9_600];
        input[100] = 1.0;
        let output = render(device.as_mut(), &input, 512);
        let arrived = output
            .iter()
            .position(|s| s.abs() > 0.5)
            .expect("the dry came out");
        assert_eq!(arrived, 4_900);
    }

    #[test]
    fn follow_size_glides_the_decay_with_the_size_and_scales_it() {
        // ⛔ Decay Mode's Follow Size: two metres a 0.2 s ambience, sixty a
        // 10 s cathedral, scaled 25–400 %; the reading says the time.
        for (size, scale, expected) in [(2.0, 100.0, 0.2), (60.0, 100.0, 10.0), (60.0, 50.0, 5.0)] {
            let mut device = wet(&[
                (DECAY_MODE, 1.0),
                (reverb_device::SIZE, size),
                (DECAY_SCALE, scale),
            ]);
            let _ = render(device.as_mut(), &[0.0; 512], 512);
            let mut readings = [0.0_f32; READINGS];
            assert!(device.readings(&mut readings));
            assert!(
                (f64::from(readings[0]) - expected).abs() / expected < 1e-3,
                "{size} m at {scale} % read {} s",
                readings[0]
            );
        }
        // ⚠ And the decay follows the size smoothly in between.
        assert!(own_decay(10.0) > own_decay(9.0) && own_decay(9.0) > own_decay(8.0));
    }

    #[test]
    fn the_early_reflections_come_from_the_pattern_and_distance_pushes_them_back() {
        // ⛔ A room with early reflections: they arrive where the pattern puts
        // them; the Distance control quietens them.
        let early = |distance: f64| -> f64 {
            let mut device = wet(&[
                (MODE, 3.0),
                (LATE_LEVEL, -40.0),
                (reverb_device::PREDELAY, 0.0),
                (DISTANCE, distance),
            ]);
            let mut input = vec![0.0_f64; 9_600];
            input[0] = 1.0;
            let output = render(device.as_mut(), &input, 512);
            output.iter().map(|s| s * s).sum()
        };
        let close = early(0.0);
        let far = early(100.0);
        assert!(close > 0.0, "the room machine's walls were silent");
        assert!(far < close * 0.2, "far {far:e} against close {close:e}");
    }

    #[test]
    fn the_walls_material_takes_the_early_top_down_to_eighty_decibels() {
        // ⛔ The early field's high shelf reaches −80 dB, the reference's
        // floor: a wall of felt, not only a damp one. Measured on the early
        // field alone — the tail off, the wet path's top open — as the
        // reflections' answer at 16 kHz against the same walls left hard.
        let spec = registry::find("reverb").expect("on the roster");
        assert!((spec.params[EARLY_TONE].min - -80.0).abs() < 1e-12);
        let top = |tone: f64| -> f64 {
            let mut device = wet(&[
                (MODE, 3.0),
                (LATE_LEVEL, -40.0),
                (reverb_device::PREDELAY, 0.0),
                (reverb_device::HIGH_CUT, 20_000.0),
                (EARLY_TONE, tone),
            ]);
            let mut input = vec![0.0_f64; 9_600];
            input[0] = 1.0;
            let output = render(device.as_mut(), &input, 512);
            crate::testing::magnitude_at(&output, 16_000.0, GATE_RATE)
        };
        let hard = top(0.0);
        let damp = top(-60.0);
        let felt = top(-80.0);
        let db = |quiet: f64| 20.0 * (quiet / hard).log10();
        assert!(db(felt) < -65.0, "−80 dB took {:.1} dB off", db(felt));
        assert!(
            db(felt) < db(damp) - 6.0,
            "−80 dB at {:.1} against −60 dB at {:.1}",
            db(felt),
            db(damp)
        );
    }

    #[test]
    fn the_sweeps_lfo_locks_to_the_tempo() {
        // ⛔ A synced sweep runs one cycle a division: a quarter note at the
        // test context's 120 bpm is 2 Hz, and it sounds exactly as the free
        // LFO at 2 Hz does — and not as the free rate it leaves behind.
        let quarter = 5.0; // Free, 1/16, 1/8T, 1/8, 1/4T, 1/4, …
        let sweep = |extra: (usize, f64)| -> Vec<f64> {
            let mut device = wet(&[(SWEEP, 2.0), (SWEEP_DEPTH, 100.0), (RESONANCE, 60.0), extra]);
            let (left, right) = crate::testing::host_signal(48_000);
            let (mut l, r) = render_stereo(device.as_mut(), &left, &right, 480);
            l.extend_from_slice(&r);
            l
        };
        let free_fast = sweep((SWEEP_RATE, 2.0));
        let free_slow = sweep((SWEEP_RATE, 0.5));
        let synced = sweep((SWEEP_SYNC, quarter));
        let worst = synced
            .iter()
            .zip(&free_fast)
            .fold(0.0_f64, |worst, (a, b)| worst.max((a - b).abs()));
        assert!(worst < 1e-9, "a synced quarter strayed {worst:e} from 2 Hz");
        assert!(synced != free_slow, "the sync left the free rate running");
    }

    #[test]
    fn the_input_echoes_arrive_on_their_pattern() {
        // ⛔ The Pair pattern at 100 ms, sent straight out: echoes at 100 and
        // 200 ms, the tail switched off.
        let mut device = wet(&[
            (INPUT_ECHOES, 1.0),
            (ECHO_TIME, 100.0),
            (ECHO_LEVEL, 0.0),
            (LATE_LEVEL, -40.0),
        ]);
        let mut input = vec![0.0_f64; 14_400];
        input[0] = 1.0;
        let output = render(device.as_mut(), &input, 512);
        let loud: Vec<usize> = output
            .iter()
            .enumerate()
            .filter(|(_, s)| s.abs() > 0.1)
            .map(|(at, _)| at)
            .collect();
        assert!(loud.iter().any(|at| at.abs_diff(4_800) <= 3), "{loud:?}");
        assert!(loud.iter().any(|at| at.abs_diff(9_600) <= 3), "{loud:?}");
    }

    #[test]
    fn the_bypass_is_the_dry_signal() {
        let mut device = reverb("reverb");
        device.set_param(BYPASS, 1.0);
        device.set_param(reverb_device::MIX, 100.0);
        device.settle();
        let input: Vec<f64> = (0..4_800)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let t = n as f64 / GATE_RATE;
                0.4 * (core::f64::consts::TAU * 330.0 * t).sin()
            })
            .collect();
        let output = render(device.as_mut(), &input, 512);
        for (out, dry) in output.iter().zip(&input) {
            assert!((out - dry).abs() < 1e-12, "{out} against {dry}");
        }
    }

    #[test]
    fn the_post_eq_cuts_the_tail_and_auto_gain_gives_it_back() {
        let top = |settings: &[(usize, f64)]| -> (f64, f64) {
            let mut device = wet(settings);
            let mut noise = crate::rng::stream(9, "test/reverb/post");
            let input: Vec<f64> = (0..24_000).map(|_| noise.bipolar() * 0.2).collect();
            let output = render(device.as_mut(), &input, 512);
            let mut high = crate::filter::Svf::new(Band::high_pass(4_000.0, 0.707), GATE_RATE);
            let above: f64 = output[4_800..]
                .iter()
                .map(|s| {
                    let h = high.process(*s);
                    h * h
                })
                .sum();
            let all: f64 = output[4_800..].iter().map(|s| s * s).sum();
            (above, all)
        };
        let (open, open_all) = top(&[]);
        let cut = [(POST_EQ, 5.0), (POST_EQ + 1, 1_000.0), (POST_EQ + 4, 4.0)];
        let (shut, shut_all) = top(&cut);
        assert!(
            shut < open * 1e-3,
            "a 48 dB/oct cut at 1 kHz left {shut:e} of {open:e} above 4 kHz"
        );
        let mut levelled = cut.to_vec();
        levelled.push((AUTO_GAIN, 1.0));
        let (_, levelled_all) = top(&levelled);
        assert!(levelled_all > shut_all, "Auto Gain gave nothing back");
        let _ = open_all;
    }

    #[test]
    #[ignore = "a measurement to read, not a gate: run by hand on a quiet machine"]
    fn print_what_the_reverbs_cost_at_their_heaviest() {
        // ⚠ TASK-655 holds the budgets; this prints the three at their heaviest
        // — every section switched on, the longest lines, twin plates, a
        // chamber with its tape running — per 128-frame block at 48 kHz.
        use crate::devices::reverb::plate as p;
        let room = registry::find("room").expect("on the roster");
        let r = |id: &str| room.index_of(id).expect("a room control");
        let cases: [(&str, Vec<(usize, f64)>); 3] = [
            (
                "reverb",
                vec![
                    (MODE, 7.0),
                    (ERA, 2.0),
                    (reverb_device::SIZE, 60.0),
                    (ATTACK, 2_000.0),
                    (EARLY_FEEDBACK, 50.0),
                    (DUCK, 12.0),
                    (COMPRESSION, 50.0),
                    (DE_ESS, 50.0),
                    (AUTO_GATE, 1.0),
                    (INPUT_ECHOES, 5.0),
                    (OUTPUT_ECHOES, 50.0),
                    (OUTPUT_CHORUS, 50.0),
                    (SWEEP, 2.0),
                    (DRIVE, 6.0),
                    (ANALOG, 1.0),
                    (INPUT_MOTION, 50.0),
                    (DECAY_EQ, 1.0),
                    (DECAY_EQ + 4, 2.0),
                    (DECAY_EQ + 8, 3.0),
                    (DECAY_EQ + 12, 1.0),
                    (DECAY_EQ + 16, 4.0),
                    (DECAY_EQ + 20, 1.0),
                    (POST_EQ, 4.0),
                    (POST_EQ + 4, 6.0),
                    (POST_EQ + 6, 5.0),
                    (POST_EQ + 10, 6.0),
                    (POST_EQ + 12, 1.0),
                    (POST_EQ + 14, 6.0),
                    (POST_EQ + 18, 1.0),
                    (POST_EQ + 24, 2.0),
                    (POST_EQ + 30, 3.0),
                ],
            ),
            (
                "plate",
                vec![
                    (p::INPUTS, 2.0),
                    (p::PREAMP, 3.0),
                    (p::WARBLE, 50.0),
                    (p::NOISE, -60.0),
                    (p::LOW_CUT_SLOPE, 2.0),
                    (p::TREBLE, 3.0),
                    (p::POST_EQ, 1.0),
                    (p::AUTO_DECAY, 1.0),
                ],
            ),
            (
                "room",
                vec![
                    (r("chamber"), 1.0),
                    (r("echo"), 1.0),
                    (r("echo_feedback"), 60.0),
                    (r("room_eq"), 1.0),
                    (r("amp_mod"), 50.0),
                    (r("pitch_mod"), 50.0),
                ],
            ),
        ];
        for (type_id, settings) in cases {
            let mut device =
                registry::build_with(type_id, &settings, GATE_RATE, 128).expect("built");
            let (left, right) = crate::testing::host_signal(48_000);
            let started = std::time::Instant::now();
            let _ = render_stereo(device.as_mut(), &left, &right, 128);
            let per_block = started.elapsed().as_secs_f64() / (48_000.0 / 128.0);
            println!(
                "{type_id} at its heaviest: {:.1} µs a 128-frame block ({:.2} % of the block)",
                per_block * 1e6,
                per_block / (128.0 / GATE_RATE) * 100.0
            );
        }
    }

    #[test]
    fn the_busiest_settings_do_not_hang_on_the_hosts_block_size() {
        // ⛔ What runs once a block — the decay ducking's re-solve, the sweep's
        // coefficients, the random walks, the era's held samples — is counted
        // across blocks, so a block of one frame and one of 512 make the same
        // sound (`effects_hold_their_shape` holds the defaults; this, the rest).
        use crate::devices::reverb::plate as p;
        let (left, right) = crate::testing::host_signal(12_000);
        let cases: [(&str, Vec<(usize, f64)>); 4] = [
            (
                "reverb",
                vec![
                    (MODE, 15.0),
                    (ERA, 2.0),
                    (SWEEP, 2.0),
                    (OUTPUT_ECHOES, 50.0),
                    (AUTO_GATE, 1.0),
                    (INPUT_ECHOES, 3.0),
                ],
            ),
            (
                "reverb",
                vec![
                    (MODE, 7.0),
                    (ERA, 1.0),
                    (EARLY_LEVEL, 6.0),
                    (EARLY_FEEDBACK, 60.0),
                    (DUCK, 12.0),
                    (COMPRESSION, 60.0),
                    (DE_ESS, 60.0),
                    (SWEEP, 1.0),
                    (OUTPUT_CHORUS, 50.0),
                    (DRY_DELAY, 30.0),
                ],
            ),
            (
                "reverb",
                vec![(MODE, 16.0), (ATTACK, 300.0), (THICKNESS, 100.0)],
            ),
            (
                "plate",
                vec![
                    (p::AUTO_DECAY, 1.0),
                    (p::THRESHOLD, -40.0),
                    (p::DECAY, 6.0),
                    (p::WARBLE, 60.0),
                    (p::NOISE, -60.0),
                    (p::INPUTS, 2.0),
                    (p::PREAMP, 2.0),
                ],
            ),
        ];
        for (type_id, settings) in cases {
            let (block, apart) =
                crate::testing::block_size_deviation(type_id, &settings, &left, &right)
                    .expect("it builds");
            assert!(
                apart < 1e-9,
                "{type_id} {settings:?}: {block}-frame blocks differed from one frame at a time by {apart:e}"
            );
        }
    }

    #[test]
    fn every_new_control_reaches_the_sound() {
        // ⛔ No control on the panel that the audio ignores: each TASK-643
        // control moved off its default changes what comes out.
        let spec = registry::find("reverb").expect("on the roster");
        let base = |device: &mut dyn StockDevice| -> Vec<f64> {
            let (left, right) = crate::testing::host_signal(24_000);
            let (mut l, r) = render_stereo(device, &left, &right, 480);
            l.extend_from_slice(&r);
            l
        };
        let mut reference = wet(&[]);
        let plain = base(reference.as_mut());
        // ⚠ Controls whose move is only heard with another one: the mode's
        // early field, the shaped tail's shape, the echoes' time and level,
        // the sweep's own, a decay band's own, a post band's own — each
        // tested with its switch above.
        let silent_alone: &[usize] = &[
            DECAY_SCALE,
            EARLY_LEVEL,
            EARLY_PATTERN,
            EARLY_SIZE,
            EARLY_FEEDBACK,
            REFLECTION_SPREAD,
            EARLY_TONE,
            PREDELAY_OFFSET,
            DUCK_RELEASE,
            GATE_HOLD,
            GATE_SYNC,
            TAIL_SHAPE,
            BREAK_TIME,
            BREAK_LEVEL,
            ECHO_TIME,
            ECHO_LEVEL,
            ECHO_ROUTE,
            ECHO_SPACING,
            ECHO_TONE,
            SWEEP_FREQUENCY,
            RESONANCE,
            SWEEP_DEPTH,
            SWEEP_RATE,
            AUTO_GAIN,
            DRY_DELAY,
            BYPASS,
        ];
        for index in MODE..AUTO_GAIN {
            if silent_alone.contains(&index) || index >= DECAY_EQ {
                continue;
            }
            let param = spec.params[index];
            let moved = if (param.max - param.default).abs() > (param.default - param.min).abs() {
                param.max
            } else {
                param.min
            };
            let mut device = wet(&[(index, moved)]);
            let heard = base(device.as_mut());
            assert!(
                heard != plain,
                "{} moved to {moved} changed nothing",
                param.id
            );
        }
    }
}
