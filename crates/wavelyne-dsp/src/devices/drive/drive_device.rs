// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Drive
// ─────────────────────────────────────────────────────────────────────────────
//
// ⛔⛔ **Seven drive circuits in one chain** (TASK-641): the transistor pair the device always
// was, five circuits a producer reaches for when a track needs pushing (a valve tape-machine
// preamp, a transformer console channel, an early germanium channel, a triode stage and a
// pentode stage — described by what they do, never by whose they were) and a one-knob fatten
// that is a compressor at moderate settings and a heavy distortion at the top.
//
// ## The chain, in the reference's order
//
// low cut (with an optional resonant bump at its corner) → tone (a tilt, dark to bright) →
// drive, with an optional +20 dB boost → the circuit, oversampled and anti-aliased → high cut
// (6 dB/oct, or 30 dB/oct with Steep) → output (and auto gain, the wet held at the dry's loudness) → mix.
//
// ⚠ **The tone and the low cut sit BEFORE the drive** (they used to sit after it): they decide
// what distorts, which is the point of them. An old project with a Tilt or a Low Cut set sounds
// different — on purpose, the owner's answer of 2026-11-14, pinned by
// `the_low_cut_and_the_tone_shape_what_distorts`.

use super::kernels::{Kernel, Law, Stage};
use super::{drive_device, sag_pole, DriveChannel, FACTORS, FLAT_Q};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS, READINGS};
use crate::devices::{Params, Smoothed};
use crate::envelope::{Detection, Follower};
use crate::filter::{Band, Coefficients, OnePole, Shape, Svf};
use crate::level;
use crate::shaper::Curve;

/// ⛔ **The class-AB crossover discontinuity**, as one function.
///
/// ⚠ **It is written once because the resting point has to go through it
/// too.** The stage is what a transistor pair has and a valve does not: a dead
/// band around zero that gets proportionally *worse* at low level, so it is
/// audible on a fade rather than on a peak. `Wavelyne Drive` subtracts its own resting
/// output so silence in is silence out at every bias — and the resting output
/// is only right if it is computed by the same function the signal takes.
fn crossover_stage(signal: f64, amount: f64) -> f64 {
    if amount <= 0.0 {
        return signal;
    }
    let dead = 0.05 * amount;
    if signal.abs() < dead {
        signal * 0.25
    } else {
        signal - dead * signal.signum() * 0.75
    }
}

/// ⛔ **The dead band's antiderivative**, `F(0) = 0`: `x²/8` inside it, `x²/2 − ¾·d·|x| + ⅜·d²`
/// outside, the two meeting at `|x| = d`.
fn crossover_antiderivative(signal: f64, amount: f64) -> f64 {
    if amount <= 0.0 {
        return 0.5 * signal * signal;
    }
    let dead = 0.05 * amount;
    let magnitude = signal.abs();
    if magnitude < dead {
        0.125 * signal * signal
    } else {
        (0.5 * signal).mul_add(
            signal,
            (0.375 * dead).mul_add(dead, -0.75 * dead * magnitude),
        )
    }
}

/// ⛔ **The dead band, anti-aliased** (TASK-641, an upgrade on purpose): its corners are a kink
/// in the slope, and run point by point they sprayed partials past the oversampler — the old
/// circuit aliased at −79 dB. The shared first-order step over its antiderivative, as every
/// other curve here takes.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct DeadBand {
    /// The previous input.
    last_x: f64,
    /// Its antiderivative.
    last_f: f64,
    /// The width it was primed for.
    amount: f64,
}

impl DeadBand {
    /// Put the history where a constant `x` leaves it.
    fn prime(&mut self, x: f64, amount: f64) {
        self.last_x = x;
        self.last_f = crossover_antiderivative(x, amount);
        self.amount = amount;
    }

    /// One sample through.
    fn process(&mut self, x: f64, amount: f64) -> f64 {
        #[allow(clippy::float_cmp)]
        if amount != self.amount {
            self.prime(self.last_x, amount);
        }
        let f = crossover_antiderivative(x, amount);
        let out = crate::shaper::antiderivative_step(x, self.last_x, f, self.last_f, |mid| {
            crossover_stage(mid, amount)
        });
        self.last_x = x;
        self.last_f = f;
        out
    }
}

/// ⛔ **The forward knee of each diode, in volts.**
///
/// ⚠ These are the measured figures `Wavelyne Drive`'s realism gate asserts — germanium
/// at 0.28 V, silicon at 0.65 V — and they are what makes the selector a
/// material rather than a flavour name. `None` is the transistor pair alone.
const DIODE_KNEES: [Option<f64>; 4] = [Some(0.65), Some(0.28), Some(1.8), None];

/// ⛔ The Circuit selector's choices, in order — pinned to the registry's by a test.
#[cfg(test)]
pub(super) const CIRCUITS: [&str; 7] = [
    "Transistor Pair",
    "Valve Preamp",
    "Console Iron",
    "Germanium Channel",
    "Valve Warm",
    "Valve Edge",
    "Fatten",
];

/// The circuit the device always was.
const TRANSISTOR_PAIR: usize = 0;
/// The one-knob fatten.
const FATTEN: usize = 6;

/// How many decibels the Boost switch adds.
const BOOST_DB: f64 = 20.0;
/// The tone's pivot, in hertz.
const TONE_PIVOT: f64 = 1_200.0;
/// The low cut's Q with the bump in: a resonant corner a few decibels up.
const BUMP_Q: f64 = 1.6;
/// At and above this the high cut is out of the signal path.
const HIGH_CUT_OFF: f64 = 19_999.0;
/// ⛔ A fifth-order Butterworth's two pole pairs — Steep's 30 dB/oct, with the one pole.
const STEEP_QS: [f64; 2] = [0.618_033_988_749_895, 1.618_033_988_749_895];

/// ⛔ **One circuit, as data**: a kernel from the shared table, the gain it is driven with
/// (taken off again after, so every circuit starts at the same small-signal level), its own
/// offset (a valve's grid bias: even harmonics at any Bias), an optional second stage, and the
/// voicing round it, designed at the rate it runs.
#[derive(Clone, Copy, Debug)]
struct Circuit {
    /// The first stage's curve.
    first: Kernel,
    /// Its own offset.
    offset: f64,
    /// The gain into it, in decibels.
    gain_db: f64,
    /// The second stage, if any, and the gain into it in decibels.
    second: Option<(Kernel, f64)>,
    /// The low-pass between the stages, in hertz.
    interstage_hz: f64,
    /// How hard the level squashes the signal into the curve, `0 ..= 1`.
    squash: f64,
    /// The voicing before the curve.
    pre: [Option<Band>; 2],
    /// After it.
    post: [Option<Band>; 2],
}

/// A shelf or a bell, for the table.
const fn band(shape: Shape, freq_hz: f64, q: f64, gain_db: f64) -> Option<Band> {
    Some(Band {
        shape,
        freq_hz,
        q,
        gain_db,
    })
}

/// A circuit with no voicing.
const fn plain(first: Kernel, offset: f64, gain_db: f64) -> Circuit {
    Circuit {
        first,
        offset,
        gain_db,
        second: None,
        interstage_hz: 0.0,
        squash: 0.0,
        pre: [None, None],
        post: [None, None],
    }
}

/// ⛔⛔ **Every circuit, in the selector's order.** ⚠ Index 0 (the transistor pair) runs its own
/// code below and the table's row is never read; the fatten's row is its saturation stage.
const CIRCUIT_TABLE: [Circuit; 7] = [
    plain(Kernel::symmetric(Law::Curve(Curve::Cubic)), 0.0, 0.0),
    // A valve tape-machine preamp built for a lot of gain: the softest knee of the table (the
    // gentlest break-up of the five), a little valve compression, the top eased.
    Circuit {
        squash: 0.25,
        post: [band(Shape::HighShelf, 9_000.0, 0.7, -1.5), None],
        ..plain(Kernel::asymmetric(Law::Rational, 1.25, 0.85), 0.05, 6.0)
    },
    // A transformer-coupled console channel: the lows drive the iron, the iron keeps some of
    // them; an airy top. Iron is symmetric — odd harmonics.
    Circuit {
        pre: [band(Shape::LowShelf, 120.0, 0.7, 6.0), None],
        post: [
            band(Shape::LowShelf, 120.0, 0.7, -4.5),
            band(Shape::HighShelf, 12_000.0, 0.7, 1.5),
        ],
        ..plain(Kernel::symmetric(Law::Curve(Curve::Tanh)), 0.0, 0.0)
    },
    // An early germanium-transistor input channel: an exponential knee, focused mids into it,
    // solid lows and a softened top out of it.
    Circuit {
        pre: [band(Shape::Bell, 1_000.0, 0.7, 3.0), None],
        post: [
            band(Shape::LowShelf, 100.0, 0.7, 2.0),
            band(Shape::HighShelf, 8_000.0, 0.7, -2.0),
        ],
        ..plain(Kernel::asymmetric(Law::Exponential, 1.35, 0.85), 0.03, 3.0)
    },
    // A triode stage: strongly asymmetric with its grid bias — mostly even harmonics, warm.
    Circuit {
        post: [band(Shape::LowShelf, 150.0, 0.7, 1.0), None],
        ..plain(
            Kernel::asymmetric(Law::Curve(Curve::Tanh), 1.8, 0.6),
            0.12,
            0.0,
        )
    },
    // A pentode stage: symmetric and harder, a second stage after it — mostly odd harmonics,
    // edgier than the triode.
    Circuit {
        second: Some((Kernel::symmetric(Law::Curve(Curve::Tanh)), 6.0)),
        interstage_hz: 8_000.0,
        pre: [band(Shape::Bell, 2_500.0, 0.8, 2.0), None],
        ..plain(Kernel::symmetric(Law::Curve(Curve::Cubic)), 0.0, 3.0)
    },
    // The fatten's saturation, after its compressor.
    plain(Kernel::symmetric(Law::Curve(Curve::Tanh)), 0.0, 6.0),
];

/// ⛔ **The fatten's compressor**: where it starts, how hard it holds, how soft its knee.
const FATTEN_THRESHOLD_DB: f64 = -18.0;
/// Its ratio.
const FATTEN_RATIO: f64 = 3.0;
/// Its knee.
const FATTEN_KNEE_DB: f64 = 12.0;

/// The controls `Wavelyne Drive` reads, once per block.
#[derive(Clone, Copy, Debug)]
struct DriveSettings {
    /// Input gain, the boost in it.
    drive: f64,
    /// Asymmetry.
    bias: f64,
    /// The selected diode's forward knee, if any.
    knee: Option<f64>,
    /// How wide the dead band is.
    crossover: f64,
    /// How far the supply sags.
    sag_amount: f64,
    /// Which circuit.
    circuit: usize,
    /// ⛔ The tone's two shelves, once a block for both channels.
    tone: [Coefficients; 2],
    /// Whether the tone is in the path.
    toned: bool,
    /// ⛔ The low cut's design, likewise.
    low_cut: Coefficients,
    /// The high cut's corner, or `None` when it is out of the path.
    high_cut: Option<f64>,
    /// Whether it is steep.
    steep: bool,
    /// Which prepared oversampler.
    choice: usize,
    /// Dry/wet.
    mix: f64,
    /// The sag envelope's per-sample coefficient.
    sag_pole: f64,
}

/// ⛔ **What one channel needs beyond the shared [`DriveChannel`]** — the circuits' stages and
/// voicing, the chain's filters, the fatten's detector and the meter.
#[derive(Clone, Debug)]
pub(super) struct CircuitChannel {
    /// The circuit's stages.
    stages: [Stage; 2],
    /// The transistor pair's dead band.
    dead_band: DeadBand,
    /// The circuit's voicing before and after, and between the stages.
    voicing: [Svf; 5],
    /// The squash's envelope.
    squash: f64,
    /// The circuit and factor the voicing was designed for.
    configured: (usize, usize),
    /// The offset the stages were primed at.
    primed: f64,
    /// The low cut.
    low_cut: Svf,
    /// The tone's two shelves.
    tone: [Svf; 2],
    /// The high cut's one pole.
    high_pole: OnePole,
    /// Steep's two sections.
    high_sections: [Svf; 2],
    /// The high cut's corner and steepness as designed.
    high_designed: (f64, bool),
    /// The fatten's detector.
    detector: Follower,
    /// ⛔ The level hitting the drive stage, VU-slow, for the face's meter.
    pub(super) meter: f64,
    /// The loudest the output was this block.
    pub(super) peak: f64,
}

impl Default for CircuitChannel {
    fn default() -> Self {
        Self {
            stages: [Stage::default(); 2],
            dead_band: DeadBand::default(),
            voicing: [Svf::default(); 5],
            squash: 0.0,
            configured: (usize::MAX, usize::MAX),
            primed: f64::NAN,
            low_cut: Svf::default(),
            tone: [Svf::default(); 2],
            high_pole: OnePole::default(),
            high_sections: [Svf::default(); 2],
            high_designed: (f64::NAN, false),
            detector: Follower::new(Detection::Rms, 0.002, 0.080, 48_000.0),
            meter: 0.0,
            peak: 0.0,
        }
    }
}

impl CircuitChannel {
    /// Empty it.
    fn reset(&mut self) {
        for filter in self
            .voicing
            .iter_mut()
            .chain(self.tone.iter_mut())
            .chain(self.high_sections.iter_mut())
        {
            filter.reset();
        }
        self.low_cut.reset();
        self.dead_band = DeadBand::default();
        self.high_pole.reset();
        self.detector.reset();
        self.squash = 0.0;
        self.primed = f64::NAN;
        self.meter = 0.0;
        self.peak = 0.0;
    }

    /// ⛔ The circuit's voicing designed at the rate it runs — only when the circuit or the
    /// factor moved. ⚠ Its state is emptied with it: a filter's history under another design
    /// is a click.
    fn configure(&mut self, circuit: usize, choice: usize, rate: f64) {
        if self.configured == (circuit, choice) {
            return;
        }
        let row = CIRCUIT_TABLE[circuit.min(CIRCUIT_TABLE.len() - 1)];
        #[allow(clippy::cast_precision_loss)]
        let high = rate * FACTORS.get(choice).copied().unwrap_or(1) as f64;
        let design = |band: Option<Band>| {
            band.map_or_else(Coefficients::default, |band| band.coefficients(high))
        };
        let inter = (row.interstage_hz > 0.0).then(|| Band::low_pass(row.interstage_hz, FLAT_Q));
        let designs = [
            design(row.pre[0]),
            design(row.pre[1]),
            design(row.post[0]),
            design(row.post[1]),
            design(inter),
        ];
        for (filter, coefficients) in self.voicing.iter_mut().zip(designs) {
            filter.set_coefficients(coefficients);
            filter.reset();
        }
        self.stages[0].set_kernel(row.first);
        if let Some((kernel, _)) = row.second {
            self.stages[1].set_kernel(kernel);
        }
        self.primed = f64::NAN;
        self.configured = (circuit, choice);
    }

    /// ⛔ The high cut for `corner` and `steep`, designed only when either moved.
    fn design_high_cut(&mut self, corner: f64, steep: bool, rate: f64) {
        #[allow(clippy::float_cmp)]
        if self.high_designed == (corner, steep) {
            return;
        }
        self.high_pole.set_frequency(corner, rate);
        for (section, q) in self.high_sections.iter_mut().zip(STEEP_QS) {
            section.set(Band::low_pass(corner, q), rate);
        }
        self.high_designed = (corner, steep);
    }
}

/// `Wavelyne Drive` — seven drive circuits in the chain of a studio drive.
pub(crate) struct Drive {
    /// Its controls.
    params: Params,
    /// One set of state per channel.
    pub(super) channels: [DriveChannel; CHANNELS],
    /// The circuits' state per channel.
    pub(super) circuits: [CircuitChannel; CHANNELS],
    /// Output, smoothed.
    output: Smoothed,
    /// ⛔ Auto Gain: the wet held at the dry's loudness — the one `level::LevelMatch`.
    matched: level::LevelMatch,
    /// The rate it was prepared at.
    sample_rate: f64,
}

// `Wavelyne Drive`'s control indices, in panel order.
/// Drive.
pub(super) const DRIVE: usize = 0;
/// Asymmetry.
pub(super) const BIAS: usize = 1;
/// Which diode (the transistor pair's).
pub(super) const DIODE: usize = 2;
/// The class-AB crossover discontinuity (the transistor pair's).
pub(super) const CROSSOVER: usize = 3;
/// Supply sag.
pub(super) const SAG: usize = 4;
/// ⛔ The tone: a tilt before the drive, dark to bright.
pub(super) const TILT: usize = 5;
/// Low cut, before the drive.
pub(super) const LOW_CUT: usize = 6;
/// Oversampling factor.
pub(super) const OVERSAMPLE: usize = 7;
/// Dry/wet.
pub(super) const MIX: usize = 8;
/// Output.
pub(super) const OUTPUT: usize = 9;
/// Which circuit.
pub(super) const CIRCUIT: usize = 10;
/// Twenty decibels more drive.
pub(super) const BOOST: usize = 11;
/// A resonant bump at the low cut's corner.
pub(super) const LOW_BUMP: usize = 12;
/// High cut, after the drive.
pub(super) const HIGH_CUT: usize = 13;
/// 30 dB/oct rather than 6.
pub(super) const STEEP: usize = 14;
/// The wet held at the dry's loudness, whatever the drive.
pub(super) const AUTO_GAIN: usize = 15;

impl Drive {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: core::array::from_fn(|_| DriveChannel::default()),
            circuits: core::array::from_fn(|_| CircuitChannel::default()),
            output: Smoothed::glide(1.0),
            matched: level::LevelMatch::default(),
            sample_rate: 48_000.0,
        }
    }

    /// The forward knee currently selected, in volts. `None` for no diode.
    pub(crate) fn diode_knee(&self) -> Option<f64> {
        DIODE_KNEES
            .get(self.params.index_at(drive_device::DIODE))
            .copied()
            .flatten()
    }

    /// The drive, in decibels, the boost in it.
    fn drive_db(&self) -> f64 {
        let boost = if self.params.on(BOOST) { BOOST_DB } else { 0.0 };
        self.params.get(DRIVE) + boost
    }

    /// ⛔ **What the output is multiplied by**: the Output control. ⚠ Auto Gain is not in it any
    /// more: it was the drive taken back off, right for a quiet signal and over-correcting one
    /// the circuit squashes (a factory preset needed +3.7 dB to sit at its matched level). It is
    /// [`Self::matched`] now, the wet measured against the dry.
    fn output_gain(&self) -> f64 {
        level::from_db(self.params.get(OUTPUT))
    }

    /// The controls, read once.
    fn settings(&self) -> DriveSettings {
        let rate = self.sample_rate;
        let tilt = self.params.get(TILT);
        let corner = self.params.get(HIGH_CUT);
        let bump = self.params.on(LOW_BUMP);
        DriveSettings {
            drive: level::from_db(self.drive_db()),
            bias: self.params.get(drive_device::BIAS) * 0.4,
            knee: self.diode_knee(),
            crossover: self.params.get(drive_device::CROSSOVER) / 100.0,
            sag_amount: self.params.get(drive_device::SAG) / 100.0,
            circuit: self.params.index_at(CIRCUIT).min(CIRCUIT_TABLE.len() - 1),
            tone: [
                Band::low_shelf(TONE_PIVOT, 0.5, -0.5 * tilt).coefficients(rate),
                Band::high_shelf(TONE_PIVOT, 0.5, 0.5 * tilt).coefficients(rate),
            ],
            toned: tilt != 0.0,
            low_cut: Band::high_pass(self.params.get(LOW_CUT), if bump { BUMP_Q } else { FLAT_Q })
                .coefficients(rate),
            high_cut: (corner < HIGH_CUT_OFF).then(|| corner.min(0.45 * rate)),
            steep: self.params.on(STEEP),
            choice: self.params.index_at(drive_device::OVERSAMPLE),
            mix: self.params.get(drive_device::MIX) / 100.0,
            // ⛔ At the rate the envelope runs (SD24) — see `sag_pole`.
            sag_pole: sag_pole(0.030, rate, self.params.index_at(drive_device::OVERSAMPLE)),
        }
    }
}

/// ⛔⛔ **One channel of `Wavelyne Drive`, to its wet** — the output and the mix are both
/// channels' at once ([`Drive::process`]), so Auto Gain hears the pair. The audio thread: nothing
/// allocated. Answers how many frames it ran (the dry, delayed, is in `channel.dry_scratch`).
fn drive_channel(
    channel: &mut DriveChannel,
    state: &mut CircuitChannel,
    lane: &mut [f64],
    set: DriveSettings,
    rate: f64,
) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let latency = channel.oversamplers.latency(set.choice).round() as usize;
    let frames = channel.capture_dry(lane, latency);
    let lane = &mut lane[..frames];
    // ── Before the drive: the low cut, the tone, the meter ─────────────────────────────────────
    state.low_cut.set_coefficients(set.low_cut);
    for (filter, design) in state.tone.iter_mut().zip(set.tone) {
        filter.set_coefficients(design);
    }
    let meter_pole = crate::filter::time_coefficient(0.3, rate);
    for sample in lane.iter_mut() {
        let mut x = state.low_cut.process(*sample);
        if set.toned {
            x = state.tone[0].process(x);
            x = state.tone[1].process(x);
        }
        let hitting = (x * set.drive).powi(2);
        state.meter =
            crate::filter::flush_denormal(meter_pole.mul_add(state.meter - hitting, hitting));
        *sample = x;
    }
    if set.circuit == TRANSISTOR_PAIR {
        transistor_pair(channel, &mut state.dead_band, lane, set);
    } else {
        circuit(channel, state, lane, set, rate);
    }
    channel.block_dc(lane);
    // ── After: the high cut, the output, the mix ─────────────────────────────────────────────
    if let Some(corner) = set.high_cut {
        state.design_high_cut(corner, set.steep, rate);
        for sample in lane.iter_mut() {
            let mut y = state.high_pole.process(*sample);
            if set.steep {
                y = state.high_sections[0].process(y);
                y = state.high_sections[1].process(y);
            }
            *sample = y;
        }
    }
    frames
}

/// ⛔ **The transistor pair** — the device as it always was: supply sag, the class-AB dead band
/// and the shunt diodes at the material's own knee.
fn transistor_pair(
    channel: &mut DriveChannel,
    dead_band: &mut DeadBand,
    lane: &mut [f64],
    set: DriveSettings,
) {
    channel.shapers[0].set_curve(Curve::Cubic);
    // ⚠ **The crossover stage moves the resting point**, so what the diode
    // sees at rest is the biased signal AFTER it — not the bias. Priming at
    // the bias itself left `Wavelyne Drive` clicking out of silence whenever both
    // controls were up, and it was the only device in the batch that did.
    let resting_in = crossover_stage(set.bias, set.crossover);
    let resting = resting_in / set.knee.unwrap_or(1.0);
    let key = (resting, set.crossover, 0, set.bias);
    if key != channel.primed_at {
        channel.shapers[0].prime(resting);
        dead_band.prime(set.bias, set.crossover);
        channel.primed_at = key;
    }
    let resting_out = set.knee.map_or(resting_in, |volts| {
        Curve::Cubic.evaluate(resting_in / volts) * volts
    });
    let shaper = &mut channel.shapers[0];
    let sag = &mut channel.sag;
    channel.oversamplers.run(set.choice, lane, |over| {
        for sample in over.iter_mut() {
            *sag = set.sag_pole.mul_add(*sag - sample.abs(), sample.abs());
            let sagged = set.drive * (1.0 - set.sag_amount * *sag).clamp(0.2, 1.0);
            let mut signal = dead_band.process(sample.mul_add(sagged, set.bias), set.crossover);
            // ⚠ The shunt diodes: a knee at the material's own forward
            // voltage, above which the signal is held.
            if let Some(volts) = set.knee {
                signal = shaper.process(signal / volts) * volts;
            }
            *sample = signal - resting_out;
        }
    });
}

/// ⛔⛔ **Every other circuit**: the table's row, oversampled — sag, the voicing, the squash, one
/// or two anti-aliased stages with their resting value taken off, the voicing after, the
/// circuit's own gains taken back off. The fatten puts its compressor in front, at the base
/// rate.
fn circuit(
    channel: &mut DriveChannel,
    state: &mut CircuitChannel,
    lane: &mut [f64],
    set: DriveSettings,
    rate: f64,
) {
    state.configure(set.circuit, set.choice, rate);
    let row = CIRCUIT_TABLE[set.circuit];
    let offset = set.bias + row.offset;
    #[allow(clippy::float_cmp)]
    if state.primed != offset {
        state.stages[0].prime(offset);
        state.stages[1].prime(0.0);
        state.primed = offset;
    }
    let rest = row.first.evaluate(offset);
    let gain = level::from_db(row.gain_db);
    let (second, second_gain) = row.second.map_or((None, 1.0), |(kernel, db)| {
        (Some(kernel), level::from_db(db))
    });
    let undo = 1.0 / (gain * second_gain);
    // ── The fatten: the drive and a compressor at the base rate ───────────────────────────────
    let drive = if set.circuit == FATTEN {
        for sample in lane.iter_mut() {
            let x = *sample * set.drive;
            let level_db = level::to_db(state.detector.process(x));
            let reduction = crate::devices::dynamics::gain_reduction_db(
                level_db,
                FATTEN_THRESHOLD_DB,
                FATTEN_RATIO,
                FATTEN_KNEE_DB,
            );
            *sample = x * level::from_db(reduction);
        }
        1.0
    } else {
        set.drive
    };
    // ⛔ The squash's pole at the rate it runs.
    #[allow(clippy::cast_precision_loss)]
    let factor = FACTORS.get(set.choice).copied().unwrap_or(1) as f64;
    let squash_pole = (-1.0 / (0.020 * rate * factor)).exp();
    let [pre_a, pre_b, post_a, post_b, inter] = &mut state.voicing;
    let [first, later] = &mut state.stages;
    let squash = &mut state.squash;
    let sag = &mut channel.sag;
    channel.oversamplers.run(set.choice, lane, |over| {
        for sample in over.iter_mut() {
            *sag = set.sag_pole.mul_add(*sag - sample.abs(), sample.abs());
            let sagged = drive * (1.0 - set.sag_amount * *sag).clamp(0.2, 1.0);
            let mut x = *sample * sagged * gain;
            if row.pre[0].is_some() {
                x = pre_a.process(x);
            }
            if row.pre[1].is_some() {
                x = pre_b.process(x);
            }
            if row.squash > 0.0 {
                *squash = squash_pole.mul_add(*squash - x.abs(), x.abs());
                x /= row.squash.mul_add(*squash, 1.0);
            }
            let mut y = first.process(x + offset) - rest;
            if second.is_some() {
                y = inter.process(y);
                y = later.process(y * second_gain);
            }
            if row.post[0].is_some() {
                y = post_a.process(y);
            }
            if row.post[1].is_some() {
                y = post_b.process(y);
            }
            *sample = y * undo;
        }
    });
}

impl StockDevice for Drive {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        for (channel, state) in self.channels.iter_mut().zip(self.circuits.iter_mut()) {
            channel.prepare(&FACTORS, sample_rate, max_block.max(1), 5.0);
            *state = CircuitChannel {
                detector: Follower::new(Detection::Rms, 0.002, 0.080, sample_rate),
                ..CircuitChannel::default()
            };
        }
        self.output.prepare(sample_rate);
        // ⚠ The Saturator's match: 0.3 s, but with the room a drive of 56 dB needs below.
        self.matched = level::LevelMatch::new(0.3, sample_rate, (-60.0, 24.0));
        self.settle();
    }

    fn settle(&mut self) {
        self.output.jump(self.output_gain());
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
            .latency(self.params.index_at(drive_device::OVERSAMPLE))
            .round() as u32;
        latency
    }

    fn reset(&mut self) {
        for (channel, state) in self.channels.iter_mut().zip(self.circuits.iter_mut()) {
            channel.reset();
            state.reset();
        }
        self.matched.reset();
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let set = self.settings();
        self.output.set(self.output_gain());
        let rate = self.sample_rate;
        let mut frames = usize::MAX;
        for ((lane, channel), state) in block
            .lanes
            .iter_mut()
            .zip(self.channels.iter_mut())
            .zip(self.circuits.iter_mut())
        {
            frames = frames.min(drive_channel(channel, state, lane, set, rate));
        }
        // ── The output, Auto Gain and the mix, both channels a frame at a time ──────────────────
        let auto = self.params.on(AUTO_GAIN);
        let [left, right] = &mut block.lanes;
        let [dry_left, dry_right] = [&self.channels[0].dry_scratch, &self.channels[1].dry_scratch];
        let mut peaks = [0.0_f64; CHANNELS];
        for index in 0..frames.min(left.len()).min(right.len()) {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16). One glide for both channels.
            let mut gain = self.output.advance();
            let (dry, wet) = (
                [dry_left[index], dry_right[index]],
                [left[index], right[index]],
            );
            if auto {
                gain *= self.matched.gain(
                    0.5 * dry[0].mul_add(dry[0], dry[1] * dry[1]),
                    0.5 * wet[0].mul_add(wet[0], wet[1] * wet[1]),
                );
            }
            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let out = set
                    .mix
                    .mul_add(wet[channel] * gain - dry[channel], dry[channel]);
                lane[index] = out;
                peaks[channel] = peaks[channel].max(out.abs());
            }
        }
        for (state, peak) in self.circuits.iter_mut().zip(peaks) {
            state.peak = peak;
        }
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        // ⛔ [0] the level hitting the drive stage, VU-slow (it does not meter the output);
        // [1] the clip lamp — the output went over full scale this block; [2] the output's peak.
        let hitting = self
            .circuits
            .iter()
            .fold(0.0_f64, |loudest, state| loudest.max(state.meter))
            .sqrt();
        let peak = self
            .circuits
            .iter()
            .fold(0.0_f64, |loudest, state| loudest.max(state.peak));
        #[allow(clippy::cast_possible_truncation)]
        {
            out[0] = level::to_db(hitting).max(-120.0) as f32;
            out[1] = if peak > 1.0 { 1.0 } else { 0.0 };
            out[2] = level::to_db(peak).max(-120.0) as f32;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{magnitude_at, render, sine, worst_alias_db, GATE_RATE};

    /// A Drive at the gate rate with `edits` made.
    fn drive_with(edits: &[(usize, f64)]) -> Drive {
        let spec = registry::find("drive").expect("in the roster");
        let mut device = Drive::new(spec);
        device.prepare(GATE_RATE, 512);
        for (index, value) in edits {
            device.set_param(*index, *value);
        }
        device.settle();
        device
    }

    /// A harmonic against the fundamental, in decibels.
    fn harmonic_db(signal: &[f64], hz: f64, order: f64) -> f64 {
        level::to_db(
            magnitude_at(signal, order * hz, GATE_RATE) / magnitude_at(signal, hz, GATE_RATE),
        )
    }

    #[test]
    fn the_circuits_are_the_registrys_and_appended_after_the_old_ten() {
        let spec = registry::find("drive").expect("in the roster");
        assert_eq!(spec.params[CIRCUIT].choices, &CIRCUITS);
        for (index, id) in [
            (CIRCUIT, "circuit"),
            (BOOST, "boost"),
            (LOW_BUMP, "low_bump"),
            (HIGH_CUT, "high_cut"),
            (STEEP, "steep"),
            (AUTO_GAIN, "auto_gain"),
        ] {
            assert_eq!(spec.params[index].id, id);
        }
        // ⛔ The default is the circuit the device always was.
        assert!(spec.params[CIRCUIT].default.abs() < f64::EPSILON);
    }

    #[test]
    fn the_diode_knees_are_the_materials_the_row_names() {
        // ⛔ `Wavelyne Drive`'s realism gate: germanium at 0.28 V, silicon at 0.65 V. The
        // selector is a material rather than a flavour name.
        let mut device = drive_with(&[]);
        device.set_param(drive_device::DIODE, 0.0);
        assert!((device.diode_knee().expect("silicon") - 0.65).abs() < 0.02);
        device.set_param(drive_device::DIODE, 1.0);
        assert!((device.diode_knee().expect("germanium") - 0.28).abs() < 0.02);
        device.set_param(drive_device::DIODE, 3.0);
        assert!(device.diode_knee().is_none());
    }

    /// `n` as a control value.
    fn at(n: usize) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let value = n as f64;
        value
    }

    /// The transistor pair with its dead band, sag and drive out: a wire, for the filters.
    const LINEAR: [(usize, f64); 4] = [(CIRCUIT, 0.0), (CROSSOVER, 0.0), (DRIVE, 0.0), (SAG, 0.0)];

    /// Peak to peak.
    fn span(values: &mut dyn Iterator<Item = f64>) -> f64 {
        let (low, high) = values.fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
        high - low
    }

    #[test]
    fn each_circuit_is_its_curve() {
        // ⛔ TASK-641's *each curve against its formula*: a 1 kHz tone, where every circuit's
        // voicing is flat but for the gain it is known to have there, comes out as the circuit's
        // curve — `(f(g·x + b) − f(b)) / G` through one or two stages, the squash's steady
        // level in it — peak to peak through the DC blocker, sag off.
        let rate = GATE_RATE * 8.0;
        let input = sine(1_000.0, 0.4, 48_000, GATE_RATE);
        let settled = 24_000;
        // The transistor pair: the dead band, then the silicon diode's knee.
        let mut device = drive_with(&[(SAG, 0.0), (DRIVE, 6.0)]);
        let out = render(&mut device, &input, 480);
        let (d, crossover) = (level::from_db(6.0), 0.2);
        let pair = |x: f64| Curve::Cubic.evaluate(crossover_stage(x * d, crossover) / 0.65) * 0.65;
        let measured = span(&mut out[settled..].iter().copied());
        let expected = span(&mut input[settled..].iter().map(|x| pair(*x)));
        assert!(
            (measured / expected - 1.0).abs() < 0.03,
            "the pair: {measured:.4} against {expected:.4}"
        );
        for (index, row) in CIRCUIT_TABLE.iter().enumerate().take(FATTEN).skip(1) {
            let mut device = drive_with(&[(CIRCUIT, at(index)), (SAG, 0.0), (DRIVE, 6.0)]);
            let out = render(&mut device, &input, 480);
            let pre: f64 = row
                .pre
                .iter()
                .flatten()
                .map(|band| level::from_db(band.coefficients(rate).magnitude_db_at(1_000.0, rate)))
                .product();
            let g = level::from_db(6.0 + row.gain_db) * pre;
            // ⚠ The squash's envelope settles at the driven signal's mean magnitude.
            let squash = 1.0 + row.squash * g * 0.4 * core::f64::consts::FRAC_2_PI;
            let formula = |x: f64| {
                let mut y = row.first.evaluate(g * x / squash + row.offset)
                    - row.first.evaluate(row.offset);
                let mut undo = level::from_db(row.gain_db);
                if let Some((kernel, db)) = row.second {
                    y = kernel.evaluate(y * level::from_db(db));
                    undo *= level::from_db(db);
                }
                let post: f64 = row
                    .post
                    .iter()
                    .flatten()
                    .map(|band| {
                        level::from_db(band.coefficients(rate).magnitude_db_at(1_000.0, rate))
                    })
                    .product();
                y * post / undo
            };
            let measured = span(&mut out[settled..].iter().copied());
            let expected = span(&mut input[settled..].iter().map(|x| formula(*x)));
            assert!(
                (measured / expected - 1.0).abs() < 0.05,
                "{}: {measured:.4} against {expected:.4}",
                CIRCUITS[index]
            );
        }
    }

    #[test]
    fn the_triode_leans_even_and_the_pentode_leans_odd() {
        // ⛔ The register's circuits four and five, measured: the triode mostly even harmonics,
        // the pentode mostly odd.
        let input = sine(200.0, 0.5, 48_000, GATE_RATE);
        let ratio = |circuit: f64| {
            let mut device = drive_with(&[(CIRCUIT, circuit), (DRIVE, 0.0), (SAG, 0.0)]);
            let out = render(&mut device, &input, 480);
            let settled = &out[24_000..];
            harmonic_db(settled, 200.0, 2.0) - harmonic_db(settled, 200.0, 3.0)
        };
        assert!(
            ratio(4.0) > 6.0,
            "the triode's second sat {:.1} dB over its third",
            ratio(4.0)
        );
        assert!(
            ratio(5.0) < -20.0,
            "the pentode's second sat {:.1} dB over its third",
            ratio(5.0)
        );
    }

    #[test]
    fn every_circuit_breaks_up_its_own_way_and_the_boost_adds_twenty_decibels() {
        // ⛔ Seven circuits, seven answers: no two make the same harmonics of the same tone, and
        // the boost drives each one twenty decibels harder.
        let input = sine(150.0, 0.2, 24_000, GATE_RATE);
        let signature = |circuit: f64, boost: f64| {
            let mut device = drive_with(&[(CIRCUIT, circuit), (DRIVE, 6.0), (BOOST, boost)]);
            let out = render(&mut device, &input, 480);
            let settled = &out[12_000..];
            [2.0, 3.0, 4.0, 5.0].map(|order| harmonic_db(settled, 150.0, order))
        };
        let all: Vec<[f64; 4]> = (0..7).map(|c| signature(at(c), 0.0)).collect();
        for (a, first) in all.iter().enumerate() {
            for (b, second) in all.iter().enumerate().skip(a + 1) {
                let apart = first
                    .iter()
                    .zip(second)
                    .fold(0.0_f64, |w, (x, y)| w.max((x - y).abs()));
                assert!(
                    apart > 1.0,
                    "{} and {} sound the same",
                    CIRCUITS[a],
                    CIRCUITS[b]
                );
            }
        }
        for (circuit, plain) in all.iter().enumerate() {
            let boosted = signature(at(circuit), 1.0);
            assert!(
                boosted[1] > plain[1] + 3.0 || boosted[0] > plain[0] + 3.0,
                "{}: the boost added nothing",
                CIRCUITS[circuit]
            );
        }
    }

    #[test]
    fn the_low_cut_and_the_tone_shape_what_distorts() {
        // ⛔ **Moved before the drive on purpose** (the owner's answer of 2026-11-14): a 100 Hz
        // tone under a 400 Hz low cut no longer reaches the drive, so it makes no harmonics — and
        // a dark tone drives a 3 kHz tone less hard than a bright one.
        let input = sine(100.0, 0.5, 24_000, GATE_RATE);
        let mut device = drive_with(&[(CIRCUIT, 2.0), (DRIVE, 18.0), (LOW_CUT, 400.0)]);
        let out = render(&mut device, &input, 480);
        let cut = harmonic_db(&out[12_000..], 100.0, 3.0);
        let mut device = drive_with(&[(CIRCUIT, 2.0), (DRIVE, 18.0)]);
        let out = render(&mut device, &input, 480);
        let open = harmonic_db(&out[12_000..], 100.0, 3.0);
        // ⚠ Measured against the tone that remains: before the drive, the cut takes the tone
        // down and its harmonics with it, far more than the tone itself.
        assert!(
            open - cut > 10.0,
            "the low cut left the harmonics: {cut:.1} against {open:.1}"
        );
        let high = sine(3_000.0, 0.3, 24_000, GATE_RATE);
        let third = |tilt: f64| {
            let mut device = drive_with(&[(CIRCUIT, 2.0), (DRIVE, 12.0), (TILT, tilt)]);
            let out = render(&mut device, &high, 480);
            level::to_db(magnitude_at(&out[12_000..], 9_000.0, GATE_RATE))
        };
        assert!(
            third(12.0) > third(-12.0) + 10.0,
            "bright {:.1}, dark {:.1}",
            third(12.0),
            third(-12.0)
        );
    }

    #[test]
    fn the_low_bump_lifts_the_low_cuts_corner() {
        let gain = |bump: f64, hz: f64| {
            let mut edits = LINEAR.to_vec();
            edits.extend([(LOW_CUT, 100.0), (LOW_BUMP, bump)]);
            let mut device = drive_with(&edits);
            let input = sine(hz, 0.01, 48_000, GATE_RATE);
            let out = render(&mut device, &input, 480);
            level::to_db(magnitude_at(&out[24_000..], hz, GATE_RATE))
        };
        let lift = gain(1.0, 100.0) - gain(0.0, 100.0);
        assert!(lift > 3.0, "the bump lifted the corner {lift:.1} dB");
        assert!((gain(1.0, 2_000.0) - gain(0.0, 2_000.0)).abs() < 0.2);
    }

    #[test]
    fn the_high_cut_falls_at_six_or_at_thirty_decibels_an_octave() {
        let gain = |steep: f64, hz: f64| {
            let mut edits = LINEAR.to_vec();
            edits.extend([(HIGH_CUT, 1_000.0), (STEEP, steep)]);
            let mut device = drive_with(&edits);
            let input = sine(hz, 0.01, 48_000, GATE_RATE);
            let out = render(&mut device, &input, 480);
            level::to_db(magnitude_at(&out[24_000..], hz, GATE_RATE))
        };
        // From two octaves above the corner to three: one more octave of fall.
        let gentle = gain(0.0, 8_000.0) - gain(0.0, 4_000.0);
        let steep = gain(1.0, 8_000.0) - gain(1.0, 4_000.0);
        assert!(
            (gentle + 6.0).abs() < 1.5,
            "gentle fell {gentle:.1} dB an octave"
        );
        assert!(
            (steep + 30.0).abs() < 3.0,
            "steep fell {steep:.1} dB an octave"
        );
        // ⛔ At the top of its travel it is out of the path.
        let mut device = drive_with(&LINEAR);
        let input = sine(18_000.0, 0.01, 48_000, GATE_RATE);
        let out = render(&mut device, &input, 480);
        let open = level::to_db(magnitude_at(&out[24_000..], 18_000.0, GATE_RATE) / 0.01);
        assert!(open > -1.0, "the open high cut took {open:.1} dB at 18 kHz");
    }

    #[test]
    fn auto_gain_takes_the_drive_back_off() {
        // ⛔ The output falls as the drive rises: a quiet tone leaves at the level it came, at
        // every drive and with the boost, through every circuit.
        let input = sine(500.0, 0.0005, 24_000, GATE_RATE);
        for (circuit, name) in CIRCUITS.iter().enumerate() {
            for (drive, boost) in [(-12.0, 0.0), (12.0, 0.0), (24.0, 1.0)] {
                let mut device = drive_with(&[
                    (CIRCUIT, at(circuit)),
                    (DRIVE, drive),
                    (BOOST, boost),
                    (AUTO_GAIN, 1.0),
                    (CROSSOVER, 0.0),
                    (SAG, 0.0),
                ]);
                let out = render(&mut device, &input, 480);
                let gain = level::to_db(magnitude_at(&out[12_000..], 500.0, GATE_RATE) / 0.0005);
                assert!(
                    gain.abs() < 3.0,
                    "{name} at {drive} dB (boost {boost}): {gain:.1} dB"
                );
            }
        }
    }

    #[test]
    fn auto_gain_holds_the_output_at_the_inputs_loudness_across_the_drive() {
        // ⛔ The M13 libraries' fault (2026-11-15): Auto Gain took the drive back off, which a
        // circuit squashing a loud signal does not give back — a factory preset needed +3.7 dB to
        // sit at its matched level. ⛔ Now the output's loudness is the input's within a decibel,
        // at every drive (with the boost at the top), through every circuit, on a played level:
        // two tones and a struck noise at −12 dBFS, measured once the match has settled.
        let mut noise = crate::rng::stream(11, "test/drive/auto-gain");
        let input: Vec<f64> = (0..72_000)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let t = n as f64 / GATE_RATE;
                #[allow(clippy::cast_precision_loss)]
                let since = (n % 12_000) as f64 / GATE_RATE;
                0.15 * (core::f64::consts::TAU * 110.0 * t).sin()
                    + 0.06 * (core::f64::consts::TAU * 1_370.0 * t).sin()
                    + 0.04 * noise.bipolar() * (-since / 0.03).exp()
            })
            .collect();
        let rms = |signal: &[f64]| {
            #[allow(clippy::cast_precision_loss)]
            let mean = signal.iter().map(|s| s * s).sum::<f64>() / signal.len() as f64;
            mean.sqrt()
        };
        let loudness_in = rms(&input[24_000..]);
        let mut worst = (0.0_f64, String::new());
        for (circuit, name) in CIRCUITS.iter().enumerate() {
            for (drive, boost) in [
                (-12.0, 0.0),
                (0.0, 0.0),
                (12.0, 0.0),
                (24.0, 0.0),
                (36.0, 1.0),
            ] {
                let mut device = drive_with(&[
                    (CIRCUIT, at(circuit)),
                    (DRIVE, drive),
                    (BOOST, boost),
                    (AUTO_GAIN, 1.0),
                ]);
                let out = render(&mut device, &input, 480);
                let apart = level::to_db(rms(&out[24_000..]) / loudness_in);
                if apart.abs() > worst.0.abs() {
                    worst = (apart, format!("{name} at {drive} dB (boost {boost})"));
                }
            }
        }
        assert!(
            worst.0.abs() <= 1.0,
            "Auto Gain left {} {:.1} dB from the input's loudness",
            worst.1,
            worst.0
        );
    }

    #[test]
    fn the_fatten_holds_its_output_however_hard_it_is_driven() {
        // ⛔ The one-knob fatten: a compressor at moderate settings, heavy distortion at the top,
        // and the output held — thirty decibels more drive is a few more decibels out.
        let input = sine(200.0, 0.25, 24_000, GATE_RATE);
        let run = |drive: f64| {
            let mut device = drive_with(&[(CIRCUIT, 6.0), (DRIVE, drive)]);
            let out = render(&mut device, &input, 480);
            let settled = &out[12_000..];
            (
                level::to_db(magnitude_at(settled, 200.0, GATE_RATE)),
                harmonic_db(settled, 200.0, 3.0),
            )
        };
        let (gentle, gentle_third) = run(0.0);
        let (hard, hard_third) = run(30.0);
        assert!(
            hard - gentle < 12.0,
            "thirty decibels in made {:.1} dB more out",
            hard - gentle
        );
        assert!(
            hard_third > gentle_third + 15.0,
            "the top was not heavy: {hard_third:.1} dB"
        );
    }

    #[test]
    fn the_default_oversampling_keeps_aliases_under_ninety_decibels() {
        // ⛔⛔ **TASK-641's Verify**: a 3.1 kHz tone at −6 dBFS driven 6 dB into each circuit, at
        // the default oversampling (8×).
        let tone = 3_100.0;
        let input = sine(tone, 0.5, 49_152, GATE_RATE);
        for (circuit, name) in CIRCUITS.iter().enumerate() {
            let mut device = drive_with(&[(CIRCUIT, at(circuit)), (DRIVE, 6.0)]);
            let output = render(&mut device, &input, 480);
            let worst = worst_alias_db(&output[16_384..], tone);
            assert!(worst < -90.0, "{name}: aliases at {worst:.1} dB");
        }
    }

    #[test]
    fn the_meter_reads_what_hits_the_drive_and_the_lamp_what_clips() {
        let input = sine(500.0, 0.5, 24_000, GATE_RATE);
        let mut device = drive_with(&[(DRIVE, 6.0), (OUTPUT, 12.0)]);
        let _ = render(&mut device, &input, 480);
        let mut readings = [0.0_f32; READINGS];
        assert!(device.readings(&mut readings));
        // −6 dBFS peak, −9 dB RMS, driven 6 dB: about −3 dB hitting the stage.
        assert!(
            (readings[0] + 3.0).abs() < 1.0,
            "the meter read {}",
            readings[0]
        );
        assert!(
            (readings[1] - 1.0).abs() < f32::EPSILON,
            "the lamp stayed dark"
        );
    }
}
