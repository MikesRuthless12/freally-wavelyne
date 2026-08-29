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
//! rather than constructing one — which is why each of these holds an array of
//! oversamplers rather than one it re-makes.

use crate::device::{Block, DeviceSpec, StockDevice};
use crate::devices::{DryPath, Params, Smoothed};
use crate::filter::{Band, DcBlocker, Svf};
use crate::level;
use crate::oversample::Oversampler;
use crate::shaper::{Curve, Shaper};

/// The factors the drive devices offer, and the order every one of their
/// selectors lists them in.
const FACTORS: [usize; 3] = [4, 8, 16];

/// ⛔ **A bank of prepared oversamplers**, one per offered factor.
///
/// ▶ **Why a bank rather than one that is rebuilt.** `Oversampler::new`
/// allocates its delay lines and designs its taps; doing that when a producer
/// turns the oversampling knob would be an allocation on the audio thread, and
/// the knob is exactly the kind of thing somebody turns while the transport is
/// rolling. Preparing all three costs a few kilobytes once.
struct OversamplerBank {
    /// One per entry of [`FACTORS`].
    banks: Vec<Oversampler>,
}

impl OversamplerBank {
    /// An empty bank; [`Self::prepare`] fills it.
    const fn new() -> Self {
        Self { banks: Vec::new() }
    }

    /// Build one oversampler per factor, sized for `max_block`.
    fn prepare(&mut self, max_block: usize) {
        self.banks = FACTORS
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

/// `Shear` — the oversampled clipper.
pub(crate) struct Shear {
    /// Its controls.
    params: Params,
    /// One per offered factor.
    oversamplers: OversamplerBank,
    /// The nonlinearity.
    shaper: Shaper,
    /// The dry path, delayed to match.
    dry: DryPath,
    /// The delayed dry, captured before the wet pass overwrites the block.
    dry_scratch: Vec<f64>,
    /// Removes the offset a Bias setting makes.
    blocker: DcBlocker,
    /// Output, smoothed.
    output: Smoothed,
    /// The resting input the shaper's history is primed at.
    ///
    /// ⚠ A Bias control moves what "silence" looks like to the shaper. See
    /// [`crate::shaper::Shaper::prime`].
    primed_at: f64,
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

/// `Shear`'s oversampling selector offers 2x as well as the shared three.
const SHEAR_FACTORS: [usize; 4] = [2, 4, 8, 16];

impl Shear {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            oversamplers: OversamplerBank::new(),
            shaper: Shaper::new(Curve::HardClip),
            dry: DryPath::default(),
            dry_scratch: Vec::new(),
            blocker: DcBlocker::default(),
            output: Smoothed::new(1.0, 4.0),
            primed_at: 0.0,
            max_block: 512,
        }
    }
}

impl StockDevice for Shear {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.max_block = max_block.max(1);
        self.oversamplers.banks = SHEAR_FACTORS
            .iter()
            .map(|factor| Oversampler::new(*factor, self.max_block))
            .collect();
        self.dry.prepare(512);
        self.dry_scratch = vec![0.0; self.max_block];
        self.blocker = DcBlocker::new(5.0, sample_rate);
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
        let latency = self
            .oversamplers
            .latency(self.params.index_at(shear::OVERSAMPLE))
            .round() as u32;
        latency
    }

    fn reset(&mut self) {
        self.oversamplers.reset();
        self.shaper.reset();
        self.dry.reset();
        self.dry_scratch.fill(0.0);
        self.blocker.reset();
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let drive = level::from_db(self.params.get(shear::DRIVE));
        let ceiling = level::from_db(self.params.get(shear::CEILING));
        let bias = self.params.get(shear::BIAS);
        let delta = self.params.on(shear::DELTA);
        let mix = self.params.get(shear::MIX) / 100.0;
        let choice = self.params.index_at(shear::OVERSAMPLE);
        let curve = SHEAR_KNEES
            .get(self.params.index_at(shear::KNEE))
            .copied()
            .unwrap_or(Curve::HardClip);
        self.shaper.set_curve(curve);
        if (bias - self.primed_at).abs() > f64::EPSILON {
            self.shaper.prime(bias);
            self.primed_at = bias;
        }
        self.output
            .set(level::from_db(self.params.get(shear::OUTPUT)));
        let output = self.output.advance();

        // ⛔ The dry path is delayed by the oversampler's latency, so a 50 %
        // mix is a blend rather than a comb filter. See `DryPath`.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let latency = self.oversamplers.latency(choice).round() as usize;
        self.dry.set_delay(latency);

        // ⛔ **The dry is captured BEFORE the wet pass**, because the
        // oversampler works in place. Reading it afterwards is the bug that
        // makes a Mix control blend the output against itself and do nothing.
        let frames = block.frames().min(self.dry_scratch.len());
        for index in 0..frames {
            self.dry_scratch[index] = self.dry.tick(block.samples[index]);
        }

        let shaper = &mut self.shaper;
        let blocker = &mut self.blocker;
        self.oversamplers.run(choice, block.samples, |over| {
            // ⛔ **The bias's own output is subtracted**, so silence in is
            // silence out at every setting. A DC blocker alone is not enough:
            // it takes a fraction of a second to settle, and in that time a
            // device a producer just added has made a thump out of nothing.
            let rest = shaper.curve().evaluate(bias) * ceiling;
            for sample in over.iter_mut() {
                let driven = sample.mul_add(drive, bias);
                let clipped = shaper.process(driven).mul_add(ceiling, -rest);
                *sample = blocker.process(clipped);
            }
        });

        for index in 0..frames {
            let wet = block.samples[index] * output;
            let dry = self.dry_scratch[index];
            block.samples[index] = if delta {
                dry - wet
            } else {
                mix.mul_add(wet - dry, dry)
            };
        }
    }
}

/// `Triode` — the valve stage.
pub(crate) struct Triode {
    /// Its controls.
    params: Params,
    /// One per offered factor.
    oversamplers: OversamplerBank,
    /// The nonlinearity.
    shaper: Shaper,
    /// The tone tilt.
    tilt: Svf,
    /// The coupling high-pass every real stage has.
    coupling: DcBlocker,
    /// The supply-sag envelope.
    sag_envelope: f64,
    /// The dry path.
    dry: DryPath,
    /// The delayed dry, captured before the wet pass.
    dry_scratch: Vec<f64>,
    /// Output, smoothed.
    output: Smoothed,
    /// The resting input the shaper's history is primed at.
    primed_at: f64,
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
            oversamplers: OversamplerBank::new(),
            shaper: Shaper::new(Curve::Tanh),
            tilt: Svf::default(),
            coupling: DcBlocker::default(),
            sag_envelope: 0.0,
            dry: DryPath::default(),
            dry_scratch: Vec::new(),
            output: Smoothed::new(1.0, 4.0),
            primed_at: 0.0,
            sample_rate: 48_000.0,
        }
    }
}

impl StockDevice for Triode {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        self.oversamplers.prepare(max_block.max(1));
        self.dry.prepare(512);
        self.dry_scratch = vec![0.0; max_block.max(1)];
        self.coupling = DcBlocker::new(12.0, sample_rate);
        self.tilt = Svf::new(Band::high_shelf(900.0, 0.5, 0.0), sample_rate);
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
        let latency = self
            .oversamplers
            .latency(self.params.index_at(triode::OVERSAMPLE))
            .round() as u32;
        latency
    }

    fn reset(&mut self) {
        self.oversamplers.reset();
        self.shaper.reset();
        self.tilt.reset();
        self.coupling.reset();
        self.dry.reset();
        self.dry_scratch.fill(0.0);
        self.sag_envelope = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let drive = level::from_db(self.params.get(triode::DRIVE));
        let bias = self.params.get(triode::BIAS) * 0.5;
        let sag_amount = self.params.get(triode::SAG) / 100.0;
        let mix = self.params.get(triode::MIX) / 100.0;
        let choice = self.params.index_at(triode::OVERSAMPLE);
        if (bias - self.primed_at).abs() > f64::EPSILON {
            self.shaper.prime(bias);
            self.primed_at = bias;
        }
        self.tilt.set(
            Band::high_shelf(900.0, 0.5, self.params.get(triode::TONE_TILT)),
            self.sample_rate,
        );
        self.output
            .set(level::from_db(self.params.get(triode::OUTPUT)));
        let output = self.output.advance();

        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let latency = self.oversamplers.latency(choice).round() as usize;
        self.dry.set_delay(latency);

        // ⛔ Captured before the wet pass — see `Shear::process`.
        let frames = block.frames().min(self.dry_scratch.len());
        for index in 0..frames {
            self.dry_scratch[index] = self.dry.tick(block.samples[index]);
        }

        let shaper = &mut self.shaper;
        let coupling = &mut self.coupling;
        let sag = &mut self.sag_envelope;
        // ⚠ The sag envelope's coefficient is the 40 ms recovery the row names.
        let sag_pole = (-1.0 / (0.040 * self.sample_rate)).exp();
        self.oversamplers.run(choice, block.samples, |over| {
            // ⛔ Silence in, silence out at every bias — see `Shear::process`.
            let rest = shaper.curve().evaluate(bias);
            for sample in over.iter_mut() {
                // ⛔ **Supply sag: the drive falls as the stage draws current.**
                // That is what makes a valve stage feel dynamic rather than
                // merely distorted, and it is one envelope and one multiply.
                *sag = sag_pole.mul_add(*sag - sample.abs(), sample.abs());
                let sagged = drive * (1.0 - sag_amount * *sag).clamp(0.2, 1.0);
                let driven = sample.mul_add(sagged, bias);
                *sample = coupling.process(shaper.process(driven) - rest);
            }
        });

        for index in 0..frames {
            let wet = self.tilt.process(block.samples[index]) * output;
            let dry = self.dry_scratch[index];
            block.samples[index] = mix.mul_add(wet - dry, dry);
        }
    }
}

/// `Rasp` — the transistor and diode stage.
pub(crate) struct Rasp {
    /// Its controls.
    params: Params,
    /// One per offered factor.
    oversamplers: OversamplerBank,
    /// The nonlinearity.
    shaper: Shaper,
    /// The tilt.
    tilt: Svf,
    /// The low cut.
    low_cut: Svf,
    /// Removes the offset the bias makes.
    blocker: DcBlocker,
    /// The dry path.
    dry: DryPath,
    /// The delayed dry, captured before the wet pass.
    dry_scratch: Vec<f64>,
    /// The sag envelope.
    sag_envelope: f64,
    /// Output, smoothed.
    output: Smoothed,
    /// The resting input the shaper's history is primed at.
    primed_at: f64,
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

impl Rasp {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            oversamplers: OversamplerBank::new(),
            shaper: Shaper::new(Curve::Cubic),
            tilt: Svf::default(),
            low_cut: Svf::default(),
            blocker: DcBlocker::default(),
            dry: DryPath::default(),
            dry_scratch: Vec::new(),
            sag_envelope: 0.0,
            output: Smoothed::new(1.0, 4.0),
            primed_at: 0.0,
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
}

impl StockDevice for Rasp {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        self.oversamplers.prepare(max_block.max(1));
        self.dry.prepare(512);
        self.dry_scratch = vec![0.0; max_block.max(1)];
        self.blocker = DcBlocker::new(5.0, sample_rate);
        self.tilt = Svf::new(Band::high_shelf(1_200.0, 0.5, 0.0), sample_rate);
        self.low_cut = Svf::new(Band::high_pass(20.0, 0.707), sample_rate);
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
        let latency = self
            .oversamplers
            .latency(self.params.index_at(rasp::OVERSAMPLE))
            .round() as u32;
        latency
    }

    fn reset(&mut self) {
        self.oversamplers.reset();
        self.shaper.reset();
        self.tilt.reset();
        self.low_cut.reset();
        self.blocker.reset();
        self.dry.reset();
        self.dry_scratch.fill(0.0);
        self.sag_envelope = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let drive = level::from_db(self.params.get(rasp::DRIVE));
        let bias = self.params.get(rasp::BIAS) * 0.4;
        let crossover = self.params.get(rasp::CROSSOVER) / 100.0;
        let mix = self.params.get(rasp::MIX) / 100.0;
        let sag_amount = self.params.get(rasp::SAG) / 100.0;
        let choice = self.params.index_at(rasp::OVERSAMPLE);
        let knee = self.diode_knee();
        // ⚠ **The crossover stage moves the resting point**, so what the diode
        // sees at rest is the biased signal AFTER it — not the bias. Priming
        // the shaper at the bias itself left `Rasp` making a click out of
        // silence whenever both controls were up, and it was the only device
        // in the batch that did.
        let resting_in = crossover_stage(bias, crossover);
        let resting = resting_in / knee.unwrap_or(1.0);
        if (resting - self.primed_at).abs() > f64::EPSILON {
            self.shaper.prime(resting);
            self.primed_at = resting;
        }
        // The whole stage's resting output, subtracted below.
        let resting_out = knee.map_or(resting_in, |volts| {
            self.shaper.curve().evaluate(resting_in / volts) * volts
        });
        self.tilt.set(
            Band::high_shelf(1_200.0, 0.5, self.params.get(rasp::TILT)),
            self.sample_rate,
        );
        self.low_cut.set(
            Band::high_pass(self.params.get(rasp::LOW_CUT), 0.707),
            self.sample_rate,
        );
        self.output
            .set(level::from_db(self.params.get(rasp::OUTPUT)));
        let output = self.output.advance();

        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let latency = self.oversamplers.latency(choice).round() as usize;
        self.dry.set_delay(latency);
        let frames = block.frames().min(self.dry_scratch.len());
        for index in 0..frames {
            self.dry_scratch[index] = self.dry.tick(block.samples[index]);
        }

        let shaper = &mut self.shaper;
        let blocker = &mut self.blocker;
        let sag = &mut self.sag_envelope;
        let sag_pole = (-1.0 / (0.030 * self.sample_rate)).exp();
        self.oversamplers.run(choice, block.samples, |over| {
            for sample in over.iter_mut() {
                *sag = sag_pole.mul_add(*sag - sample.abs(), sample.abs());
                let sagged = drive * (1.0 - sag_amount * *sag).clamp(0.2, 1.0);
                let mut signal = crossover_stage(sample.mul_add(sagged, bias), crossover);

                // ⚠ The shunt diodes: a knee at the material's own forward
                // voltage, above which the signal is held.
                if let Some(volts) = knee {
                    signal = shaper.process(signal / volts) * volts;
                }
                // ⛔ The stage's resting output is subtracted, so silence in is
                // silence out at every bias — see `Shear::process`.
                *sample = blocker.process(signal - resting_out);
            }
        });

        for index in 0..frames {
            let filtered = self
                .low_cut
                .process(self.tilt.process(block.samples[index]));
            let wet = filtered * output;
            let dry = self.dry_scratch[index];
            block.samples[index] = mix.mul_add(wet - dry, dry);
        }
    }
}

/// `Fold` — the wavefolder.
pub(crate) struct Fold {
    /// Its controls.
    params: Params,
    /// One per offered factor.
    oversamplers: OversamplerBank,
    /// One shaper per fold stage.
    shapers: [Shaper; 6],
    /// The post filter.
    post: Svf,
    /// Removes the offset the stages make.
    blocker: DcBlocker,
    /// The dry path.
    dry: DryPath,
    /// The delayed dry, captured before the wet pass.
    dry_scratch: Vec<f64>,
    /// Output, smoothed.
    output: Smoothed,
    /// ⚠ **The four controls that move where the stages rest.** Priming on the
    /// offset alone left `Fold` clicking whenever the symmetry, the stage count
    /// or the stage gain moved — each of which changes what every stage after
    /// it sees at rest.
    primed_at: (f64, f64, usize, f64),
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
            oversamplers: OversamplerBank::new(),
            shapers: [Shaper::new(Curve::Fold); 6],
            post: Svf::default(),
            blocker: DcBlocker::default(),
            dry: DryPath::default(),
            dry_scratch: Vec::new(),
            output: Smoothed::new(1.0, 4.0),
            primed_at: (f64::NAN, f64::NAN, 0, f64::NAN),
            sample_rate: 48_000.0,
        }
    }
}

impl StockDevice for Fold {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        self.oversamplers.prepare(max_block.max(1));
        self.dry.prepare(512);
        self.dry_scratch = vec![0.0; max_block.max(1)];
        self.blocker = DcBlocker::new(5.0, sample_rate);
        self.post = Svf::new(Band::low_pass(20_000.0, 0.707), sample_rate);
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
        let latency = self
            .oversamplers
            .latency(self.params.index_at(fold::OVERSAMPLE))
            .round() as u32;
        latency
    }

    fn reset(&mut self) {
        self.oversamplers.reset();
        for shaper in &mut self.shapers {
            shaper.reset();
        }
        self.post.reset();
        self.blocker.reset();
        self.dry.reset();
        self.dry_scratch.fill(0.0);
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let stages = self.params.index_at(fold::FOLDS).clamp(1, 6);
        let drive = level::from_db(self.params.get(fold::DRIVE));
        let symmetry = self.params.get(fold::SYMMETRY);
        let offset = self.params.get(fold::OFFSET);
        let stage_gain = level::from_db(self.params.get(fold::STAGE_GAIN));
        let mix = self.params.get(fold::MIX) / 100.0;
        let choice = self.params.index_at(fold::OVERSAMPLE);
        // ⚠ Every stage rests somewhere different, because each one's input
        // is the one before it at rest. Priming them all is what makes silence
        // in silence out at any Offset and Symmetry.
        let resting_controls = (offset, symmetry, stages, stage_gain);
        if resting_controls != self.primed_at {
            let mut resting = offset;
            for shaper in self.shapers.iter_mut().take(stages) {
                shaper.prime(resting + symmetry * 0.25);
                resting =
                    crate::shaper::Curve::Fold.evaluate(resting + symmetry * 0.25) * stage_gain;
            }
            self.primed_at = resting_controls;
        }
        self.post.set(
            Band::low_pass(self.params.get(fold::POST_FILTER), 0.707),
            self.sample_rate,
        );
        self.output
            .set(level::from_db(self.params.get(fold::OUTPUT)));
        let output = self.output.advance();

        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let latency = self.oversamplers.latency(choice).round() as usize;
        self.dry.set_delay(latency);
        let frames = block.frames().min(self.dry_scratch.len());
        for index in 0..frames {
            self.dry_scratch[index] = self.dry.tick(block.samples[index]);
        }

        let shapers = &mut self.shapers;
        let blocker = &mut self.blocker;
        self.oversamplers.run(choice, block.samples, |over| {
            // ⛔ The chain's resting output, so silence in is silence out at
            // every offset and symmetry — see `Shear::process`. Six evaluations
            // per block, not per sample.
            let mut rest = offset;
            for _ in 0..stages {
                rest = crate::shaper::Curve::Fold.evaluate(rest + symmetry * 0.25) * stage_gain;
            }
            for sample in over.iter_mut() {
                let mut signal = sample.mul_add(drive, offset);
                for shaper in shapers.iter_mut().take(stages) {
                    // ⚠ Symmetry biases each stage differently, which is what
                    // makes a cascade of folds interesting rather than a
                    // higher-frequency version of one.
                    signal = shaper.process(signal + symmetry * 0.25) * stage_gain;
                }
                *sample = blocker.process(signal - rest);
            }
        });

        for index in 0..frames {
            let wet = self.post.process(block.samples[index]) * output;
            let dry = self.dry_scratch[index];
            block.samples[index] = mix.mul_add(wet - dry, dry);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{measure_latency, render, silence_in_silence_out, sine, GATE_RATE};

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
            // ⚠ Stage gain is what makes a cascade a cascade: `fold(x)` is
            // the identity for |x| <= 1, so a second stage at unity sees an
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
    fn no_drive_device_makes_a_sound_out_of_silence() {
        // ⚠ A bias control makes a constant out of nothing, which is exactly
        // what the DC blocker in each of these is for.
        for type_id in ["shear", "triode", "rasp", "fold"] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }
}
