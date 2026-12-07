// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Tube Saturator
// ─────────────────────────────────────────────────────────────────────────────
//
// ⛔⛔ **A two-stage valve channel** (TASK-641): an input stage driven by the Drive, a two-band
// tone stack, a second stage the Second Stage control drives (so turning it up adds saturation
// as well as level), then the device's tilt, output and mix — the order of the valve channel the
// reference models. A mic or a line input, each loading the input as its own source does; the
// circuit's hiss, calibrated, or none; and a single-stage setting, the smaller sibling.
//
// ⛔ **Calibrated**: full scale is +18 dBu ([`FULL_SCALE_DBU`]), the level the reference's own
// operating point is quoted at, so the hiss sits where it does on the hardware's own scale and
// the meter reads in its units.
//
// ⚠ **The valve leans even now** (it used to be a symmetric `tanh`, odd harmonics only at its
// default Bias): a triode's curve clips sooner on one side, and its second harmonic is the sound
// of one. With the second stage on by default, an old project sounds richer than it did — on
// purpose, the owner's answer of 2026-11-14, pinned by `the_valve_leans_even_at_its_defaults`.

use super::kernels::{Kernel, Law, Stage};
use super::{sag_pole, tube_saturator, DriveChannel, FACTORS};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS, READINGS};
use crate::devices::{Params, Smoothed};
use crate::filter::{Band, Coefficients, Svf};
use crate::level;
use crate::rng;
use crate::shaper::Curve;

/// ⛔ **The triode's curve**: `tanh`, the positive side driven nearly twice as hard as the
/// negative — the asymmetry that makes the second harmonic.
const TRIODE: Kernel = Kernel::asymmetric(Law::Curve(Curve::Tanh), 1.4, 0.75);

/// ⛔ **Full scale, in dBu** — the calibration the hiss and the meter are read against.
pub(super) const FULL_SCALE_DBU: f64 = 18.0;
/// The hiss at the highest settings on the mic input, in dBu — the reference's figure.
const HISS_DBU: f64 = -68.0;
/// How much more gain the mic input has than the line.
const MIC_GAIN_DB: f64 = 10.0;
/// The most drive.
const MOST_DRIVE_DB: f64 = 36.0;
/// ⛔ **The hiss at the input**, RMS dBFS: what the highest settings — all the drive and the mic
/// input's gain, the stages at their small-signal slope of one — lift to [`HISS_DBU`]. The line
/// input has the mic's ten decibels less, so it hisses ten decibels lower, as the reference does.
const HISS_INPUT_DB: f64 = HISS_DBU - FULL_SCALE_DBU - MOST_DRIVE_DB - MIC_GAIN_DB;
/// How long what has passed through keeps the hiss up, in seconds.
const ACTIVITY_FALL_S: f64 = 0.05;
/// ⛔ **Where the coupling between the stages rolls the top off**, in hertz: a valve stage's plate
/// load and the next grid's capacitance. ⚠ It is also what keeps the second stage from being
/// fed the first one's whole spray of harmonics, which at 8× let aliases through at −98 dB.
const COUPLING_HZ: f64 = 10_000.0;
/// Its Q.
const COUPLING_Q: f64 = 0.6;

/// ⛔ **The coupling's delay at low frequencies**, in samples at `rate`: a second-order
/// low-pass's group delay at DC, `1/(Q·ω₀)`. ⚠ About a sample and a quarter at 48 kHz, and it is
/// declared: an impulse through two stages peaks that much later than the oversampler alone.
fn coupling_delay(rate: f64) -> f64 {
    rate / (COUPLING_Q * core::f64::consts::TAU * COUPLING_HZ)
}

/// The whole delay, whole samples: the oversampler's round trip, and the coupling's with two
/// stages.
fn total_latency(oversampler: f64, two: bool, rate: f64) -> usize {
    let coupling = if two { coupling_delay(rate) } else { 0.0 };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let total = (oversampler + coupling).round().max(0.0) as usize;
    total
}

/// The controls `Wavelyne Tube Saturator` reads, once per block.
#[derive(Clone, Copy, Debug)]
struct TubeSaturatorSettings {
    /// Input gain into the first stage.
    drive: f64,
    /// Grid bias — more asymmetry.
    bias: f64,
    /// ⛔ The tone tilt's design — solved here, once a block, for both channels.
    tilt: Coefficients,
    /// How far the supply sags.
    sag_amount: f64,
    /// Which prepared oversampler.
    choice: usize,
    /// Dry/wet.
    mix: f64,
    /// ⛔ Auto Gain: the wet held at the dry's loudness.
    auto_gain: bool,
    /// The sag envelope's per-sample coefficient.
    sag_pole: f64,
    /// Whether the second stage is in.
    two: bool,
    /// The gain into it.
    level: f64,
    /// The mic input rather than the line.
    mic: bool,
    /// The hiss on.
    noise: bool,
    /// The tone stack's bass, designed at the rate it runs; `None` at zero.
    bass: Option<Coefficients>,
    /// Its treble.
    treble: Option<Coefficients>,
    /// ⛔ The coupling between the stages, designed at the rate it runs.
    coupling: Coefficients,
}

/// ⛔ **What one channel needs beyond the shared [`DriveChannel`]**: the two stages, the tone
/// stack, the mic input's loading, the hiss and the meter.
#[derive(Clone, Debug)]
pub(super) struct ValveChannel {
    /// The two stages.
    stages: [Stage; 2],
    /// The bias they were primed at.
    primed: f64,
    /// The tone stack: bass, treble.
    stack: [Svf; 2],
    /// The coupling between the stages.
    coupling: Svf,
    /// The mic input's loading: the transformer's low lift and softened top.
    mic: [Svf; 2],
    /// The hiss, seeded per channel so the two sides are not one noise up the middle.
    hiss: rng::Stream,
    /// Where it was seeded from.
    seed: u64,
    /// How much has passed through lately.
    activity: f64,
    /// Its fall per sample.
    fall: f64,
    /// ⛔ The power driving the first stage, VU-slow.
    pub(super) meter: f64,
    /// The loudest the output was this block.
    pub(super) peak: f64,
    /// ⛔ Auto Gain's match — the one `level::LevelMatch`, the Drive's and the Saturator's.
    matched: level::LevelMatch,
}

impl ValveChannel {
    /// One channel's state, its hiss seeded by `channel`.
    fn new(channel: usize, rate: f64) -> Self {
        let seed = channel as u64 + 1;
        Self {
            stages: [Stage::new(TRIODE); 2],
            primed: f64::NAN,
            stack: [Svf::default(); 2],
            coupling: Svf::default(),
            mic: [
                Svf::new(Band::low_shelf(110.0, 0.6, 2.0), rate),
                Svf::new(Band::high_shelf(9_000.0, 0.6, -2.0), rate),
            ],
            hiss: rng::stream(seed, "tube_saturator/hiss"),
            seed,
            activity: 0.0,
            fall: (-1.0 / (ACTIVITY_FALL_S * rate.max(1.0))).exp(),
            meter: 0.0,
            peak: 0.0,
            matched: level::LevelMatch::new(0.3, rate.max(1.0), (-60.0, 24.0)),
        }
    }

    /// Empty it, the hiss back where it was seeded.
    fn reset(&mut self) {
        for filter in self.stack.iter_mut().chain(self.mic.iter_mut()) {
            filter.reset();
        }
        self.coupling.reset();
        self.matched.reset();
        self.primed = f64::NAN;
        self.hiss = rng::stream(self.seed, "tube_saturator/hiss");
        self.activity = 0.0;
        self.meter = 0.0;
        self.peak = 0.0;
    }

    /// ⛔ **The circuit's hiss**, riding on what passes through: full once anything louder than
    /// −120 dBFS is there, gone in silence — a silent track never hisses.
    fn hiss(&mut self, input: f64) -> f64 {
        self.activity = crate::filter::flush_denormal(input.abs().max(self.activity * self.fall));
        if self.activity < 1e-9 {
            return 0.0;
        }
        let open = (self.activity / 1e-6).min(1.0);
        // ⚠ A uniform draw's RMS is its peak over √3.
        self.hiss.bipolar() * level::from_db(HISS_INPUT_DB) * 3.0_f64.sqrt() * open
    }
}

/// `Wavelyne Tube Saturator` — a two-stage valve channel.
pub(crate) struct TubeSaturator {
    /// Its controls.
    params: Params,
    /// One set of state per channel.
    pub(super) channels: [DriveChannel; CHANNELS],
    /// The valves' own state per channel.
    pub(super) valves: [ValveChannel; CHANNELS],
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

// `Wavelyne Tube Saturator`'s control indices, in panel order.
/// Drive into the first stage.
pub(super) const DRIVE: usize = 0;
/// Grid bias — the asymmetry.
pub(super) const BIAS: usize = 1;
/// Tone tilt, after the stages.
pub(super) const TONE_TILT: usize = 2;
/// Supply sag.
pub(super) const SAG: usize = 3;
/// Oversampling factor.
pub(super) const OVERSAMPLE: usize = 4;
/// Dry/wet.
pub(super) const MIX: usize = 5;
/// Output.
pub(super) const OUTPUT: usize = 6;
/// One stage or two.
pub(super) const STAGES: usize = 7;
/// The level into the second stage.
pub(super) const SECOND_STAGE: usize = 8;
/// Line or mic.
pub(super) const INPUT_TYPE: usize = 9;
/// The circuit's hiss.
pub(super) const CIRCUIT_NOISE: usize = 10;
/// The tone stack's bass.
pub(super) const BASS: usize = 11;
/// Its treble.
pub(super) const TREBLE: usize = 12;
/// ⛔ Auto Gain: the output held at the input's loudness (appended 2026-11-15).
pub(super) const AUTO_GAIN: usize = 13;

/// ⛔ **The stage as the mixer strip's Tube character runs it** (TASK-864): this device at its
/// defaults, driven as hard as the strip's Heat says. Drive runs from 0 to +24 dB with Auto Gain
/// on, so the knob adds valve and not level. ⚠ The Mix stays all the way in: the strip fades the
/// stage in and out against its own dry side (`StripFx::through_engine`).
pub(crate) fn strip_voicing(heat: f64) -> [(usize, f64); 2] {
    [(DRIVE, 24.0 * heat), (AUTO_GAIN, 1.0)]
}

/// ⛔ **The tone stack's bass at `db`**: a sloping shelf when it lifts, a broader one reaching
/// higher when it cuts — the reference's two curves.
fn bass_band(db: f64) -> Band {
    if db >= 0.0 {
        Band::low_shelf(100.0, 0.5, db)
    } else {
        Band::low_shelf(300.0, 0.4, db)
    }
}

/// The tone stack's treble at `db`.
fn treble_band(db: f64) -> Band {
    Band::high_shelf(3_000.0, 0.5, db)
}

impl TubeSaturator {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: core::array::from_fn(|_| DriveChannel::default()),
            valves: core::array::from_fn(|channel| ValveChannel::new(channel, 48_000.0)),
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// The controls, read once.
    fn settings(&self) -> TubeSaturatorSettings {
        let choice = self.params.index_at(tube_saturator::OVERSAMPLE);
        #[allow(clippy::cast_precision_loss)]
        let high = self.sample_rate * FACTORS.get(choice).copied().unwrap_or(1) as f64;
        let bass = self.params.get(BASS);
        let treble = self.params.get(TREBLE);
        TubeSaturatorSettings {
            drive: level::from_db(self.params.get(tube_saturator::DRIVE)),
            bias: self.params.get(tube_saturator::BIAS) * 0.5,
            tilt: Band::high_shelf(900.0, 0.5, self.params.get(tube_saturator::TONE_TILT))
                .coefficients(self.sample_rate),
            sag_amount: self.params.get(tube_saturator::SAG) / 100.0,
            choice,
            mix: self.params.get(tube_saturator::MIX) / 100.0,
            auto_gain: self.params.on(AUTO_GAIN),
            // ⚠ The 40 ms recovery constant the row names — ⛔ at the rate the
            // envelope RUNS, which is the oversampled one (SD24).
            sag_pole: sag_pole(0.040, self.sample_rate, choice),
            two: self.params.index_at(STAGES) == 1,
            level: level::from_db(self.params.get(SECOND_STAGE)),
            mic: self.params.index_at(INPUT_TYPE) == 1,
            noise: self.params.on(CIRCUIT_NOISE),
            bass: (bass != 0.0).then(|| bass_band(bass).coefficients(high)),
            treble: (treble != 0.0).then(|| treble_band(treble).coefficients(high)),
            coupling: Band::low_pass(COUPLING_HZ, COUPLING_Q).coefficients(high),
        }
    }
}

/// ⛔⛔ **One channel of `Wavelyne Tube Saturator`.** The audio thread: nothing allocated.
fn valve_channel(
    channel: &mut DriveChannel,
    valve: &mut ValveChannel,
    lane: &mut [f64],
    set: TubeSaturatorSettings,
    output: &mut Smoothed,
    rate: f64,
) {
    let latency = total_latency(channel.oversamplers.latency(set.choice), set.two, rate);
    let frames = channel.capture_dry(lane, latency);
    let lane = &mut lane[..frames];
    // ── The input: its type, its hiss, the meter ─────────────────────────────────────────────
    let mic_gain = level::from_db(MIC_GAIN_DB);
    let meter_pole = crate::filter::time_coefficient(0.3, rate);
    for sample in lane.iter_mut() {
        let mut x = *sample;
        if set.mic {
            x = valve.mic[0].process(x);
            x = valve.mic[1].process(x);
        }
        // ⚠ The hiss is the input stage's own: after the source has loaded the input, before the
        // mic input's extra gain, which lifts it ten decibels over the line's.
        if set.noise {
            x += valve.hiss(*sample);
        }
        if set.mic {
            x *= mic_gain;
        }
        let driving = (x * set.drive).powi(2);
        valve.meter =
            crate::filter::flush_denormal(meter_pole.mul_add(valve.meter - driving, driving));
        *sample = x;
    }
    // ── The stages, oversampled ──────────────────────────────────────────────────────────────
    #[allow(clippy::float_cmp)]
    if valve.primed != set.bias {
        for stage in &mut valve.stages {
            stage.prime(set.bias);
        }
        valve.primed = set.bias;
    }
    let rest = TRIODE.evaluate(set.bias);
    if let Some(bass) = set.bass {
        valve.stack[0].set_coefficients(bass);
    }
    if let Some(treble) = set.treble {
        valve.stack[1].set_coefficients(treble);
    }
    valve.coupling.set_coefficients(set.coupling);
    let [first, second] = &mut valve.stages;
    let [bass, treble] = &mut valve.stack;
    let coupling = &mut valve.coupling;
    let sag = &mut channel.sag;
    channel.oversamplers.run(set.choice, lane, |over| {
        for sample in over.iter_mut() {
            // ⛔ **Supply sag: the drive falls as the stage draws current.** That is what
            // makes a valve stage feel dynamic rather than merely distorted.
            *sag = set.sag_pole.mul_add(*sag - sample.abs(), sample.abs());
            let sagged = set.drive * (1.0 - set.sag_amount * *sag).clamp(0.2, 1.0);
            let mut y = first.process(sample.mul_add(sagged, set.bias)) - rest;
            if set.bass.is_some() {
                y = bass.process(y);
            }
            if set.treble.is_some() {
                y = treble.process(y);
            }
            if set.two {
                y = coupling.process(y);
                y = second.process(y.mul_add(set.level, set.bias)) - rest;
            }
            *sample = y;
        }
    });
    channel.block_dc(lane);
    // ── The tilt, the output, the mix ────────────────────────────────────────────────────────
    channel.filters[0].set_coefficients(set.tilt);
    let mut peak = valve.peak;
    for (sample, dry) in lane.iter_mut().zip(&channel.dry_scratch[..frames]) {
        // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
        let mut wet = channel.filters[0].process(*sample);
        if set.auto_gain {
            // ⚠ Matched before the Output trim, so Output still sets the level.
            wet *= valve.matched.gain(dry * dry, wet * wet);
        }
        let wet = wet * output.advance();
        *sample = set.mix.mul_add(wet - dry, *dry);
        peak = peak.max(sample.abs());
    }
    valve.peak = peak;
}

impl StockDevice for TubeSaturator {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        for (index, (channel, valve)) in self
            .channels
            .iter_mut()
            .zip(self.valves.iter_mut())
            .enumerate()
        {
            channel.prepare(&FACTORS, sample_rate, max_block.max(1), 12.0);
            channel.filters[0] = Svf::new(Band::high_shelf(900.0, 0.5, 0.0), sample_rate);
            *valve = ValveChannel::new(index, sample_rate);
        }
        self.output.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(tube_saturator::OUTPUT)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        let total = total_latency(
            self.channels[0]
                .oversamplers
                .latency(self.params.index_at(tube_saturator::OVERSAMPLE)),
            self.params.index_at(STAGES) == 1,
            self.sample_rate,
        );
        u32::try_from(total).unwrap_or(u32::MAX)
    }

    fn reset(&mut self) {
        for (channel, valve) in self.channels.iter_mut().zip(self.valves.iter_mut()) {
            channel.reset();
            valve.reset();
        }
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let set = self.settings();
        self.output
            .set(level::from_db(self.params.get(tube_saturator::OUTPUT)));
        // ⚠ One glide for both channels — see `Clipper::process`.
        let from = self.output;
        let rate = self.sample_rate;
        for valve in &mut self.valves {
            valve.peak = 0.0;
        }
        for ((lane, channel), valve) in block
            .lanes
            .iter_mut()
            .zip(self.channels.iter_mut())
            .zip(self.valves.iter_mut())
        {
            let mut output = from;
            valve_channel(channel, valve, lane, set, &mut output, rate);
            self.output = output;
        }
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        // ⛔ [0] the heat: the level driving the first stage, VU-slow, in dBu on the calibrated
        // scale; [1] the output's peak, dBFS.
        let driving = self
            .valves
            .iter()
            .fold(0.0_f64, |loudest, valve| loudest.max(valve.meter))
            .sqrt();
        let peak = self
            .valves
            .iter()
            .fold(0.0_f64, |loudest, valve| loudest.max(valve.peak));
        #[allow(clippy::cast_possible_truncation)]
        {
            out[0] = (level::to_db(driving).max(-120.0) + FULL_SCALE_DBU) as f32;
            out[1] = level::to_db(peak).max(-120.0) as f32;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{magnitude_at, render, sine, worst_alias_db, GATE_RATE};

    /// A Tube Saturator at the gate rate with `edits` made.
    fn tube_with(edits: &[(usize, f64)]) -> TubeSaturator {
        let spec = registry::find("tube_saturator").expect("in the roster");
        let mut device = TubeSaturator::new(spec);
        device.prepare(GATE_RATE, 512);
        for (index, value) in edits {
            device.set_param(*index, *value);
        }
        device.settle();
        device
    }

    /// The root-mean-square of `signal`, in decibels.
    fn rms_db(signal: &[f64]) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let mean = signal.iter().map(|s| s * s).sum::<f64>() / signal.len().max(1) as f64;
        level::to_db(mean.sqrt())
    }

    /// Harmonic `order` against the fundamental, in decibels.
    fn harmonic_db(signal: &[f64], hz: f64, order: f64) -> f64 {
        level::to_db(
            magnitude_at(signal, order * hz, GATE_RATE) / magnitude_at(signal, hz, GATE_RATE),
        )
    }

    /// Peak to peak.
    fn span(values: &mut dyn Iterator<Item = f64>) -> f64 {
        let (low, high) = values.fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
        high - low
    }

    #[test]
    fn the_new_controls_are_appended_after_the_old_seven() {
        let spec = registry::find("tube_saturator").expect("in the roster");
        for (index, id) in [
            (STAGES, "stages"),
            (SECOND_STAGE, "second_stage"),
            (INPUT_TYPE, "input_type"),
            (CIRCUIT_NOISE, "circuit_noise"),
            (BASS, "bass"),
            (TREBLE, "treble"),
        ] {
            assert_eq!(spec.params[index].id, id);
        }
        assert_eq!(spec.params[AUTO_GAIN].id, "auto_gain");
        assert_eq!(spec.params.len(), AUTO_GAIN + 1);
    }

    /// ⛔ **Auto Gain holds the output at the input's loudness** (2026-11-15: the factory library
    /// found the device has no level compensation, its presets' outputs ranging from −1 to −23 dB).
    /// One `level::LevelMatch`, the Drive's and the Saturator's. Off by default: an old project
    /// and every preset sound as they did.
    #[test]
    fn auto_gain_holds_the_output_at_the_inputs_loudness_across_the_drive() {
        let input = sine(220.0, 0.25, 4 * 48_000, GATE_RATE);
        let settled = 2 * 48_000;
        let wanted = rms_db(&input[settled..]);
        for drive in [-12.0, 0.0, 12.0, 24.0, 36.0] {
            let mut device = tube_with(&[(DRIVE, drive), (AUTO_GAIN, 1.0)]);
            let out = render(&mut device, &input, 480);
            let got = rms_db(&out[settled..]);
            assert!(
                (got - wanted).abs() <= 1.0,
                "drive {drive} dB: {got:.2} dB out against {wanted:.2} dB in"
            );
        }
        // ⚠ Off by default: an old project and every preset sound as they did.
        let spec = registry::find("tube_saturator").expect("in the roster");
        assert_eq!(spec.params[AUTO_GAIN].id, "auto_gain");
        assert!(spec.params[AUTO_GAIN].default.abs() < f64::EPSILON);
    }

    #[test]
    fn each_stage_is_its_curve() {
        // ⛔ TASK-641's *each curve against its formula*: one stage, then two, against the
        // triode's curve composed — `f(g·x + b) − f(b)`, the second stage at its level — peak to
        // peak through the DC blocker, sag off, at 1 kHz where nothing else colours it.
        let input = sine(1_000.0, 0.5, 48_000, GATE_RATE);
        for (stages, level_db) in [(0.0, 0.0), (1.0, 0.0), (1.0, 9.0)] {
            let mut device = tube_with(&[
                (STAGES, stages),
                (SECOND_STAGE, level_db),
                (SAG, 0.0),
                (DRIVE, 6.0),
                (BIAS, 0.2),
            ]);
            let out = render(&mut device, &input, 480);
            let (g, b, l) = (level::from_db(6.0), 0.1, level::from_db(level_db));
            let rest = TRIODE.evaluate(b);
            let formula = |x: f64| {
                let y = TRIODE.evaluate(g * x + b) - rest;
                if stages > 0.5 {
                    TRIODE.evaluate(l * y + b) - rest
                } else {
                    y
                }
            };
            let measured = span(&mut out[24_000..].iter().copied());
            let expected = span(&mut input[24_000..].iter().map(|x| formula(*x)));
            assert!(
                (measured / expected - 1.0).abs() < 0.03,
                "stages {stages}, level {level_db}: {measured:.4} against {expected:.4}"
            );
        }
    }

    #[test]
    fn the_valve_leans_even_at_its_defaults() {
        // ⛔ **An upgrade on purpose**: the triode clips sooner on one side, so at its defaults —
        // Bias at zero — it makes a second harmonic, which the symmetric curve it used to be
        // never did. The reference's spectrum of a full-scale 1 kHz sine: harmonics two to ten.
        let input = sine(1_000.0, 1.0, 48_000, GATE_RATE);
        let mut device = tube_with(&[]);
        let out = render(&mut device, &input, 480);
        let settled = &out[24_000..];
        for order in 2..=10 {
            let db = harmonic_db(settled, 1_000.0, f64::from(order));
            assert!(db > -100.0, "harmonic {order} sat at {db:.1} dB");
        }
        assert!(
            harmonic_db(settled, 1_000.0, 2.0) > -30.0,
            "the second is missing"
        );
    }

    #[test]
    fn the_second_stage_adds_saturation_as_well_as_level() {
        let input = sine(400.0, 0.3, 24_000, GATE_RATE);
        let run = |level_db: f64| {
            let mut device = tube_with(&[(SECOND_STAGE, level_db), (SAG, 0.0)]);
            let out = render(&mut device, &input, 480);
            let settled = &out[12_000..];
            (rms_db(settled), harmonic_db(settled, 400.0, 3.0))
        };
        let (quiet, clean) = run(-12.0);
        let (loud, rich) = run(18.0);
        assert!(loud > quiet + 6.0, "louder by {:.1} dB only", loud - quiet);
        assert!(
            rich > clean + 10.0,
            "the third went from {clean:.1} to {rich:.1} dB"
        );
        // ⛔ The single-stage setting takes the second stage out entirely.
        let mut one = tube_with(&[(STAGES, 0.0), (SECOND_STAGE, 18.0), (SAG, 0.0)]);
        let mut gone = tube_with(&[(STAGES, 0.0), (SECOND_STAGE, -12.0), (SAG, 0.0)]);
        let a = render(&mut one, &input, 480);
        let b = render(&mut gone, &input, 480);
        assert!(a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 1e-12));
    }

    #[test]
    fn the_mic_input_is_hotter_and_shaped_its_own_way() {
        let gain = |mic: f64, hz: f64| {
            let mut device = tube_with(&[(INPUT_TYPE, mic), (SAG, 0.0), (DRIVE, -12.0)]);
            let input = sine(hz, 0.001, 24_000, GATE_RATE);
            let out = render(&mut device, &input, 480);
            level::to_db(magnitude_at(&out[12_000..], hz, GATE_RATE) / 0.001)
        };
        let at_1k = gain(1.0, 1_000.0) - gain(0.0, 1_000.0);
        assert!(
            (at_1k - MIC_GAIN_DB).abs() < 1.0,
            "the mic is {at_1k:.1} dB hotter at 1 kHz"
        );
        let lows = (gain(1.0, 80.0) - gain(0.0, 80.0)) - at_1k;
        let top = (gain(1.0, 16_000.0) - gain(0.0, 16_000.0)) - at_1k;
        assert!(
            lows > 1.0 && top < -1.0,
            "the mic's own response: lows {lows:.1}, top {top:.1}"
        );
    }

    #[test]
    fn the_hiss_is_where_the_reference_puts_it_and_only_when_asked() {
        // ⛔ Calibrated: −68 dBu at the highest settings on the mic input — −86 dBFS at +18 dBu
        // full scale — ten decibels lower on the line, none at all switched off, and never out of
        // silence. Measured as the difference between a render with it and one without.
        let tone = sine(50.0, 1e-4, 48_000, GATE_RATE);
        let hiss = |mic: f64| {
            let edits = |noise: f64| {
                vec![
                    (INPUT_TYPE, mic),
                    (CIRCUIT_NOISE, noise),
                    (DRIVE, MOST_DRIVE_DB),
                    (SAG, 0.0),
                    (STAGES, 0.0),
                ]
            };
            let mut with = tube_with(&edits(1.0));
            let mut without = tube_with(&edits(0.0));
            let a = render(&mut with, &tone, 480);
            let b = render(&mut without, &tone, 480);
            let difference: Vec<f64> = a.iter().zip(&b).map(|(x, y)| x - y).collect();
            rms_db(&difference[24_000..])
        };
        let mic = hiss(1.0);
        let line = hiss(0.0);
        let expected = HISS_DBU - FULL_SCALE_DBU;
        assert!(
            (mic - expected).abs() < 2.0,
            "the mic hissed at {mic:.1} dBFS"
        );
        assert!(
            (line - (mic - MIC_GAIN_DB)).abs() < 1.0,
            "the line hissed at {line:.1} dBFS"
        );
        let mut device = tube_with(&[
            (CIRCUIT_NOISE, 1.0),
            (INPUT_TYPE, 1.0),
            (DRIVE, MOST_DRIVE_DB),
        ]);
        let silence = vec![0.0; 9_600];
        assert!(render(&mut device, &silence, 480).iter().all(|s| *s == 0.0));
    }

    #[test]
    fn the_tone_stack_lifts_and_cuts_between_the_stages() {
        let gain = |edits: &[(usize, f64)], hz: f64| {
            let mut all = vec![(DRIVE, -12.0), (SAG, 0.0)];
            all.extend_from_slice(edits);
            let mut device = tube_with(&all);
            let input = sine(hz, 0.001, 24_000, GATE_RATE);
            let out = render(&mut device, &input, 480);
            level::to_db(magnitude_at(&out[12_000..], hz, GATE_RATE))
        };
        let lift = gain(&[(BASS, 10.0)], 40.0) - gain(&[], 40.0);
        let cut = gain(&[(BASS, -10.0)], 40.0) - gain(&[], 40.0);
        let broad = gain(&[(BASS, -10.0)], 300.0) - gain(&[], 300.0);
        let sloped = gain(&[(BASS, 10.0)], 300.0) - gain(&[], 300.0);
        assert!(
            lift > 8.0 && cut < -8.0,
            "bass ±10 moved 40 Hz {lift:.1} / {cut:.1} dB"
        );
        assert!(
            broad.abs() > sloped.abs() + 1.0,
            "the cut is not the broader: {broad:.1} / {sloped:.1}"
        );
        let treble = gain(&[(TREBLE, 10.0)], 12_000.0) - gain(&[], 12_000.0);
        assert!(treble > 8.0, "treble +10 lifted 12 kHz {treble:.1} dB");
    }

    #[test]
    fn the_default_oversampling_keeps_aliases_under_ninety_decibels() {
        // ⛔⛔ **TASK-641's Verify**: a 3.1 kHz tone at −6 dBFS driven 6 dB into both stages at
        // the default oversampling (8×).
        let tone = 3_100.0;
        let input = sine(tone, 0.5, 49_152, GATE_RATE);
        for stages in [0.0, 1.0] {
            let mut device = tube_with(&[(STAGES, stages), (DRIVE, 6.0)]);
            let output = render(&mut device, &input, 480);
            let worst = worst_alias_db(&output[16_384..], tone);
            assert!(worst < -90.0, "stages {stages}: aliases at {worst:.1} dB");
        }
    }

    #[test]
    fn the_latency_declared_is_the_latency_measured_at_every_setting() {
        // ⛔ § 4 gate 2 at every oversampling factor, one stage and two: the second stage's
        // coupling delays what comes out, and it is declared with the oversampler's round trip.
        for choice in 0..3 {
            for stages in [0.0, 1.0] {
                let mut device = tube_with(&[
                    (OVERSAMPLE, f64::from(choice)),
                    (STAGES, stages),
                    (DRIVE, -12.0),
                ]);
                let declared = device.latency_samples() as usize;
                let measured = crate::testing::measure_latency(&mut device, 16_384)
                    .expect("an impulse came out");
                assert!(
                    measured.abs_diff(declared) <= 1,
                    "oversampling {choice}, stages {stages}: declared {declared}, measured {measured}"
                );
            }
        }
    }

    #[test]
    fn the_heat_meter_reads_in_dbu() {
        let input = sine(1_000.0, 0.5, 24_000, GATE_RATE);
        let mut device = tube_with(&[(DRIVE, 6.0)]);
        let _ = render(&mut device, &input, 480);
        let mut readings = [0.0_f32; READINGS];
        assert!(device.readings(&mut readings));
        // −9 dBFS RMS, driven 6 dB, on an +18 dBu scale: +15 dBu.
        assert!(
            (readings[0] - 15.0).abs() < 1.0,
            "the heat read {} dBu",
            readings[0]
        );
    }
}
