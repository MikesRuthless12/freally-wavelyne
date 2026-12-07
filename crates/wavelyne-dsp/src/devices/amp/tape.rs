// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Tape
// ─────────────────────────────────────────────────────────────────────────────

use super::compander::{Compander, NoiseReduction};
use super::tape;
use super::tape_machine::{
    azimuth_corner_hz, azimuth_loss_db, azimuth_reserve_seconds, azimuth_seconds, equalisation,
    rate_scale, Equalisation, Hiss, HissSettings, Machine, MachineDesign, Path, Shelf, ShelfState,
    TapeTrack, Track, Transport, CALIBRATION_REFERENCE, FORMULATIONS, MAX_IPS, MIN_IPS, OVERSAMPLE,
    SPEEDS_IPS, WOBBLE_MARGIN, WOBBLE_SECONDS,
};
use crate::delay::DelayLine;
use crate::device::{Block, Context, DeviceSpec, StockDevice, CHANNELS, READINGS};
use crate::devices::{bound_feedback, DryPath, Params, Smoothed, DIVISIONS};
use crate::filter::{Band, Coefficients, Svf};
use crate::level;
use crate::oversample::Oversampler;

// `Wavelyne Tape`'s control indices, in panel order.
/// How hard the tape is hit.
pub(super) const INPUT: usize = 0;
/// The bias current, which sets how linear the tape is.
pub(super) const BIAS: usize = 1;
/// How fast the tape moves.
pub(super) const SPEED: usize = 2;
/// Which oxide.
pub(super) const FORMULATION: usize = 3;
/// How much of the head bump is kept.
pub(super) const HEAD_BUMP: usize = 4;
/// Where the top starts coming off.
pub(super) const HF_LOSS: usize = 5;
/// The slow wobble.
pub(super) const WOW: usize = 6;
/// The fast one.
pub(super) const FLUTTER: usize = 7;
/// The noise floor.
pub(super) const HISS: usize = 8;
/// How worn the head is.
pub(super) const WEAR: usize = 9;
/// Dry/wet.
pub(super) const MIX: usize = 10;
/// Output trim.
pub(super) const OUTPUT: usize = 11;
// ⛔ TASK-641, appended — never reordered (a project stores these by position).
/// The flux at 0 VU: tape drive at constant output.
pub(super) const CALIBRATION: usize = 12;
/// The output pulled down as the input rises.
pub(super) const AUTO_GAIN: usize = 13;
/// The treble saturation, a flavour apart from the Input's.
pub(super) const SATURATION: usize = 14;
/// The circuits' headroom above the tape's level.
pub(super) const HEADROOM: usize = 15;
/// Tape, the circuits alone, or tape without its band-limiting.
pub(super) const PATH: usize = 16;
/// The record curve.
pub(super) const RECORD_EQ: usize = 17;
/// The playback curve, or the record curve's own.
pub(super) const PLAYBACK_EQ: usize = 18;
/// The treble lift against the gap loss.
pub(super) const PRE_EMPHASIS: usize = 19;
/// The noise that rides on the signal.
pub(super) const MODULATION_NOISE: usize = 20;
/// Whether the hiss fades with the music.
pub(super) const AUTO_MUTE: usize = 21;
/// The wow's rate against the machine's.
pub(super) const WOW_RATE: usize = 22;
/// The flutter's.
pub(super) const FLUTTER_RATE: usize = 23;
/// Left into right and right into left, at 1 kHz.
pub(super) const CROSSTALK: usize = 24;
/// The playback gap.
pub(super) const GAP_WIDTH: usize = 25;
/// The left track's azimuth error, in arc-minutes.
pub(super) const LEFT_AZIMUTH: usize = 26;
/// The right track's.
pub(super) const RIGHT_AZIMUTH: usize = 27;
/// One modelled track on both sides, or one each.
pub(super) const STEREO_TRACKS: usize = 28;
/// The speed's trim, in percent.
pub(super) const VARISPEED: usize = 29;
/// The output's soft clip.
pub(super) const SOFT_CLIP: usize = 30;
/// The compander's encoder.
pub(super) const ENCODER: usize = 31;
/// Its decoder, or the encoder's own.
pub(super) const DECODER: usize = 32;
/// The compander against what it was given.
pub(super) const COMPANDER_MIX: usize = 33;
/// The echo: off, one slap, repeats, or repeats that cross.
pub(super) const ECHO: usize = 34;
/// The echo's time, free.
pub(super) const ECHO_TIME: usize = 35;
/// Its division, or free.
pub(super) const ECHO_SYNC: usize = 36;
/// How loud the repeats are.
pub(super) const ECHO_MIX: usize = 37;
/// How much of each repeat goes back on tape.
pub(super) const ECHO_FEEDBACK: usize = 38;
/// The echo path's low cut.
pub(super) const ECHO_LOW_CUT: usize = 39;
/// The echo path's high cut.
pub(super) const ECHO_HIGH_CUT: usize = 40;
/// The echo on top of the machine, or the echo alone.
pub(super) const ECHO_ROUTING: usize = 41;
/// How much later the right repeats are than the left.
pub(super) const ECHO_OFFSET: usize = 42;
/// Play, or stop the tape.
pub(super) const TRANSPORT: usize = 43;
/// How long the tape takes to stop.
pub(super) const STOP_TIME: usize = 44;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = STOP_TIME + 1;

/// ⛔ **The machine as the mixer strip's Tape character runs it** (TASK-864): this device at its
/// defaults, hit as hard as the strip's Heat says. Input runs from 0 to +18 dB with Auto Gain on,
/// so the knob adds tape and not level. ⚠ The Mix stays all the way in: the strip fades the
/// machine in and out against its own dry side (`StripFx::through_engine`).
pub(crate) fn strip_voicing(heat: f64) -> [(usize, f64); 2] {
    [(INPUT, 18.0 * heat), (AUTO_GAIN, 1.0)]
}

/// ⛔ **Where `Wavelyne Tape` hands a face its live numbers** — see
/// [`StockDevice::readings`].
pub mod reading {
    /// The input's peak this block, in dBFS.
    pub const INPUT_DB: usize = 0;
    /// The output's peak this block, in dBFS.
    pub const OUTPUT_DB: usize = 1;
    /// How hard the circuits were hit, in decibels against their headroom's
    /// knee: above zero they are bending — the circuit lamp.
    pub const CIRCUITS_DB: usize = 2;
    /// The field the tape was hit with, in decibels against its knee.
    pub const TAPE_DB: usize = 3;
    /// How fast the transport is turning against its set speed, `0.0 ..= 1.0`
    /// — the reels.
    pub const TRANSPORT: usize = 4;
    /// How many readings it hands over.
    pub const COUNT: usize = 5;
}

/// What the Path selector offers, in its order.
const PATHS: [Path; 3] = [Path::Tape, Path::CircuitsOnly, Path::FullBand];

/// The Echo selector's positions.
const ECHO_OFF: usize = 0;
/// One repeat.
const ECHO_SLAP: usize = 1;
/// Repeats crossing sides.
const ECHO_PING_PONG: usize = 3;

/// ⛔ **The longest echo**, in milliseconds (the J37's 2000), and the longest
/// right-side offset on top of it.
const MAX_ECHO_MS: f64 = 2_000.0;
/// See [`MAX_ECHO_MS`].
const MAX_ECHO_OFFSET_MS: f64 = 50.0;

/// ⛔ **How fast an echo's time glides to a new setting**, in seconds — the
/// tape-echo pitch bend a moved time knob makes, rather than a click.
const ECHO_GLIDE_S: f64 = 0.05;

/// ⛔ **The longest the tape takes to stop**, in seconds; the stop line holds
/// half of it, the furthest a decelerating read falls behind.
const MAX_STOP_S: f64 = 4.0;

/// How long the tape takes to come back up to speed after a Stop, in seconds.
const RESUME_S: f64 = 0.01;

/// Where the crosstalk is stated, in hertz, and how wide it is.
const CROSSTALK_HZ: f64 = 1_000.0;
/// See [`CROSSTALK_HZ`].
const CROSSTALK_Q: f64 = 0.7;

/// ⛔ **The crosstalk's band**: unity at 1 kHz, so the control's figure is
/// the leak there exactly.
fn crosstalk_band(sample_rate: f64) -> Coefficients {
    Band::band_pass(CROSSTALK_HZ, CROSSTALK_Q)
        .coefficients(sample_rate)
        .normalised_band_pass(CROSSTALK_Q)
}

/// Everything `Wavelyne Tape` needs one of per channel.
struct TapeChannel {
    /// The machine, 8× — the insert.
    track: TapeTrack,
    /// The machine, ticked — the echo's tape.
    echo_track: TapeTrack,
    /// The transport's wobble's delay line.
    wander: DelayLine,
    /// The tape's noise.
    hiss: Hiss,
    /// The playback curve, on the hiss alone — so the hiss is de-emphasised as
    /// if it were on the tape before the curve, as it is on a machine.
    hiss_playback: [ShelfState; 2],
    /// The compander's encoder.
    encoder: Compander,
    /// Its decoder.
    decoder: Compander,
    /// This channel's playback at 1 kHz, leaked into the other.
    crosstalk: Svf,
    /// The azimuth error's treble loss.
    azimuth: Svf,
    /// The echo's tape.
    echo_line: DelayLine,
    /// The echo path's low cut.
    echo_low: Svf,
    /// The echo path's high cut.
    echo_high: Svf,
    /// Where the echo reads, glided, in samples.
    echo_delay: f64,
    /// What the stop reads back as the tape slows.
    stop_line: DelayLine,
    /// The block as it arrived, before the machine works in place.
    arriving: Vec<f64>,
    /// ⛔ **The dry, delayed by exactly what the wet is late by.**
    dry: DryPath,
}

impl TapeChannel {
    /// A channel sized for the rate and block.
    fn new(sample_rate: f64, max_block: usize, seed: u64, latency: usize) -> Self {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = |seconds: f64| (seconds * sample_rate) as usize + 64;
        let mut crosstalk = Svf::default();
        crosstalk.set_coefficients(crosstalk_band(sample_rate));
        Self {
            track: TapeTrack::new(sample_rate, max_block, true),
            echo_track: TapeTrack::new(sample_rate, max_block, false),
            wander: DelayLine::new(samples(0.02)),
            hiss: Hiss::new(seed),
            hiss_playback: [ShelfState::default(); 2],
            encoder: Compander::new(sample_rate),
            decoder: Compander::new(sample_rate),
            crosstalk,
            azimuth: Svf::default(),
            echo_line: DelayLine::new(samples((MAX_ECHO_MS + MAX_ECHO_OFFSET_MS) / 1_000.0 + 0.05)),
            echo_low: Svf::default(),
            echo_high: Svf::default(),
            echo_delay: 1.0,
            stop_line: DelayLine::new(samples(MAX_STOP_S * 0.5)),
            arriving: vec![0.0; max_block.max(1)],
            dry: DryPath::delayed(latency),
        }
    }

    /// Empty everything.
    fn reset(&mut self) {
        self.track.reset();
        self.echo_track.reset();
        self.wander.reset();
        self.hiss.reset();
        for state in &mut self.hiss_playback {
            state.reset();
        }
        self.encoder.reset();
        self.decoder.reset();
        self.crosstalk.reset();
        self.azimuth.reset();
        self.echo_line.reset();
        self.echo_low.reset();
        self.echo_high.reset();
        self.stop_line.reset();
        self.arriving.fill(0.0);
        self.dry.reset();
    }
}

/// ⛔ **The transport's Stop**: the tape slowing to a halt, its pitch and its
/// level falling together (a playback head's voltage is proportional to the
/// tape's speed), then coming back.
#[derive(Clone, Copy, Debug, Default)]
struct Stop {
    /// Whether it is stopping or stopped.
    stopping: bool,
    /// How long since it began, in seconds.
    elapsed: f64,
    /// How far behind the tape the read has fallen, in samples.
    lag: f64,
    /// How much of the way back up it still has to come, `0.0 ..= 1.0`.
    resume: f64,
    /// The speed it was at when Play came back, and where it was reading.
    left_at: (f64, f64),
}

impl Stop {
    /// The tape's speed now, `0.0 ..= 1.0`, and one sample on.
    fn advance(&mut self, stop: bool, stop_seconds: f64, sample_rate: f64) -> f64 {
        if stop && !self.stopping {
            *self = Self {
                stopping: true,
                ..Self::default()
            };
        } else if !stop && self.stopping {
            let speed = self.speed(stop_seconds);
            *self = Self {
                resume: 1.0,
                left_at: (speed, self.lag),
                ..Self::default()
            };
        }
        if !self.stopping {
            self.resume = (self.resume - 1.0 / (RESUME_S * sample_rate)).max(0.0);
            return 1.0;
        }
        let speed = self.speed(stop_seconds);
        self.elapsed += 1.0 / sample_rate;
        self.lag += 1.0 - speed;
        speed
    }

    /// Where a stop that began `elapsed` ago has the tape, `0.0 ..= 1.0`.
    fn speed(&self, stop_seconds: f64) -> f64 {
        (1.0 - self.elapsed / stop_seconds.max(1e-3)).max(0.0)
    }
}

/// ⛔ **A line read `lag` samples back, linearly** — the stop's read, which
/// starts at no lag at all, where a fifth-order kernel would reach past the
/// write head.
fn read_behind(line: &DelayLine, lag: f64) -> f64 {
    let lag = lag.clamp(0.0, line.max_delay());
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let whole = lag.floor() as usize;
    let fraction = lag - lag.floor();
    let near = line.read_integer(whole);
    let far = line.read_integer(whole + 1);
    fraction.mul_add(far - near, near)
}

/// ⛔ **The output's soft clip**: linear to −3 dBFS, then a rounded top that
/// never passes full scale. ⚠ `Wavelyne Tape Echo`'s echoes go through it too (its ceiling,
/// `no_setting_lets_the_echoes_past_full_scale`): the one tape's rounded top, not a second.
pub(crate) fn soft_clip(sample: f64) -> f64 {
    /// Where it starts to bend.
    const KNEE: f64 = 0.707;
    let magnitude = sample.abs();
    if magnitude <= KNEE {
        return sample;
    }
    let room = 1.0 - KNEE;
    (KNEE + room * ((magnitude - KNEE) / room).tanh()).copysign(sample)
}

/// `Wavelyne Tape` — the tape saturation and machine model.
pub(crate) struct Tape {
    /// Its controls.
    params: Params,
    /// One of everything per channel.
    channels: Vec<TapeChannel>,
    /// ⛔ **The transport's wobble — ONE, for both channels.** Both ride the
    /// same tape past the same capstan.
    transport: Transport,
    /// Where the wobble has the read head, per frame of the block. ⚠ Sized in
    /// `prepare`.
    wanders: Vec<f64>,
    /// Output trim, smoothed.
    output: Smoothed,
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// The echo's level, smoothed.
    echo_mix: Smoothed,
    /// The Stop.
    stop: Stop,
    /// ⛔ **Land the echo's read on its time next block rather than glide** —
    /// after a prepare, a settle or a reset, so a rebuilt device starts where
    /// it was saved.
    snap: bool,
    /// Whether the echo was on last block.
    echo_was_on: bool,
    /// The rate it was prepared at.
    sample_rate: f64,
    /// The readings, per [`reading`].
    readings: [f64; reading::COUNT],
}

impl Tape {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: Vec::new(),
            transport: Transport::default(),
            wanders: Vec::new(),
            output: Smoothed::glide(1.0),
            mix: Smoothed::glide(1.0),
            echo_mix: Smoothed::glide(0.0),
            stop: Stop::default(),
            snap: true,
            echo_was_on: false,
            sample_rate: 48_000.0,
            readings: [0.0; reading::COUNT],
        }
    }

    /// ⛔ **How fast the tape is moving**, in inches per second — the
    /// selector's speed with the varispeed on it, kept to 1⅞–30 ips.
    fn speed_ips(&self) -> f64 {
        let selected = SPEEDS_IPS
            .get(self.params.index_at(tape::SPEED))
            .copied()
            .unwrap_or(15.0);
        (selected * (1.0 + self.params.get(tape::VARISPEED) / 100.0)).clamp(MIN_IPS, MAX_IPS)
    }

    /// ⛔ **The Calibration, in decibels against the reference** — what it adds
    /// to the drive and takes off the output.
    fn calibration_db(&self) -> f64 {
        20.0 * (self.params.get(tape::CALIBRATION) / CALIBRATION_REFERENCE).log10()
    }

    /// The equalisation standard at `index` of a selector, or Flat.
    fn standard(index: usize) -> Equalisation {
        Equalisation::ALL.get(index).copied().unwrap_or_default()
    }

    /// ⛔ **The machine, as the panel has it.**
    fn machine(&self) -> Machine {
        let record_eq = Self::standard(self.params.index_at(tape::RECORD_EQ));
        let playback = self.params.index_at(tape::PLAYBACK_EQ);
        Machine {
            speed_ips: self.speed_ips(),
            formulation: FORMULATIONS
                .get(self.params.index_at(tape::FORMULATION))
                .copied()
                .unwrap_or(FORMULATIONS[0]),
            bias: self.params.get(tape::BIAS),
            drive_db: self.params.get(tape::INPUT) + self.calibration_db(),
            saturation: self.params.get(tape::SATURATION) / 100.0,
            headroom_db: self.params.get(tape::HEADROOM),
            path: PATHS
                .get(self.params.index_at(tape::PATH))
                .copied()
                .unwrap_or_default(),
            record_eq,
            playback_eq: if playback == 0 {
                record_eq
            } else {
                Self::standard(playback - 1)
            },
            pre_emphasis: self.params.get(tape::PRE_EMPHASIS) / 100.0,
            head_bump_db: self.params.get(tape::HEAD_BUMP),
            hf_loss_hz: self.params.get(tape::HF_LOSS) * 1_000.0,
            gap_microns: self.params.get(tape::GAP_WIDTH),
            wear: self.params.get(tape::WEAR),
        }
    }

    /// ⛔ **The output gain, in decibels** — the Output, less the Calibration
    /// (constant output), less the Input when Auto Gain links them.
    fn output_db(&self) -> f64 {
        let linked = if self.params.on(tape::AUTO_GAIN) {
            self.params.get(tape::INPUT)
        } else {
            0.0
        };
        self.params.get(tape::OUTPUT) - self.calibration_db() - linked
    }

    /// The compander's encoder and decoder types.
    fn compander(&self) -> (NoiseReduction, NoiseReduction) {
        let encoder = NoiseReduction::ALL
            .get(self.params.index_at(tape::ENCODER))
            .copied()
            .unwrap_or_default();
        // ⚠ Off, the encoder's own, then the types from Four Band on.
        let decoder = match self.params.index_at(tape::DECODER) {
            0 => NoiseReduction::Off,
            1 => encoder,
            index => NoiseReduction::ALL
                .get(index - 1)
                .copied()
                .unwrap_or_default(),
        };
        (encoder, decoder)
    }

    /// The crosstalk, as an amplitude; zero at the bottom of its travel.
    fn crosstalk(&self) -> f64 {
        let db = self.params.get(tape::CROSSTALK);
        let floor = self.params.spec().params[tape::CROSSTALK].min;
        if db <= floor + 1e-9 {
            0.0
        } else {
            level::from_db(db)
        }
    }

    /// The azimuth error of `channel`'s track, in arc-minutes.
    fn azimuth_arcmin(&self, channel: usize) -> f64 {
        self.params.get(if channel == 0 {
            tape::LEFT_AZIMUTH
        } else {
            tape::RIGHT_AZIMUTH
        })
    }

    /// ⛔ **Where the read head sits when the transport is still**, in samples:
    /// back far enough for the wobble to wander either way and for an azimuth
    /// error to pull a track early.
    fn centre(&self) -> f64 {
        (WOBBLE_SECONDS + azimuth_reserve_seconds()).mul_add(self.sample_rate, WOBBLE_MARGIN)
    }

    /// ⛔ **The latency**: the oversampler's round trip and the read head's
    /// centre — a real delay whether or not anything is moving it.
    fn latency(&self) -> f64 {
        let oversampling = self
            .channels
            .first()
            .map_or(0.0, |channel| channel.track.latency_samples());
        oversampling + self.centre()
    }

    /// ⛔ **Where each side's echo reads**, in samples: its time, the right
    /// side's offset, and the machine's own latency — so a repeat lands its
    /// time after the sound it repeats, as the graph hears that sound.
    fn echo_targets(&self, context: &Context) -> [f64; CHANNELS] {
        let beats = DIVISIONS
            .get(self.params.index_at(tape::ECHO_SYNC))
            .copied()
            .unwrap_or(0.0);
        let seconds = if beats <= 0.0 {
            self.params.get(tape::ECHO_TIME) / 1_000.0
        } else {
            beats * 60.0 / context.tempo_bpm.max(1.0)
        }
        .min(MAX_ECHO_MS / 1_000.0);
        let offset = self.params.get(tape::ECHO_OFFSET) / 1_000.0;
        let latency = self.latency();
        [seconds, seconds + offset].map(|time| (time * self.sample_rate + latency).max(1.0))
    }

    /// The response the panel draws at `freq_hz`, in decibels — the left
    /// track's machine, its azimuth, the crosstalk and the output.
    fn response_db_at(&self, freq_hz: f64) -> f64 {
        let machine = self.machine();
        let design = MachineDesign::new(&machine, Track::One, self.sample_rate);
        let crosstalk = self.crosstalk();
        // ⚠ With the same signal on both sides the leak adds to its own side.
        let leak = if crosstalk > 0.0 {
            let band = crosstalk_band(self.sample_rate).response_at(freq_hz, self.sample_rate);
            20.0 * (crate::complex::Complex::ONE + band * crosstalk)
                .abs()
                .log10()
        } else {
            0.0
        };
        design.response_db_at(freq_hz)
            + azimuth_loss_db(self.azimuth_arcmin(0), machine.speed_ips, freq_hz)
            + leak
            + self.output_db()
    }
}

impl StockDevice for Tape {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        // ⚠ The latency the channels will have, before they exist: the
        // oversampler's round trip without building one, and the centre.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let latency = (Oversampler::kernel_latency_at(OVERSAMPLE) * 2.0 + self.centre())
            .round()
            .max(0.0) as usize;
        self.channels = (0..CHANNELS)
            .map(|index| TapeChannel::new(sample_rate, max_block, index as u64 + 1, latency))
            .collect();
        self.transport.reset();
        self.wanders = vec![0.0; max_block.max(1)];
        self.output.prepare(sample_rate);
        self.mix.prepare(sample_rate);
        self.echo_mix.prepare(sample_rate);
        self.stop = Stop::default();
        self.settle();
    }

    fn settle(&mut self) {
        self.output.jump(level::from_db(self.output_db()));
        self.mix.jump(self.params.get(tape::MIX) / 100.0);
        self.echo_mix.jump(self.params.get(tape::ECHO_MIX) / 100.0);
        self.snap = true;
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = self.latency().round().max(0.0) as u32;
        samples
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.reset();
        }
        self.transport.reset();
        self.stop = Stop::default();
        self.snap = true;
        self.echo_was_on = false;
        self.readings = [0.0; reading::COUNT];
    }

    fn curve_db_at(&self, freq_hz: f64) -> Option<f64> {
        Some(self.response_db_at(freq_hz))
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        for (slot, value) in out.iter_mut().zip(self.readings) {
            #[allow(clippy::cast_possible_truncation)]
            let narrowed = value as f32;
            *slot = narrowed;
        }
        true
    }

    #[allow(clippy::too_many_lines)]
    fn process(&mut self, block: &mut Block<'_>) {
        if self.channels.len() < CHANNELS {
            return;
        }
        let rate = self.sample_rate;
        let context = block.context;
        let frames = block.frames().min(self.wanders.len());

        // ── Read once: the machine, per track, and everything around it ──
        let machine = self.machine();
        let one = MachineDesign::new(&machine, Track::One, rate);
        let two = if self.params.index_at(tape::STEREO_TRACKS) == 1 {
            MachineDesign::new(&machine, Track::Two, rate)
        } else {
            one
        };
        let drive = one.drive();
        let speed = machine.speed_ips;
        let hiss = HissSettings::new(
            self.params.get(tape::HISS),
            self.params.get(tape::MODULATION_NOISE),
            self.params.on(tape::AUTO_MUTE),
            speed,
            rate,
        );
        let hiss_playback: [Option<Shelf>; 2] = equalisation(machine.playback_eq, false, rate);
        let (encoder, decoder) = self.compander();
        let compander_mix = self.params.get(tape::COMPANDER_MIX) / 100.0;
        let crosstalk = self.crosstalk();
        let centre = self.centre();
        let azimuth: [f64; CHANNELS] = core::array::from_fn(|channel| {
            azimuth_seconds(self.azimuth_arcmin(channel), channel == 0, speed) * rate
        });
        let azimuth_loss: [Option<f64>; CHANNELS] = core::array::from_fn(|channel| {
            azimuth_corner_hz(self.azimuth_arcmin(channel), speed)
                .filter(|corner| *corner < rate * 0.45)
        });
        let wow = self.params.get(tape::WOW) / 100.0;
        let flutter = self.params.get(tape::FLUTTER) / 100.0;
        let wow_scale = rate_scale(speed, self.params.get(tape::WOW_RATE));
        let flutter_scale = rate_scale(speed, self.params.get(tape::FLUTTER_RATE));
        let wobble_depth = WOBBLE_SECONDS * rate;

        let echo_mode = self.params.index_at(tape::ECHO);
        let echo_on = echo_mode != ECHO_OFF;
        let feedback = if echo_mode == ECHO_SLAP {
            0.0
        } else {
            self.params.get(tape::ECHO_FEEDBACK) / 100.0
        };
        let ping_pong = echo_mode == ECHO_PING_PONG;
        let echo_only = self.params.index_at(tape::ECHO_ROUTING) == 1;
        let echo_targets = self.echo_targets(&context);
        let echo_glide = 1.0 - crate::filter::time_coefficient(ECHO_GLIDE_S, rate);
        let echo_low =
            Band::high_pass(self.params.get(tape::ECHO_LOW_CUT), FLAT_Q_ECHO).coefficients(rate);
        let echo_high =
            Band::low_pass(self.params.get(tape::ECHO_HIGH_CUT), FLAT_Q_ECHO).coefficients(rate);
        let soft = self.params.on(tape::SOFT_CLIP);
        let stopping = self.params.index_at(tape::TRANSPORT) == 1;
        let stop_seconds = self.params.get(tape::STOP_TIME) / 1_000.0;

        self.output.set(level::from_db(self.output_db()));
        self.mix.set(self.params.get(tape::MIX) / 100.0);
        self.echo_mix.set(self.params.get(tape::ECHO_MIX) / 100.0);
        // ⛔ An echo switched on starts from blank tape — never from whatever
        // its line held the last time it was on. ⚠ A fill, not a resize.
        let snap = core::mem::replace(&mut self.snap, false) || (echo_on && !self.echo_was_on);
        if echo_on && !self.echo_was_on {
            for state in &mut self.channels {
                state.echo_line.reset();
                state.echo_track.reset();
                state.echo_low.reset();
                state.echo_high.reset();
            }
        }
        self.echo_was_on = echo_on;

        // ── Stage 1: per channel, the block through the encoder and the machine ──
        let [left, right] = &mut block.lanes;
        let mut lanes = [&mut **left, &mut **right];
        let mut peaks = [0.0_f64; 2];
        for (index, lane) in lanes.iter_mut().enumerate() {
            let state = &mut self.channels[index];
            let lane = &mut lane[..frames];
            state.arriving[..frames].copy_from_slice(lane);
            let design = if index == 0 { &one } else { &two };
            state.encoder.set_kind(encoder);
            state.decoder.set_kind(decoder);
            if encoder != NoiseReduction::Off {
                for sample in lane.iter_mut() {
                    *sample = state.encoder.encode(*sample, compander_mix);
                }
            }
            state.track.set_design(design);
            state.echo_track.set_design(design);
            state.track.run(lane);
            let [circuits, field] = state.track.take_peaks();
            peaks[0] = peaks[0].max(circuits);
            peaks[1] = peaks[1].max(field * design.knee());
            if let Some(corner) = azimuth_loss[index] {
                state
                    .azimuth
                    .set_coefficients(Band::low_pass(corner, FLAT_Q_ECHO).coefficients(rate));
            }
            state.echo_low.set_coefficients(echo_low);
            state.echo_high.set_coefficients(echo_high);
            if snap {
                state.echo_delay = echo_targets[index];
            }
        }

        // ⚠ **The wobble once a frame, for both channels.**
        for slot in &mut self.wanders[..frames] {
            *slot = self
                .transport
                .advance(wow, flutter, wow_scale, flutter_scale, rate);
        }

        // ── Stage 2: per frame, both channels ──
        let mut input_peak = 0.0_f64;
        let mut output_peak = 0.0_f64;
        let mut speed_now = 1.0;
        for (frame, &wander) in self.wanders[..frames].iter().enumerate() {
            let mut playback = [0.0_f64; CHANNELS];
            for (index, value) in playback.iter_mut().enumerate() {
                let state = &mut self.channels[index];
                state.wander.write(lanes[index][frame]);
                // ⚠ The transport's wobble is a moving read position, which is
                // what makes it a pitch wobble rather than a tremolo.
                let mut signal = state.wander.read(
                    wander
                        .mul_add(wobble_depth, centre + azimuth[index])
                        .max(1.0),
                );
                let arriving = state.arriving[frame];
                let mut noise = state.hiss.next(arriving, signal, &hiss);
                if noise != 0.0 {
                    for (memory, shelf) in state.hiss_playback.iter_mut().zip(&hiss_playback) {
                        if let Some(shelf) = shelf {
                            noise = memory.process(shelf, noise);
                        }
                    }
                    signal += noise;
                }
                if decoder != NoiseReduction::Off {
                    signal = state.decoder.decode(signal / drive, compander_mix) * drive;
                }
                if azimuth_loss[index].is_some() {
                    signal = state.azimuth.process(signal);
                }
                *value = signal;
            }

            // ⛔ Crosstalk: each side's 1 kHz band, leaked into the other.
            if crosstalk > 0.0 {
                let from_left = self.channels[0].crosstalk.process(playback[0]);
                let from_right = self.channels[1].crosstalk.process(playback[1]);
                playback[0] = crosstalk.mul_add(from_right, playback[0]);
                playback[1] = crosstalk.mul_add(from_left, playback[1]);
            }

            // ⛔ The echo: read, filtered, fed back onto its own tape through
            // the machine — every repeat re-recorded, as on a tape echo.
            let echo_level = self.echo_mix.advance();
            let mut wet = playback;
            if echo_on {
                let mut repeats = [0.0_f64; CHANNELS];
                for (index, repeat) in repeats.iter_mut().enumerate() {
                    let state = &mut self.channels[index];
                    state.echo_delay = echo_glide
                        .mul_add(echo_targets[index] - state.echo_delay, state.echo_delay);
                    let read = state
                        .echo_line
                        .read(wander.mul_add(wobble_depth, state.echo_delay).max(1.0));
                    *repeat = state.echo_high.process(state.echo_low.process(read));
                }
                let arriving = [
                    self.channels[0].arriving[frame],
                    self.channels[1].arriving[frame],
                ];
                let back = |repeat: f64| bound_feedback(feedback * repeat / drive);
                let feeds = if ping_pong {
                    [
                        0.5f64.mul_add(arriving[0] + arriving[1], back(repeats[1])),
                        back(repeats[0]),
                    ]
                } else {
                    [
                        arriving[0] + back(repeats[0]),
                        arriving[1] + back(repeats[1]),
                    ]
                };
                for (index, feed) in feeds.iter().enumerate() {
                    let state = &mut self.channels[index];
                    let recorded = state.echo_track.tick(bound_feedback(*feed));
                    state.echo_line.write(recorded);
                    wet[index] = if echo_only {
                        echo_level * repeats[index]
                    } else {
                        echo_level.mul_add(repeats[index], playback[index])
                    };
                }
            }

            // ⛔ The Stop: the tape slowing, its pitch and its level together.
            speed_now = self.stop.advance(stopping, stop_seconds, rate);
            let gain = self.output.advance();
            let blend = self.mix.advance();
            for (index, sample) in wet.iter().enumerate() {
                let state = &mut self.channels[index];
                let mut signal = *sample * gain;
                if soft {
                    signal = soft_clip(signal);
                }
                state.stop_line.write(signal);
                if self.stop.stopping {
                    signal = if speed_now > 0.0 {
                        speed_now * read_behind(&state.stop_line, self.stop.lag)
                    } else {
                        0.0
                    };
                } else if self.stop.resume > 0.0 {
                    let (was, lag) = self.stop.left_at;
                    let behind = was * read_behind(&state.stop_line, lag);
                    signal = self.stop.resume.mul_add(behind - signal, signal);
                }
                let arriving = state.arriving[frame];
                // ⛔ Mixed against the dry as late as the wet.
                let dry = state.dry.tick(arriving);
                let out = blend.mul_add(signal - dry, dry);
                lanes[index][frame] = out;
                input_peak = input_peak.max(arriving.abs());
                output_peak = output_peak.max(out.abs());
            }
        }

        let db = |value: f64| level::to_db(value.max(1e-10));
        self.readings[reading::INPUT_DB] = db(input_peak);
        self.readings[reading::OUTPUT_DB] = db(output_peak);
        self.readings[reading::CIRCUITS_DB] = db(peaks[0] / 0.5);
        self.readings[reading::TAPE_DB] = db(peaks[1]);
        self.readings[reading::TRANSPORT] = speed_now;
    }
}

/// The Q of the echo path's cuts and the azimuth's loss.
const FLAT_Q_ECHO: f64 = core::f64::consts::FRAC_1_SQRT_2;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{magnitude_at, measure_latency, render, render_stereo, sine, GATE_RATE};

    /// A fresh `Wavelyne Tape` at the gate rate with `settings`, settled.
    fn tape_with(settings: &[(usize, f64)]) -> Tape {
        let spec = registry::find("tape").expect("in the roster");
        let mut tape = Tape::new(spec);
        tape.prepare(GATE_RATE, 512);
        for (index, value) in settings {
            tape.set_param(*index, *value);
        }
        tape.settle();
        tape
    }

    /// The quiet, steady settings a response is measured at.
    const STILL: [(usize, f64); 3] = [(tape::WOW, 0.0), (tape::FLUTTER, 0.0), (tape::HISS, -120.0)];

    /// `tape`'s gain at `freq_hz` for a quiet tone, in decibels.
    fn gain_db(tape: &mut Tape, freq_hz: f64) -> f64 {
        crate::testing::measure_db_at_level(tape, freq_hz, GATE_RATE, -50.0)
    }

    #[test]
    fn every_index_names_the_control_the_registry_has_there() {
        // ⛔ A project stores these by position: each constant names the
        // control at its index, and the old twelve have not moved.
        let spec = registry::find("tape").expect("in the roster");
        for (index, id) in [
            (INPUT, "input"),
            (BIAS, "bias"),
            (SPEED, "speed"),
            (FORMULATION, "formulation"),
            (HEAD_BUMP, "head_bump"),
            (HF_LOSS, "hf_loss"),
            (WOW, "wow"),
            (FLUTTER, "flutter"),
            (HISS, "hiss"),
            (WEAR, "wear"),
            (MIX, "mix"),
            (OUTPUT, "output"),
            (CALIBRATION, "calibration"),
            (AUTO_GAIN, "auto_gain"),
            (SATURATION, "saturation"),
            (HEADROOM, "headroom"),
            (PATH, "path"),
            (RECORD_EQ, "record_eq"),
            (PLAYBACK_EQ, "playback_eq"),
            (PRE_EMPHASIS, "pre_emphasis"),
            (MODULATION_NOISE, "modulation_noise"),
            (AUTO_MUTE, "auto_mute"),
            (WOW_RATE, "wow_rate"),
            (FLUTTER_RATE, "flutter_rate"),
            (CROSSTALK, "crosstalk"),
            (GAP_WIDTH, "gap_width"),
            (LEFT_AZIMUTH, "left_azimuth"),
            (RIGHT_AZIMUTH, "right_azimuth"),
            (STEREO_TRACKS, "stereo_tracks"),
            (VARISPEED, "varispeed"),
            (SOFT_CLIP, "soft_clip"),
            (ENCODER, "encoder"),
            (DECODER, "decoder"),
            (COMPANDER_MIX, "compander_mix"),
            (ECHO, "echo"),
            (ECHO_TIME, "echo_time"),
            (ECHO_SYNC, "echo_sync"),
            (ECHO_MIX, "echo_mix"),
            (ECHO_FEEDBACK, "echo_feedback"),
            (ECHO_LOW_CUT, "echo_low_cut"),
            (ECHO_HIGH_CUT, "echo_high_cut"),
            (ECHO_ROUTING, "echo_routing"),
            (ECHO_OFFSET, "echo_offset"),
            (TRANSPORT, "transport"),
            (STOP_TIME, "stop_time"),
        ] {
            assert_eq!(spec.params[index].id, id, "at {index}");
        }
        assert_eq!(spec.params.len(), COUNT);
        // ⚠ The choices the DSP indexes by position, held to the tables.
        assert_eq!(spec.params[FORMULATION].choices.len(), FORMULATIONS.len());
        assert_eq!(spec.params[PATH].choices.len(), PATHS.len());
        assert_eq!(
            spec.params[RECORD_EQ].choices.len(),
            Equalisation::ALL.len()
        );
        assert_eq!(
            spec.params[PLAYBACK_EQ].choices.len(),
            Equalisation::ALL.len() + 1
        );
        assert_eq!(
            spec.params[ENCODER].choices.len(),
            NoiseReduction::ALL.len()
        );
        assert_eq!(
            spec.params[DECODER].choices.len(),
            NoiseReduction::ALL.len() + 1
        );
        assert_eq!(spec.params[ECHO_SYNC].choices.len(), DIVISIONS.len());
    }

    #[test]
    fn the_defaults_are_the_machine_it_always_was() {
        // ⛔ Back-compat: an old project carries none of the new controls, so
        // they take their defaults — and at their defaults every new stage is
        // OUT, not merely flat.
        let tape = tape_with(&[]);
        let machine = tape.machine();
        assert_eq!(machine.record_eq, Equalisation::Flat);
        assert_eq!(machine.playback_eq, Equalisation::Flat);
        assert_eq!(machine.path, Path::Tape);
        assert_eq!(machine.pre_emphasis, 0.0);
        assert_eq!(machine.saturation, 0.0);
        assert_eq!(machine.speed_ips, 15.0);
        assert_eq!(machine.drive_db, 0.0);
        assert!((machine.gap_microns - 2.54).abs() < 1e-12);
        assert_eq!(tape.compander(), (NoiseReduction::Off, NoiseReduction::Off));
        assert_eq!(tape.crosstalk(), 0.0);
        assert_eq!(tape.output_db(), 0.0);
        assert_eq!(tape.params.index_at(ECHO), ECHO_OFF);
    }

    #[test]
    fn the_head_bump_moves_with_the_tape_speed() {
        // ⛔⛔ § 2 names **55 Hz at 15 ips**, and the bump moves with speed
        // because it comes from the tape's wrap around the head — a fixed
        // length, so a faster tape puts it higher. ⛔ Varispeed moves it too.
        for (index, ips) in SPEEDS_IPS.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let tape = tape_with(&[(tape::SPEED, index as f64)]);
            let design = MachineDesign::new(&tape.machine(), Track::One, GATE_RATE);
            let expected = 55.0 * ips / 15.0;
            assert!(
                (design.bump_hz() - expected).abs() < 0.5,
                "at {ips} ips the bump was at {} Hz",
                design.bump_hz()
            );
        }
        let tape = tape_with(&[(tape::VARISPEED, -50.0)]);
        let design = MachineDesign::new(&tape.machine(), Track::One, GATE_RATE);
        assert!(
            (design.bump_hz() - 27.5).abs() < 0.1,
            "{}",
            design.bump_hz()
        );
    }

    #[test]
    fn the_head_bump_measures_what_its_control_says() {
        // ⛔ **Measured against its setting** (TASK-641's Verify): through the
        // device, a quiet tone at the bump's own frequency comes out lifted by
        // what the drawn curve — the Head Bump control's bell — says, and the
        // lift grows with the control.
        let mut lifts = Vec::new();
        for bump in [0.0, 4.0, 8.0] {
            let mut settings = STILL.to_vec();
            settings.push((tape::HEAD_BUMP, bump));
            let mut tape = tape_with(&settings);
            let drawn = tape.response_db_at(55.0) - tape.response_db_at(1_000.0);
            let measured = gain_db(&mut tape, 55.0) - gain_db(&mut tape, 1_000.0);
            assert!(
                (drawn - measured).abs() < 0.5,
                "a {bump} dB bump drew {drawn:.2} dB and measured {measured:.2}"
            );
            lifts.push(measured);
        }
        assert!(
            lifts[1] > lifts[0] + 3.0 && lifts[2] > lifts[1] + 3.0,
            "the bump did not follow its control: {lifts:?}"
        );
    }

    #[test]
    fn the_gap_loss_is_the_formula_and_not_a_guess() {
        // ⛔ **`|sin(x)/x|` with `x = π·f·g/v`** — a head cannot resolve a
        // wavelength shorter than its own gap. Null at `f = v/g`, flat at DC,
        // duller at a slower tape, a worn head or a wider gap.
        let design = |settings: &[(usize, f64)]| {
            let tape = tape_with(settings);
            MachineDesign::new(&tape.machine(), Track::One, GATE_RATE)
        };
        let fresh = design(&[(tape::WEAR, 0.0)]);
        assert!(fresh.gap_loss_db(1.0).abs() < 0.001, "DC was not flat");
        let null_hz = 15.0 / (2.54 / 25_400.0);
        assert!(fresh.gap_loss_db(null_hz) < -60.0);
        let slow = design(&[(tape::WEAR, 0.0), (tape::SPEED, 0.0)]).gap_loss_db(15_000.0);
        let fast = design(&[(tape::WEAR, 0.0), (tape::SPEED, 2.0)]).gap_loss_db(15_000.0);
        assert!(slow < fast, "7½ ips read {slow} and 30 ips read {fast}");
        let worn = design(&[(tape::WEAR, 0.9)]).gap_loss_db(15_000.0);
        assert!(worn < fresh.gap_loss_db(15_000.0) - 1.0);
        // ⛔ The Gap Width control is the gap in the formula.
        let wide = design(&[(tape::WEAR, 0.0), (tape::GAP_WIDTH, 5.0)]);
        let x = core::f64::consts::PI * 15_000.0 * (5.0 / 25_400.0) / 15.0;
        let expected = 20.0 * (x.sin() / x).abs().log10();
        assert!((wide.gap_loss_db(15_000.0) - expected).abs() < 1e-9);
    }

    /// The instantaneous frequency of a steady tone through `tape`, from the
    /// time between its upward zero crossings, as `(time, hertz)`.
    fn pitch_track(tape: &mut Tape, tone_hz: f64, seconds: f64) -> Vec<(f64, f64)> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = (seconds * GATE_RATE) as usize;
        let input = sine(tone_hz, 0.1, frames, GATE_RATE);
        let output = render(tape, &input, 480);
        let mut crossings = Vec::new();
        for n in 1..output.len() {
            if output[n - 1] < 0.0 && output[n] >= 0.0 {
                let fraction = -output[n - 1] / (output[n] - output[n - 1]);
                #[allow(clippy::cast_precision_loss)]
                crossings.push((n as f64 - 1.0 + fraction) / GATE_RATE);
            }
        }
        crossings
            .windows(2)
            .skip(200)
            .map(|pair| (pair[1], 1.0 / (pair[1] - pair[0])))
            .collect()
    }

    #[test]
    fn wow_and_flutter_measure_what_their_controls_say() {
        // ⛔⛔ **Measured against the settings** (TASK-641's Verify). The read
        // head is displaced by `WOBBLE_SECONDS · w(t)`; a tone `f₀` read
        // through it comes out at `f₀·(1 − d′(t))`. Wow alone is its one rate,
        // 0.61 Hz × (speed/15) × Wow Rate, weighed 1/1.86 of the depth — so
        // its peak deviation is `f₀·D·(1/1.86)·2π·r`, by hand. Measured as the
        // pitch track's peak swing, and its rate from the swing's period.
        let tone = 2_000.0;
        let deviation = |track: &[(f64, f64)]| {
            let (low, high) = track.iter().fold((f64::MAX, f64::MIN), |(lo, hi), (_, f)| {
                (lo.min(*f), hi.max(*f))
            });
            (high - low) / 2.0
        };
        let expected = |rate_hz: f64| {
            let weights: f64 = [1.0, 0.55, 0.22, 0.09].iter().sum();
            tone * WOBBLE_SECONDS / weights * core::f64::consts::TAU * rate_hz
        };
        // Wow at 100 %, the machine's rate and twice it (and twice the speed).
        for (settings, rate_hz) in [
            (vec![(tape::WOW_RATE, 100.0)], 0.61),
            (vec![(tape::WOW_RATE, 200.0)], 1.22),
            (vec![(tape::SPEED, 2.0)], 1.22),
        ] {
            let mut all = vec![
                (tape::WOW, 100.0),
                (tape::FLUTTER, 0.0),
                (tape::HISS, -120.0),
            ];
            all.extend(settings);
            let mut tape = tape_with(&all);
            let track = pitch_track(&mut tape, tone, 4.0);
            let swing = deviation(&track);
            let want = expected(rate_hz);
            assert!(
                (swing - want).abs() < want * 0.15,
                "wow at {rate_hz} Hz swung {swing:.3} Hz against {want:.3}"
            );
        }
        // ⛔ And off is off: a still transport keeps the pitch.
        let mut still = tape_with(&[(tape::WOW, 0.0), (tape::FLUTTER, 0.0), (tape::HISS, -120.0)]);
        let swing = deviation(&pitch_track(&mut still, tone, 1.0));
        assert!(swing < 0.05, "a still transport swung {swing} Hz");
        // ⛔ Flutter's 6 Hz component answers to the Flutter Rate.
        let mut fast = tape_with(&[
            (tape::WOW, 0.0),
            (tape::FLUTTER, 100.0),
            (tape::FLUTTER_RATE, 200.0),
            (tape::HISS, -120.0),
        ]);
        let mut slow = tape_with(&[
            (tape::WOW, 0.0),
            (tape::FLUTTER, 100.0),
            (tape::HISS, -120.0),
        ]);
        let fast_swing = deviation(&pitch_track(&mut fast, tone, 1.0));
        let slow_swing = deviation(&pitch_track(&mut slow, tone, 1.0));
        assert!(
            (fast_swing / slow_swing - 2.0).abs() < 0.3,
            "twice the flutter rate swung {fast_swing:.2} against {slow_swing:.2}"
        );
    }

    #[test]
    fn the_calibration_drives_the_tape_at_constant_output() {
        // ⛔ The Calibration is tape drive at constant output: a quiet tone
        // comes out at the same level whatever it is set to, and a loud one
        // is driven into more distortion the higher it goes.
        let third = |calibration: f64, level_db: f64| {
            let mut tape = tape_with(&[
                (tape::CALIBRATION, calibration),
                (tape::WOW, 0.0),
                (tape::FLUTTER, 0.0),
                (tape::HISS, -120.0),
            ]);
            let amplitude = level::from_db(level_db);
            let input = sine(300.0, amplitude, 32_768, GATE_RATE);
            let output = render(&mut tape, &input, 512);
            let settled = &output[16_384..];
            (
                magnitude_at(settled, 300.0, GATE_RATE) / amplitude,
                magnitude_at(settled, 900.0, GATE_RATE) / magnitude_at(settled, 300.0, GATE_RATE),
            )
        };
        let (quiet_low, _) = third(150.0, -50.0);
        let (quiet_high, _) = third(1_020.0, -50.0);
        assert!(
            (level::to_db(quiet_low) - level::to_db(quiet_high)).abs() < 0.2,
            "a quiet tone moved {:.2} dB with the calibration",
            level::to_db(quiet_high) - level::to_db(quiet_low)
        );
        let (_, thd_low) = third(185.0, -6.0);
        let (_, thd_high) = third(1_020.0, -6.0);
        assert!(thd_high > thd_low * 3.0, "{thd_low} against {thd_high}");
    }

    #[test]
    fn auto_gain_takes_the_input_back_off_the_output() {
        let level_at = |input: f64, auto: f64| {
            let mut tape = tape_with(&[
                (tape::INPUT, input),
                (tape::AUTO_GAIN, auto),
                (tape::WOW, 0.0),
                (tape::FLUTTER, 0.0),
                (tape::HISS, -120.0),
            ]);
            gain_db(&mut tape, 1_000.0)
        };
        let linked = level_at(12.0, 1.0) - level_at(0.0, 1.0);
        let free = level_at(12.0, 0.0) - level_at(0.0, 0.0);
        assert!(linked.abs() < 0.5, "auto gain left {linked:.2} dB");
        assert!((free - 12.0).abs() < 0.5, "without it, {free:.2} dB");
    }

    #[test]
    fn the_circuits_alone_keep_the_curves_and_lose_the_tape() {
        // ⛔ Circuits Only takes the tape out (no bump, no gap loss) and keeps
        // the record and playback curves; Full Band keeps the tape's bump and
        // loses only its band-limiting.
        let response = |path: f64, freq: f64| {
            let mut tape = tape_with(&[
                (tape::PATH, path),
                (tape::WOW, 0.0),
                (tape::FLUTTER, 0.0),
                (tape::HISS, -120.0),
                (tape::HF_LOSS, 4.0),
            ]);
            gain_db(&mut tape, freq)
        };
        let tape_top = response(0.0, 12_000.0) - response(0.0, 1_000.0);
        let circuits_top = response(1.0, 12_000.0) - response(1.0, 1_000.0);
        let full_top = response(2.0, 12_000.0) - response(2.0, 1_000.0);
        assert!(tape_top < -6.0, "the tape kept its top: {tape_top:.2}");
        assert!(
            circuits_top.abs() < 0.5,
            "the circuits lost {circuits_top:.2}"
        );
        assert!(full_top.abs() < 0.5, "full band lost {full_top:.2}");
        let circuits_bump = response(1.0, 55.0) - response(1.0, 1_000.0);
        let full_bump = response(2.0, 55.0) - response(2.0, 1_000.0);
        assert!(circuits_bump.abs() < 0.3, "{circuits_bump}");
        assert!(full_bump > 1.5, "{full_bump}");
    }

    #[test]
    fn the_crosstalk_leaks_what_its_control_says_at_one_kilohertz() {
        // ⛔ A tone on the left only: the right reads it at the Crosstalk
        // setting at 1 kHz, less away from it, and nothing at the floor.
        for (setting, expect) in [(-40.0, Some(-40.0)), (-100.0, None)] {
            let mut tape = tape_with(&[
                (tape::CROSSTALK, setting),
                (tape::WOW, 0.0),
                (tape::FLUTTER, 0.0),
                (tape::HISS, -120.0),
            ]);
            let tone = sine(1_000.0, 0.01, 32_768, GATE_RATE);
            let quiet = vec![0.0; 32_768];
            let (left, right) = render_stereo(&mut tape, &tone, &quiet, 480);
            let leak = magnitude_at(&right[16_384..], 1_000.0, GATE_RATE)
                / magnitude_at(&left[16_384..], 1_000.0, GATE_RATE);
            match expect {
                Some(db) => assert!(
                    (level::to_db(leak) - db).abs() < 1.0,
                    "{setting} dB leaked {:.2} dB",
                    level::to_db(leak)
                ),
                None => assert!(right.iter().all(|sample| *sample == 0.0)),
            }
        }
    }

    #[test]
    fn the_azimuth_puts_the_two_tracks_apart_by_their_geometry() {
        // ⛔ Opposite errors put an impulse on the two sides apart by twice
        // `offset·tan(θ)/v` — at 1⅞ ips and ±2′, 51.8 µs, 2.5 samples.
        let mut tape = tape_with(&[
            (tape::SPEED, 0.0),
            (tape::VARISPEED, -75.0),
            (tape::LEFT_AZIMUTH, 2.0),
            (tape::RIGHT_AZIMUTH, 2.0),
            (tape::WOW, 0.0),
            (tape::FLUTTER, 0.0),
            (tape::HISS, -120.0),
            (tape::HF_LOSS, 20.0),
        ]);
        let tone = sine(300.0, 0.01, 32_768, GATE_RATE);
        let (left, right) = render_stereo(&mut tape, &tone, &tone, 480);
        // The phase difference of the 300 Hz tone, as a time.
        let phase = |signal: &[f64]| {
            let omega = core::f64::consts::TAU * 300.0 / GATE_RATE;
            let (mut re, mut im) = (0.0, 0.0);
            for (n, sample) in signal.iter().enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let at = omega * n as f64;
                re += sample * at.cos();
                im -= sample * at.sin();
            }
            im.atan2(re)
        };
        let apart_s =
            (phase(&right[16_384..]) - phase(&left[16_384..])) / (core::f64::consts::TAU * 300.0);
        let expected = 2.0 * azimuth_seconds(2.0, true, 1.875);
        assert!(
            (apart_s - expected).abs() < expected * 0.1,
            "the tracks sat {apart_s:e} s apart against {expected:e}"
        );
    }

    #[test]
    fn the_echo_lands_its_time_after_the_sound_and_feeds_back_bounded() {
        // ⛔ An impulse through Echo Only at 100 ms: the first repeat lands
        // 100 ms after the machine's own output would — the latency is the
        // graph's to compensate, the time is the echo's — and at full feedback
        // the repeats stay bounded.
        let mut tape = tape_with(&[
            (tape::ECHO, 2.0),
            (tape::ECHO_TIME, 100.0),
            (tape::ECHO_FEEDBACK, 100.0),
            (tape::ECHO_ROUTING, 1.0),
            (tape::ECHO_MIX, 100.0),
            (tape::WOW, 0.0),
            (tape::FLUTTER, 0.0),
            (tape::HISS, -120.0),
        ]);
        let latency = tape.latency_samples() as usize;
        let mut input = vec![0.0; 48_000 * 3];
        input[1_000] = 0.5;
        let output = render(&mut tape, &input, 480);
        let first = output[1_000..12_000]
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .map(|(at, _)| at)
            .expect("an output");
        let expected = 4_800 + latency;
        assert!(
            first.abs_diff(expected) <= 8,
            "the repeat came {first} samples after the impulse, not {expected}"
        );
        assert!(output
            .iter()
            .all(|sample| sample.is_finite() && sample.abs() < 4.0));
        // ⛔ Slap is one repeat: nothing comes back a second time.
        let mut slap = tape_with(&[
            (tape::ECHO, 1.0),
            (tape::ECHO_TIME, 100.0),
            (tape::ECHO_ROUTING, 1.0),
            (tape::ECHO_MIX, 100.0),
            (tape::WOW, 0.0),
            (tape::FLUTTER, 0.0),
            (tape::HISS, -120.0),
        ]);
        let output = render(&mut slap, &input, 480);
        let second = output[1_000 + 9_600 - 200..1_000 + 9_600 + latency + 400]
            .iter()
            .fold(0.0_f64, |most, sample| most.max(sample.abs()));
        assert!(second < 1e-6, "a slap repeated: {second}");
    }

    #[test]
    fn the_stop_slows_the_tape_to_silence_and_play_brings_it_back() {
        // ⛔ The transport's Stop: the pitch falls (the read falls behind the
        // tape) and the level with it, to silence; Play brings the machine
        // straight back.
        let mut tape = tape_with(&[
            (tape::WOW, 0.0),
            (tape::FLUTTER, 0.0),
            (tape::HISS, -120.0),
            (tape::STOP_TIME, 500.0),
        ]);
        let tone = sine(1_000.0, 0.2, 48_000, GATE_RATE);
        let _ = render(&mut tape, &tone[..9_600], 480);
        tape.set_param(tape::TRANSPORT, 1.0);
        let stopping = render(&mut tape, &tone[9_600..48_000], 480);
        let early = stopping[..4_800]
            .iter()
            .fold(0.0_f64, |m, s| m.max(s.abs()));
        let late = stopping[24_000..]
            .iter()
            .fold(0.0_f64, |m, s| m.max(s.abs()));
        assert!(early > 0.1 && late == 0.0, "early {early}, late {late}");
        tape.set_param(tape::TRANSPORT, 0.0);
        let back = render(&mut tape, &tone[..9_600], 480);
        let level_back = magnitude_at(&back[4_800..], 1_000.0, GATE_RATE);
        assert!(level_back > 0.15, "play came back at {level_back}");
    }

    #[test]
    fn the_two_tracks_differ_only_when_each_side_has_its_own() {
        let tone = sine(3_000.0, 0.3, 16_384, GATE_RATE);
        for (tracks, apart) in [(0.0, false), (1.0, true)] {
            let mut tape = tape_with(&[
                (tape::STEREO_TRACKS, tracks),
                (tape::WOW, 0.0),
                (tape::FLUTTER, 0.0),
                (tape::HISS, -120.0),
            ]);
            let (left, right) = render_stereo(&mut tape, &tone, &tone, 480);
            let difference = left
                .iter()
                .zip(&right)
                .fold(0.0_f64, |most, (l, r)| most.max((l - r).abs()));
            assert_eq!(difference > 1e-6, apart, "tracks {tracks}: {difference}");
        }
    }

    #[test]
    fn the_soft_clip_holds_full_scale() {
        let mut tape = tape_with(&[
            (tape::SOFT_CLIP, 1.0),
            (tape::OUTPUT, 18.0),
            (tape::WOW, 0.0),
            (tape::FLUTTER, 0.0),
        ]);
        let output = render(&mut tape, &sine(200.0, 0.8, 16_384, GATE_RATE), 480);
        let peak = output.iter().fold(0.0_f64, |m, s| m.max(s.abs()));
        assert!(peak <= 1.0 && peak > 0.9, "{peak}");
        assert_eq!(soft_clip(0.5), 0.5);
    }

    #[test]
    fn the_latency_declared_is_the_latency_measured_at_every_speed_and_path() {
        for settings in [
            vec![],
            vec![(tape::SPEED, 0.0), (tape::VARISPEED, -75.0)],
            vec![(tape::PATH, 1.0)],
            vec![(tape::LEFT_AZIMUTH, 2.0), (tape::RIGHT_AZIMUTH, -2.0)],
        ] {
            let mut tape = tape_with(&settings);
            let declared = tape.latency_samples() as usize;
            let measured = measure_latency(&mut tape, 8_192).expect("an impulse came out");
            assert!(
                measured >= declared.saturating_sub(3) && measured <= declared + 8,
                "{settings:?} declared {declared} and measured {measured}"
            );
        }
    }

    #[test]
    fn the_noise_reduction_takes_the_hiss_down() {
        // ⛔ What a compander is for: a quiet tone with hiss under it, through
        // a matched Four Band pair, comes out with less hiss beside it.
        let hiss_left = |encoder: f64| {
            let mut tape = tape_with(&[
                (tape::HISS, -60.0),
                (tape::AUTO_MUTE, 0.0),
                (tape::ENCODER, encoder),
                (tape::WOW, 0.0),
                (tape::FLUTTER, 0.0),
            ]);
            let tone = sine(200.0, 0.002, 48_000, GATE_RATE);
            let output = render(&mut tape, &tone, 480);
            // The energy far from the tone, by a high-pass's eye: 8 kHz.
            magnitude_at(&output[24_000..], 8_000.0, GATE_RATE)
                + magnitude_at(&output[24_000..], 10_000.0, GATE_RATE)
        };
        let without = hiss_left(0.0);
        let with = hiss_left(1.0);
        assert!(
            with < without * 0.6,
            "the hiss went from {without:e} to {with:e}"
        );
    }

    /// `tape`'s third harmonic against its fundamental for a tone near
    /// `freq_hz` at `level_db`. ⚠ The tone is moved onto a whole number of
    /// cycles in the window measured, or a rectangular correlation leaks the
    /// fundamental into the third at about −60 dB and reads that as distortion.
    fn third_harmonic(tape: &mut Tape, freq_hz: f64, level_db: f64) -> f64 {
        const WINDOW: f64 = 16_384.0;
        let freq_hz = (freq_hz * WINDOW / GATE_RATE).round() * GATE_RATE / WINDOW;
        let input = sine(freq_hz, level::from_db(level_db), 32_768, GATE_RATE);
        let output = render(tape, &input, 480);
        let settled = &output[16_384..];
        magnitude_at(settled, freq_hz * 3.0, GATE_RATE) / magnitude_at(settled, freq_hz, GATE_RATE)
    }

    #[test]
    fn the_aged_oxide_is_duller_thicker_and_grainier() {
        // ⛔ The references' older stock: it loses treble, thickens the low
        // mids, and distorts more between 1 and 8 kHz.
        let mut fresh = tape_with(&STILL);
        let mut aged_settings = STILL.to_vec();
        aged_settings.push((tape::FORMULATION, 3.0));
        let mut aged = tape_with(&aged_settings);
        let tilt = |tape: &mut Tape, freq: f64| gain_db(tape, freq) - gain_db(tape, 1_000.0);
        assert!(tilt(&mut aged, 10_000.0) < tilt(&mut fresh, 10_000.0) - 1.5);
        assert!(tilt(&mut aged, 250.0) > tilt(&mut fresh, 250.0) + 0.8);
        let grain_aged = third_harmonic(&mut aged, 1_000.0, -12.0);
        let grain_fresh = third_harmonic(&mut fresh, 1_000.0, -12.0);
        assert!(
            grain_aged > grain_fresh * 1.5,
            "{grain_aged} against {grain_fresh}"
        );
    }

    #[test]
    fn bias_tilts_the_treble_and_too_little_distorts_the_quiet() {
        // ⛔ Over-biased is duller, under-biased brighter; and too little bias
        // drops the small signals off the bottom of the curve — crossover
        // distortion, the most at LOW level, which is how it is told apart.
        let top = |bias: f64| {
            let mut settings = STILL.to_vec();
            settings.push((tape::BIAS, bias));
            let mut tape = tape_with(&settings);
            gain_db(&mut tape, 10_000.0) - gain_db(&mut tape, 1_000.0)
        };
        let (under, nominal, over) = (top(0.0), top(0.5), top(1.0));
        assert!(
            under > nominal + 1.0 && over < nominal - 1.0,
            "{under} {nominal} {over}"
        );
        let quiet_distortion = |bias: f64| {
            let mut settings = STILL.to_vec();
            settings.push((tape::BIAS, bias));
            let mut tape = tape_with(&settings);
            third_harmonic(&mut tape, 500.0, -30.0)
        };
        assert!(
            quiet_distortion(0.0) > quiet_distortion(0.5) * 10.0,
            "under-bias: {} against {}",
            quiet_distortion(0.0),
            quiet_distortion(0.5)
        );
    }

    #[test]
    fn the_headroom_drives_the_circuits_apart_from_the_tape() {
        // ⛔ The electronics, driven on their own: with the tape OUT (Circuits
        // Only), a tone that the full 24 dB of headroom passes clean is
        // distorted at 0 dB — by the circuits, not by any tape.
        let distortion = |headroom: f64| {
            let mut settings = STILL.to_vec();
            settings.extend([(tape::PATH, 1.0), (tape::HEADROOM, headroom)]);
            let mut tape = tape_with(&settings);
            third_harmonic(&mut tape, 500.0, -3.0)
        };
        assert!(distortion(24.0) < 1e-5, "{}", distortion(24.0));
        // ⚠ 0.8 % measured: the top quarter of the wave is bent, and the rest
        // of what it makes is even (the valve's asymmetry), not counted here.
        assert!(distortion(0.0) > 0.005, "{}", distortion(0.0));
    }

    #[test]
    fn a_synced_echo_waits_its_division_at_the_tempo() {
        // ⛔ Synced, the echo's time is the division at the transport's tempo:
        // an eighth at 120 bpm is 250 ms, plus the machine's own latency so it
        // lands after the sound as the graph hears it; the right side adds the
        // offset.
        let tape = tape_with(&[(tape::ECHO_SYNC, 3.0), (tape::ECHO_OFFSET, 10.0)]);
        let context = Context {
            tempo_bpm: 120.0,
            ..Context::default()
        };
        let [left, right] = tape.echo_targets(&context);
        let latency = tape.latency();
        assert!((left - (0.25 * GATE_RATE + latency)).abs() < 1e-9);
        assert!((right - left - 0.010 * GATE_RATE).abs() < 1e-9);
    }

    #[test]
    fn the_readings_report_the_levels() {
        let mut tape = tape_with(&[(tape::HEADROOM, 0.0), (tape::INPUT, 12.0)]);
        let _ = render(&mut tape, &sine(500.0, 0.5, 4_800, GATE_RATE), 480);
        let mut out = [0.0_f32; READINGS];
        assert!(tape.readings(&mut out));
        assert!((out[reading::INPUT_DB] - level::to_db(0.5) as f32).abs() < 0.1);
        assert!(
            out[reading::CIRCUITS_DB] > 6.0,
            "{}",
            out[reading::CIRCUITS_DB]
        );
        assert!((out[reading::TRANSPORT] - 1.0).abs() < 1e-6);
    }
}
