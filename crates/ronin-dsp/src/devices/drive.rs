//! The drive devices: `Shear`, `Triode`, `Rasp`, `Fold`.
//!
//! ⛔ **All four are oversampled, all four use antiderivative anti-aliasing,
//! and all four report the latency that costs.** § 4 gate 2 measures the
//! reported figure against an impulse, and an oversampled device that claimed
//! zero would put every other track a few samples out of line with it for the
//! whole session.
//!
//! ⚠ **The oversampler is built at its widest in `prepare` and never in
//! `process`.** A factor control therefore selects between *prepared* factors
//! rather than constructing one — which is why each channel holds an array of
//! oversamplers rather than one it re-makes.
//!
//! ## ⛔ One [`DriveChannel`] per channel, and the controls read once
//!
//! ▶ **Every one of these is a few fields of state and a page of arithmetic,
//! and the state has to exist twice.** An oversampler has delay lines, a shaper
//! has a previous sample and a DC blocker has two — running two channels
//! through one set of them is not a stereo device, it is a mono sum with the
//! other channel's history in it. ⚠ It is invisible on a mono signal, which is
//! what `the_two_channels_do_not_share_an_oversampler` exists to catch.
//!
//! ⚠ So the shape is the same in all four: read the controls into a plain
//! `Copy` struct once per block, then hand that struct to each channel's own
//! state. It keeps the borrow checker out of the way and it makes it obvious
//! which numbers are *design* — shared — and which are *signal*, which are not.

use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{DryPath, Params, Smoothed};
use crate::filter::{Band, DcBlocker, Svf};
use crate::level;
use crate::oversample::Oversampler;
use crate::shaper::{Curve, Shaper};

/// The factors the drive devices offer, and the order every one of their
/// selectors lists them in.
const FACTORS: [usize; 3] = [4, 8, 16];

/// `Shear`'s oversampling selector offers 2× as well as the shared three.
const SHEAR_FACTORS: [usize; 4] = [2, 4, 8, 16];

/// The most fold stages any device in this module cascades.
const MAX_STAGES: usize = 6;

/// The Q every Butterworth-ish single section in this module uses.
const FLAT_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

/// ⛔ **A bank of prepared oversamplers**, one per offered factor.
///
/// ▶ **Why a bank rather than one that is rebuilt.** `Oversampler::new`
/// allocates its delay lines and designs its taps; doing that when a producer
/// turns the oversampling knob would be an allocation on the audio thread, and
/// the knob is exactly the kind of thing somebody turns while the transport is
/// rolling. Preparing all of them costs a few kilobytes once.
#[derive(Clone, Debug, Default)]
struct OversamplerBank {
    /// One per offered factor.
    banks: Vec<Oversampler>,
}

impl OversamplerBank {
    /// Build one oversampler per factor in `factors`, sized for `max_block`.
    fn prepare(&mut self, factors: &[usize], max_block: usize) {
        self.banks = factors
            .iter()
            .map(|factor| Oversampler::new(*factor, max_block))
            .collect();
    }

    /// Empty every stage of every one.
    fn reset(&mut self) {
        for bank in &mut self.banks {
            bank.reset();
        }
    }

    /// The latency of the one at `choice`, in samples at the base rate.
    fn latency(&self, choice: usize) -> f64 {
        self.banks
            .get(choice)
            .map_or(0.0, Oversampler::latency_samples)
    }

    /// Run a block through the one at `choice`.
    ///
    /// ⚠ A choice the bank does not have runs the kernel unoversampled rather
    /// than doing nothing, because doing nothing is a device that went silent.
    fn run<F: FnMut(&mut [f64])>(&mut self, choice: usize, block: &mut [f64], mut kernel: F) {
        if let Some(bank) = self.banks.get_mut(choice) {
            if bank.run(block, &mut kernel).is_ok() {
                return;
            }
        }
        kernel(block);
    }
}

/// ⛔ **Everything a drive device needs ONE OF PER CHANNEL.**
///
/// ⚠ Shared by all four rather than written four times, because they genuinely
/// need the same things: something to oversample with, something to shape with,
/// somewhere to keep the dry path, a DC blocker for the offset a Bias control
/// makes, and one or two filters of their own.
#[derive(Clone, Debug, Default)]
struct DriveChannel {
    /// One per offered factor.
    oversamplers: OversamplerBank,
    /// The nonlinearity. ⚠ `Fold` cascades all six; the rest use the first.
    shapers: [Shaper; MAX_STAGES],
    /// Removes the offset a Bias or an Offset makes.
    blocker: DcBlocker,
    /// The dry path, delayed to match the wet one.
    dry: DryPath,
    /// The delayed dry, captured before the wet pass overwrites the lane.
    dry_scratch: Vec<f64>,
    /// The device's own filters — a tilt, a low cut, a post filter.
    filters: [Svf; 2],
    /// The supply-sag envelope, for the devices that model one.
    sag: f64,
    /// ⛔ **The controls the shapers' priming depends on.**
    ///
    /// ⚠ A Bias control moves what "silence" looks like to a shaper, and
    /// `Fold`'s four controls each move where a later stage rests. Priming on
    /// the wrong key leaves a click nobody can trace — see
    /// [`crate::shaper::Shaper::prime`].
    primed_at: (f64, f64, usize, f64),
}

impl DriveChannel {
    /// Size everything for a rate and a block.
    fn prepare(&mut self, factors: &[usize], sample_rate: f64, max_block: usize, blocker_hz: f64) {
        self.oversamplers.prepare(factors, max_block);
        self.dry.prepare(512);
        self.dry_scratch = vec![0.0; max_block];
        self.blocker = DcBlocker::new(blocker_hz, sample_rate);
        self.sag = 0.0;
        self.primed_at = (f64::NAN, f64::NAN, 0, f64::NAN);
    }

    /// Empty every buffer.
    fn reset(&mut self) {
        self.oversamplers.reset();
        for shaper in &mut self.shapers {
            shaper.reset();
        }
        self.blocker.reset();
        self.dry.reset();
        self.dry_scratch.fill(0.0);
        for filter in &mut self.filters {
            filter.reset();
        }
        self.sag = 0.0;
        self.primed_at = (f64::NAN, f64::NAN, 0, f64::NAN);
    }

    /// ⛔ **Capture the delayed dry BEFORE the wet pass**, which works in place.
    ///
    /// Reading it afterwards is the bug that makes a Mix control blend the
    /// output against itself and do nothing. Answers how many frames it holds.
    fn capture_dry(&mut self, lane: &[f64], latency: usize) -> usize {
        self.dry.set_delay(latency);
        let frames = lane.len().min(self.dry_scratch.len());
        for (slot, sample) in self.dry_scratch[..frames].iter_mut().zip(lane) {
            *slot = self.dry.tick(*sample);
        }
        frames
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Shear
// ─────────────────────────────────────────────────────────────────────────────

/// The controls `Shear` reads, once per block.
#[derive(Clone, Copy, Debug)]
struct ShearSettings {
    /// Input gain into the shaper.
    drive: f64,
    /// Where it clips.
    ceiling: f64,
    /// Asymmetry.
    bias: f64,
    /// Which analytic knee.
    curve: Curve,
    /// Which prepared oversampler.
    choice: usize,
    /// Listen to what was removed.
    delta: bool,
    /// Dry/wet.
    mix: f64,
}

/// `Shear` — the oversampled clipper.
pub(crate) struct Shear {
    /// Its controls.
    params: Params,
    /// One set of state per channel.
    channels: [DriveChannel; CHANNELS],
    /// Output, smoothed. ⚠ Shared: it is a design number, not a signal one.
    output: Smoothed,
    /// The block size it was prepared for.
    max_block: usize,
}

/// `Shear`'s control indices, in panel order.
mod shear {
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
}

/// `Shear`'s four knees, in its selector's order.
const SHEAR_KNEES: [Curve; 4] = [Curve::HardClip, Curve::Cubic, Curve::Tanh, Curve::Arctan];

impl Shear {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: core::array::from_fn(|_| DriveChannel::default()),
            output: Smoothed::new(1.0, 4.0),
            max_block: 512,
        }
    }

    /// The controls, read once.
    fn settings(&self) -> ShearSettings {
        ShearSettings {
            drive: level::from_db(self.params.get(shear::DRIVE)),
            ceiling: level::from_db(self.params.get(shear::CEILING)),
            bias: self.params.get(shear::BIAS),
            curve: SHEAR_KNEES
                .get(self.params.index_at(shear::KNEE))
                .copied()
                .unwrap_or(Curve::HardClip),
            choice: self.params.index_at(shear::OVERSAMPLE),
            delta: self.params.on(shear::DELTA),
            mix: self.params.get(shear::MIX) / 100.0,
        }
    }
}

impl DriveChannel {
    /// One channel of `Shear`.
    fn shear(&mut self, lane: &mut [f64], set: ShearSettings, output: f64) {
        self.shapers[0].set_curve(set.curve);
        // ⛔ The bias's own output is subtracted, so silence in is silence out
        // at every setting — and the shaper's history is primed there, or the
        // first sample after a bias move is half full scale of click.
        let key = (set.bias, 0.0, 0, 0.0);
        if key != self.primed_at {
            self.shapers[0].prime(set.bias);
            self.primed_at = key;
        }
        let rest = set.curve.evaluate(set.bias) * set.ceiling;

        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let latency = self.oversamplers.latency(set.choice).round() as usize;
        let frames = self.capture_dry(lane, latency);

        let shaper = &mut self.shapers[0];
        let blocker = &mut self.blocker;
        self.oversamplers.run(set.choice, lane, |over| {
            for sample in over.iter_mut() {
                let driven = sample.mul_add(set.drive, set.bias);
                let clipped = shaper.process(driven).mul_add(set.ceiling, -rest);
                *sample = blocker.process(clipped);
            }
        });

        for (sample, dry) in lane.iter_mut().zip(&self.dry_scratch[..frames]) {
            let wet = *sample * output;
            *sample = if set.delta {
                dry - wet
            } else {
                set.mix.mul_add(wet - dry, *dry)
            };
        }
    }
}

impl StockDevice for Shear {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.max_block = max_block.max(1);
        for channel in &mut self.channels {
            channel.prepare(&SHEAR_FACTORS, sample_rate, self.max_block, 5.0);
        }
        self.output
            .jump(level::from_db(self.params.get(shear::OUTPUT)));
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
            .latency(self.params.index_at(shear::OVERSAMPLE))
            .round() as u32;
        latency
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.reset();
        }
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let set = self.settings();
        self.output
            .set(level::from_db(self.params.get(shear::OUTPUT)));
        // ⚠ Advanced ONCE per block, not once per channel: two advances would
        // move the smoothing at twice the rate its token says.
        let output = self.output.advance();
        for (lane, channel) in block.lanes.iter_mut().zip(self.channels.iter_mut()) {
            channel.shear(lane, set, output);
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Triode
// ─────────────────────────────────────────────────────────────────────────────

/// The controls `Triode` reads, once per block.
#[derive(Clone, Copy, Debug)]
struct TriodeSettings {
    /// Input gain.
    drive: f64,
    /// Grid bias — the asymmetry.
    bias: f64,
    /// Tone tilt, in decibels.
    tilt_db: f64,
    /// How far the supply sags.
    sag_amount: f64,
    /// Which prepared oversampler.
    choice: usize,
    /// Dry/wet.
    mix: f64,
    /// The rate, for the tilt's design.
    sample_rate: f64,
    /// The sag envelope's per-sample coefficient.
    sag_pole: f64,
}

/// `Triode` — the valve stage.
pub(crate) struct Triode {
    /// Its controls.
    params: Params,
    /// One set of state per channel.
    channels: [DriveChannel; CHANNELS],
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

/// `Triode`'s control indices, in panel order.
mod triode {
    /// Drive.
    pub(super) const DRIVE: usize = 0;
    /// Grid bias — the asymmetry.
    pub(super) const BIAS: usize = 1;
    /// Tone tilt.
    pub(super) const TONE_TILT: usize = 2;
    /// Supply sag.
    pub(super) const SAG: usize = 3;
    /// Oversampling factor.
    pub(super) const OVERSAMPLE: usize = 4;
    /// Dry/wet.
    pub(super) const MIX: usize = 5;
    /// Output.
    pub(super) const OUTPUT: usize = 6;
}

impl Triode {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: core::array::from_fn(|_| DriveChannel::default()),
            output: Smoothed::new(1.0, 4.0),
            sample_rate: 48_000.0,
        }
    }

    /// The controls, read once.
    fn settings(&self) -> TriodeSettings {
        TriodeSettings {
            drive: level::from_db(self.params.get(triode::DRIVE)),
            bias: self.params.get(triode::BIAS) * 0.5,
            tilt_db: self.params.get(triode::TONE_TILT),
            sag_amount: self.params.get(triode::SAG) / 100.0,
            choice: self.params.index_at(triode::OVERSAMPLE),
            mix: self.params.get(triode::MIX) / 100.0,
            sample_rate: self.sample_rate,
            // ⚠ The 40 ms recovery constant the row names.
            sag_pole: (-1.0 / (0.040 * self.sample_rate)).exp(),
        }
    }
}

impl DriveChannel {
    /// One channel of `Triode`.
    fn triode(&mut self, lane: &mut [f64], set: TriodeSettings, output: f64) {
        self.shapers[0].set_curve(Curve::Tanh);
        let key = (set.bias, 0.0, 0, 0.0);
        if key != self.primed_at {
            self.shapers[0].prime(set.bias);
            self.primed_at = key;
        }
        let rest = Curve::Tanh.evaluate(set.bias);
        self.filters[0].set(Band::high_shelf(900.0, 0.5, set.tilt_db), set.sample_rate);

        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let latency = self.oversamplers.latency(set.choice).round() as usize;
        let frames = self.capture_dry(lane, latency);

        let shaper = &mut self.shapers[0];
        let blocker = &mut self.blocker;
        let sag = &mut self.sag;
        self.oversamplers.run(set.choice, lane, |over| {
            for sample in over.iter_mut() {
                // ⛔ **Supply sag: the drive falls as the stage draws current.**
                // That is what makes a valve stage feel dynamic rather than
                // merely distorted, and it is one envelope and one multiply.
                *sag = set.sag_pole.mul_add(*sag - sample.abs(), sample.abs());
                let sagged = set.drive * (1.0 - set.sag_amount * *sag).clamp(0.2, 1.0);
                let driven = sample.mul_add(sagged, set.bias);
                *sample = blocker.process(shaper.process(driven) - rest);
            }
        });

        for (sample, dry) in lane.iter_mut().zip(&self.dry_scratch[..frames]) {
            let wet = self.filters[0].process(*sample) * output;
            *sample = set.mix.mul_add(wet - dry, *dry);
        }
    }
}

impl StockDevice for Triode {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        for channel in &mut self.channels {
            channel.prepare(&FACTORS, sample_rate, max_block.max(1), 12.0);
            channel.filters[0] = Svf::new(Band::high_shelf(900.0, 0.5, 0.0), sample_rate);
        }
        self.output
            .jump(level::from_db(self.params.get(triode::OUTPUT)));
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
            .latency(self.params.index_at(triode::OVERSAMPLE))
            .round() as u32;
        latency
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.reset();
        }
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let set = self.settings();
        self.output
            .set(level::from_db(self.params.get(triode::OUTPUT)));
        let output = self.output.advance();
        for (lane, channel) in block.lanes.iter_mut().zip(self.channels.iter_mut()) {
            channel.triode(lane, set, output);
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Rasp
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **The class-AB crossover discontinuity**, as one function.
///
/// ⚠ **It is written once because the resting point has to go through it
/// too.** The stage is what a transistor pair has and a valve does not: a dead
/// band around zero that gets proportionally *worse* at low level, so it is
/// audible on a fade rather than on a peak. `Rasp` subtracts its own resting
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

/// ⛔ **The forward knee of each diode, in volts.**
///
/// ⚠ These are the measured figures `Rasp`'s realism gate asserts — germanium
/// at 0.28 V, silicon at 0.65 V — and they are what makes the selector a
/// material rather than a flavour name. `None` is the transistor pair alone.
const DIODE_KNEES: [Option<f64>; 4] = [Some(0.65), Some(0.28), Some(1.8), None];

/// The controls `Rasp` reads, once per block.
#[derive(Clone, Copy, Debug)]
struct RaspSettings {
    /// Input gain.
    drive: f64,
    /// Asymmetry.
    bias: f64,
    /// The selected diode's forward knee, if any.
    knee: Option<f64>,
    /// How wide the dead band is.
    crossover: f64,
    /// How far the supply sags.
    sag_amount: f64,
    /// Tilt, in decibels.
    tilt_db: f64,
    /// The low cut's corner.
    low_cut_hz: f64,
    /// Which prepared oversampler.
    choice: usize,
    /// Dry/wet.
    mix: f64,
    /// The rate, for the filters' design.
    sample_rate: f64,
    /// The sag envelope's per-sample coefficient.
    sag_pole: f64,
}

/// `Rasp` — the transistor and diode stage.
pub(crate) struct Rasp {
    /// Its controls.
    params: Params,
    /// One set of state per channel.
    channels: [DriveChannel; CHANNELS],
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

/// `Rasp`'s control indices, in panel order.
mod rasp {
    /// Drive.
    pub(super) const DRIVE: usize = 0;
    /// Asymmetry.
    pub(super) const BIAS: usize = 1;
    /// Which diode.
    pub(super) const DIODE: usize = 2;
    /// The class-AB crossover discontinuity.
    pub(super) const CROSSOVER: usize = 3;
    /// Supply sag.
    pub(super) const SAG: usize = 4;
    /// Tilt.
    pub(super) const TILT: usize = 5;
    /// Low cut.
    pub(super) const LOW_CUT: usize = 6;
    /// Oversampling factor.
    pub(super) const OVERSAMPLE: usize = 7;
    /// Dry/wet.
    pub(super) const MIX: usize = 8;
    /// Output.
    pub(super) const OUTPUT: usize = 9;
}

impl Rasp {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: core::array::from_fn(|_| DriveChannel::default()),
            output: Smoothed::new(1.0, 4.0),
            sample_rate: 48_000.0,
        }
    }

    /// The forward knee currently selected, in volts. `None` for no diode.
    pub(crate) fn diode_knee(&self) -> Option<f64> {
        DIODE_KNEES
            .get(self.params.index_at(rasp::DIODE))
            .copied()
            .flatten()
    }

    /// The controls, read once.
    fn settings(&self) -> RaspSettings {
        RaspSettings {
            drive: level::from_db(self.params.get(rasp::DRIVE)),
            bias: self.params.get(rasp::BIAS) * 0.4,
            knee: self.diode_knee(),
            crossover: self.params.get(rasp::CROSSOVER) / 100.0,
            sag_amount: self.params.get(rasp::SAG) / 100.0,
            tilt_db: self.params.get(rasp::TILT),
            low_cut_hz: self.params.get(rasp::LOW_CUT),
            choice: self.params.index_at(rasp::OVERSAMPLE),
            mix: self.params.get(rasp::MIX) / 100.0,
            sample_rate: self.sample_rate,
            sag_pole: (-1.0 / (0.030 * self.sample_rate)).exp(),
        }
    }
}

impl DriveChannel {
    /// One channel of `Rasp`.
    fn rasp(&mut self, lane: &mut [f64], set: RaspSettings, output: f64) {
        self.shapers[0].set_curve(Curve::Cubic);
        // ⚠ **The crossover stage moves the resting point**, so what the diode
        // sees at rest is the biased signal AFTER it — not the bias. Priming at
        // the bias itself left `Rasp` clicking out of silence whenever both
        // controls were up, and it was the only device in the batch that did.
        let resting_in = crossover_stage(set.bias, set.crossover);
        let resting = resting_in / set.knee.unwrap_or(1.0);
        let key = (resting, 0.0, 0, 0.0);
        if key != self.primed_at {
            self.shapers[0].prime(resting);
            self.primed_at = key;
        }
        let resting_out = set.knee.map_or(resting_in, |volts| {
            Curve::Cubic.evaluate(resting_in / volts) * volts
        });

        self.filters[0].set(Band::high_shelf(1_200.0, 0.5, set.tilt_db), set.sample_rate);
        self.filters[1].set(Band::high_pass(set.low_cut_hz, FLAT_Q), set.sample_rate);

        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let latency = self.oversamplers.latency(set.choice).round() as usize;
        let frames = self.capture_dry(lane, latency);

        let shaper = &mut self.shapers[0];
        let blocker = &mut self.blocker;
        let sag = &mut self.sag;
        self.oversamplers.run(set.choice, lane, |over| {
            for sample in over.iter_mut() {
                *sag = set.sag_pole.mul_add(*sag - sample.abs(), sample.abs());
                let sagged = set.drive * (1.0 - set.sag_amount * *sag).clamp(0.2, 1.0);
                let mut signal = crossover_stage(sample.mul_add(sagged, set.bias), set.crossover);
                // ⚠ The shunt diodes: a knee at the material's own forward
                // voltage, above which the signal is held.
                if let Some(volts) = set.knee {
                    signal = shaper.process(signal / volts) * volts;
                }
                *sample = blocker.process(signal - resting_out);
            }
        });

        for (sample, dry) in lane.iter_mut().zip(&self.dry_scratch[..frames]) {
            // ⚠ Two statements, not one: `self.filters[1].process(self.filters[0]…)`
            // borrows the array mutably twice in one expression.
            let tilted = self.filters[0].process(*sample);
            let filtered = self.filters[1].process(tilted);
            let wet = filtered * output;
            *sample = set.mix.mul_add(wet - dry, *dry);
        }
    }
}

impl StockDevice for Rasp {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        for channel in &mut self.channels {
            channel.prepare(&FACTORS, sample_rate, max_block.max(1), 5.0);
            channel.filters[0] = Svf::new(Band::high_shelf(1_200.0, 0.5, 0.0), sample_rate);
            channel.filters[1] = Svf::new(Band::high_pass(20.0, FLAT_Q), sample_rate);
        }
        self.output
            .jump(level::from_db(self.params.get(rasp::OUTPUT)));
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
            .latency(self.params.index_at(rasp::OVERSAMPLE))
            .round() as u32;
        latency
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.reset();
        }
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let set = self.settings();
        self.output
            .set(level::from_db(self.params.get(rasp::OUTPUT)));
        let output = self.output.advance();
        for (lane, channel) in block.lanes.iter_mut().zip(self.channels.iter_mut()) {
            channel.rasp(lane, set, output);
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Fold
// ─────────────────────────────────────────────────────────────────────────────

/// The controls `Fold` reads, once per block.
#[derive(Clone, Copy, Debug)]
struct FoldSettings {
    /// How many stages.
    stages: usize,
    /// Input gain.
    drive: f64,
    /// How far each stage is biased.
    symmetry: f64,
    /// A constant added before the first stage.
    offset: f64,
    /// The gain between stages.
    stage_gain: f64,
    /// The post filter's corner.
    post_hz: f64,
    /// Which prepared oversampler.
    choice: usize,
    /// Dry/wet.
    mix: f64,
    /// The rate, for the post filter's design.
    sample_rate: f64,
}

/// `Fold` — the wavefolder.
pub(crate) struct Fold {
    /// Its controls.
    params: Params,
    /// One set of state per channel.
    channels: [DriveChannel; CHANNELS],
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

/// `Fold`'s control indices, in panel order.
mod fold {
    /// How many stages.
    pub(super) const FOLDS: usize = 0;
    /// Drive.
    pub(super) const DRIVE: usize = 1;
    /// Symmetry.
    pub(super) const SYMMETRY: usize = 2;
    /// Offset.
    pub(super) const OFFSET: usize = 3;
    /// Per-stage gain.
    pub(super) const STAGE_GAIN: usize = 4;
    /// The post filter's corner.
    pub(super) const POST_FILTER: usize = 5;
    /// Oversampling factor.
    pub(super) const OVERSAMPLE: usize = 6;
    /// Dry/wet.
    pub(super) const MIX: usize = 7;
    /// Output.
    pub(super) const OUTPUT: usize = 8;
}

impl Fold {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: core::array::from_fn(|_| DriveChannel::default()),
            output: Smoothed::new(1.0, 4.0),
            sample_rate: 48_000.0,
        }
    }

    /// The controls, read once.
    fn settings(&self) -> FoldSettings {
        FoldSettings {
            stages: self.params.index_at(fold::FOLDS).clamp(1, MAX_STAGES),
            drive: level::from_db(self.params.get(fold::DRIVE)),
            symmetry: self.params.get(fold::SYMMETRY),
            offset: self.params.get(fold::OFFSET),
            stage_gain: level::from_db(self.params.get(fold::STAGE_GAIN)),
            post_hz: self.params.get(fold::POST_FILTER),
            choice: self.params.index_at(fold::OVERSAMPLE),
            mix: self.params.get(fold::MIX) / 100.0,
            sample_rate: self.sample_rate,
        }
    }
}

impl DriveChannel {
    /// One channel of `Fold`.
    fn fold(&mut self, lane: &mut [f64], set: FoldSettings, output: f64) {
        for shaper in &mut self.shapers {
            shaper.set_curve(Curve::Fold);
        }
        // ⚠ **Every stage rests somewhere different**, because each one's input
        // is the one before it at rest. Priming them all is what makes silence
        // in silence out at any Offset and Symmetry — and all four controls
        // move where they rest, so all four are the key.
        let key = (set.offset, set.symmetry, set.stages, set.stage_gain);
        if key != self.primed_at {
            let mut resting = set.offset;
            for shaper in self.shapers.iter_mut().take(set.stages) {
                shaper.prime(resting + set.symmetry * 0.25);
                resting = Curve::Fold.evaluate(resting + set.symmetry * 0.25) * set.stage_gain;
            }
            self.primed_at = key;
        }
        // The chain's resting output, subtracted below.
        let mut rest = set.offset;
        for _ in 0..set.stages {
            rest = Curve::Fold.evaluate(rest + set.symmetry * 0.25) * set.stage_gain;
        }

        self.filters[0].set(Band::low_pass(set.post_hz, FLAT_Q), set.sample_rate);

        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let latency = self.oversamplers.latency(set.choice).round() as usize;
        let frames = self.capture_dry(lane, latency);

        let shapers = &mut self.shapers;
        let blocker = &mut self.blocker;
        self.oversamplers.run(set.choice, lane, |over| {
            for sample in over.iter_mut() {
                let mut signal = sample.mul_add(set.drive, set.offset);
                for shaper in shapers.iter_mut().take(set.stages) {
                    // ⚠ Symmetry biases each stage differently, which is what
                    // makes a cascade of folds interesting rather than a
                    // higher-frequency version of one.
                    signal = shaper.process(signal + set.symmetry * 0.25) * set.stage_gain;
                }
                *sample = blocker.process(signal - rest);
            }
        });

        for (sample, dry) in lane.iter_mut().zip(&self.dry_scratch[..frames]) {
            let wet = self.filters[0].process(*sample) * output;
            *sample = set.mix.mul_add(wet - dry, *dry);
        }
    }
}

impl StockDevice for Fold {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        for channel in &mut self.channels {
            channel.prepare(&FACTORS, sample_rate, max_block.max(1), 5.0);
            channel.filters[0] = Svf::new(Band::low_pass(20_000.0, FLAT_Q), sample_rate);
        }
        self.output
            .jump(level::from_db(self.params.get(fold::OUTPUT)));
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
            .latency(self.params.index_at(fold::OVERSAMPLE))
            .round() as u32;
        latency
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.reset();
        }
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let set = self.settings();
        self.output
            .set(level::from_db(self.params.get(fold::OUTPUT)));
        let output = self.output.advance();
        for (lane, channel) in block.lanes.iter_mut().zip(self.channels.iter_mut()) {
            channel.fold(lane, set, output);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{
        measure_latency, render, render_stereo, silence_in_silence_out, sine, GATE_RATE,
    };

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
            "shear",
            &[
                "drive",
                "ceiling",
                "knee",
                "oversample",
                "bias",
                "delta",
                "mix",
                "output",
            ],
        );
        assert_eq!(shear::OUTPUT, 7);
        check(
            "triode",
            &[
                "drive",
                "bias",
                "tone_tilt",
                "sag",
                "oversample",
                "mix",
                "output",
            ],
        );
        assert_eq!(triode::OUTPUT, 6);
        check(
            "rasp",
            &[
                "drive",
                "bias",
                "diode",
                "crossover",
                "sag",
                "tilt",
                "low_cut",
                "oversample",
                "mix",
                "output",
            ],
        );
        assert_eq!(rasp::OUTPUT, 9);
        check(
            "fold",
            &[
                "folds",
                "drive",
                "symmetry",
                "offset",
                "stage_gain",
                "post_filter",
                "oversample",
                "mix",
                "output",
            ],
        );
        assert_eq!(fold::OUTPUT, 8);
    }

    #[test]
    fn every_drive_device_declares_the_latency_it_measures() {
        // ⛔ § 4 gate 2. An oversampled device claiming zero would put every
        // other track out of line with it for the whole session.
        for type_id in ["shear", "triode", "rasp", "fold"] {
            let mut device = registry::build(type_id, GATE_RATE, 512).expect("built");
            let declared = device.latency_samples() as usize;
            assert!(declared > 0, "{type_id} claims to be oversampled and free");
            let measured = measure_latency(device.as_mut(), 16_384);
            assert_eq!(
                Some(declared),
                measured,
                "{type_id} declared {declared} and measured {measured:?}"
            );
        }
    }

    #[test]
    fn the_oversampling_control_changes_the_latency_it_reports() {
        // ⚠ A factor knob that did not move the reported figure would be a
        // device whose compensation is right at one setting only.
        let spec = registry::find("shear").expect("in the roster");
        let mut device = Shear::new(spec);
        device.prepare(GATE_RATE, 512);
        let mut seen = Vec::new();
        for choice in 0..4 {
            device.set_param(shear::OVERSAMPLE, f64::from(choice));
            seen.push(device.latency_samples());
        }
        for pair in seen.windows(2) {
            assert!(pair[1] > pair[0], "the factors reported {seen:?}");
        }
    }

    #[test]
    fn a_clipper_holds_its_ceiling() {
        let spec = registry::find("shear").expect("in the roster");
        let mut device = Shear::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(shear::DRIVE, 18.0);
        device.set_param(shear::CEILING, -6.0);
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
        // `Ceiling` exists and measures TRUE peak, and a test demanding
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
    fn the_diode_knees_are_the_materials_the_row_names() {
        // ⛔ `Rasp`'s realism gate: germanium at 0.28 V, silicon at 0.65 V. The
        // selector is a material rather than a flavour name.
        let spec = registry::find("rasp").expect("in the roster");
        let mut device = Rasp::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(rasp::DIODE, 0.0);
        assert!((device.diode_knee().expect("silicon") - 0.65).abs() < 0.02);
        device.set_param(rasp::DIODE, 1.0);
        assert!((device.diode_knee().expect("germanium") - 0.28).abs() < 0.02);
        device.set_param(rasp::DIODE, 3.0);
        assert!(device.diode_knee().is_none());
    }

    #[test]
    fn a_fold_makes_more_harmonics_the_more_stages_it_runs() {
        // ⛔ `Fold`'s realism gate as a property: six folds on a 220 Hz sine
        // produce far more harmonic content than one.
        let spec = registry::find("fold").expect("in the roster");
        let harmonics = |stages: f64| {
            let mut device = Fold::new(spec);
            device.prepare(GATE_RATE, 512);
            device.set_param(fold::FOLDS, stages);
            device.set_param(fold::DRIVE, 12.0);
            // ⚠ Stage gain is what makes a cascade a cascade: `fold(x)` is the
            // identity for |x| <= 1, so a second stage at unity sees an
            // already-folded signal and passes it straight through.
            device.set_param(fold::STAGE_GAIN, 6.0);
            let input = sine(220.0, 0.5, 32_768, GATE_RATE);
            let output = render(&mut device, &input, 256);
            let settled = &output[8_192..];
            let fundamental = crate::testing::magnitude_at(settled, 220.0, GATE_RATE);
            let mut count = 0;
            for harmonic in 2..40 {
                let level =
                    crate::testing::magnitude_at(settled, 220.0 * f64::from(harmonic), GATE_RATE);
                if level > fundamental * 0.01 {
                    count += 1;
                }
            }
            count
        };
        assert!(
            harmonics(6.0) > harmonics(1.0),
            "six folds made no more harmonics than one"
        );
    }

    #[test]
    fn the_two_channels_do_not_share_an_oversampler() {
        // ⛔ **The bug ONE set of state would have**, and it is invisible on a
        // mono signal: an oversampler has delay lines and a shaper has a
        // previous sample, so two channels through one of each is a mono sum
        // with the other channel's history in it. Feed one side a tone and the
        // other silence — shared state leaks.
        for type_id in ["shear", "triode", "rasp", "fold"] {
            let mut device = registry::build(type_id, GATE_RATE, 512).expect("built");
            let tone = sine(300.0, 0.6, 8_192, GATE_RATE);
            let quiet = vec![0.0_f64; 8_192];
            let (left, right) = render_stereo(device.as_mut(), &tone, &quiet, 128);
            let passed = left.iter().fold(0.0_f64, |acc, s| acc.max(s.abs()));
            let leaked = right.iter().fold(0.0_f64, |acc, s| acc.max(s.abs()));
            assert!(passed > 0.05, "{type_id} passed nothing: {passed}");
            assert!(
                leaked < passed * 1e-3,
                "{type_id} leaks between channels: {leaked} against {passed}"
            );
        }
    }

    #[test]
    fn no_drive_device_makes_a_sound_out_of_silence() {
        // ⚠ A bias control makes a constant out of nothing, which is exactly
        // what the DC blocker and the shaper priming in each of these are for.
        for type_id in ["shear", "triode", "rasp", "fold"] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }
}
