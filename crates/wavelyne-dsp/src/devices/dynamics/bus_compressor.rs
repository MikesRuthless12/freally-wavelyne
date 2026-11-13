//! `Wavelyne Bus Compressor` — TASK-623: the console bus compressor (three ratios, stepped
//! attack and release, a programme-dependent release of our own, a key high-pass, mix) and a
//! mastering mode with a peak path and an RMS path, each with its own release.
//!
//! ## ⛔ The auto release is OURS — the design-around
//!
//! The brief: a maker's auto release is patented, so this one is our own. It is
//! [`super::detect::ProgramRelease`]: two time constants (0.1 s and 1.2 s, the ends of the
//! release selector) blended geometrically by a weight made of the programme's **crest factor**
//! (transient material releases fast, dense material slowly) and **how long the compression has
//! lasted** (a burst fast, a passage held over the threshold slowly). The weight holds still
//! while nothing is compressed, so a release runs on one constant to its end —
//! `the_auto_release_follows_its_programme_dependent_curve` measures it against the formula.
//!
//! ⚠ Until TASK-623 the auto position smoothed the reduction itself through a dual-capacitor
//! network, which slowed the attack too (an attack of 0.1 ms answered in about 100 ms). The
//! attack now answers its own control in every release position.
//!
//! ## The mastering mode
//!
//! Two detectors on one gain computer: an **RMS path** with the threshold, and a **peak path**
//! at the threshold plus the **Peak Offset** (the crest the programme may have before the peak
//! path acts; at its bottom the RMS path is off, at its top the peak path is). The deeper of the
//! two wins. Each lets go on its own release, the peak path's quicker on clicky material; the
//! ratio may lean with frequency (a shelf, a bell or an equal-loudness curve), and **Depth
//! Timing** makes the release follow the depth of the reduction, or run against it.

use super::colour::{CircuitVoice, ColourStage, EvenColour, Noise};
use super::detect::{release_between, ProgramRelease};
use super::{gain_reduction_db, Sidechain};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS, READINGS};
use crate::devices::{Params, Smoothed};
use crate::envelope::{Detection, Follower};
use crate::filter::{Band, OnePole, Svf};
use crate::level;

/// `Wavelyne Bus Compressor` — the bus glue compressor.
///
/// ⚠ **No dry path.** It has no look-ahead and declares no latency, so its dry is the input
/// itself.
pub(crate) struct BusCompressor {
    /// Its controls.
    params: Params,
    /// What it hears, at 12 dB/oct.
    sidechain: Sidechain,
    /// The gentler key high-passes, per channel.
    slopes: [GentleHighPass; CHANNELS],
    /// The bus mode's follower, and the mastering mode's RMS path.
    follower: Follower,
    /// The mastering mode's peak path.
    peak: Follower,
    /// The frequency-dependent ratio's two listeners: flat, and through the shape.
    flat: Follower,
    /// …through the shape.
    shaped: Follower,
    /// The shape.
    shape_filters: [Svf; 2],
    /// The programme-dependent release.
    program: ProgramRelease,
    /// The analogue colour, per channel.
    analogue: [ColourStage; CHANNELS],
    /// The two even colours, per channel.
    even: [EvenColour; CHANNELS],
    /// The console's hiss, per channel.
    hiss: [Noise; CHANNELS],
    /// Makeup, smoothed.
    makeup: Smoothed,
    /// Output trim, smoothed.
    output: Smoothed,
    /// The auto-fade, dB.
    fade_db: f64,
    /// The fade's step per sample, dB.
    fade_step: f64,
    /// The fade choice it was last at.
    fade_choice: usize,
    /// ⛔ The fed-back output, per channel and signed.
    last_out: [f64; CHANNELS],
    /// The last gain, dB.
    last_gain_db: f64,
    /// The deepest of the last block, for the trace.
    last_reduction_db: f64,
    /// The last block's readings.
    readings: [f32; READINGS],
    /// Samples run, for the release's re-solve.
    counter: u64,
    /// The rate it was prepared at.
    sample_rate: f64,
}

// `Wavelyne Bus Compressor`'s control indices, in panel order. ⛔ 0–8 are the controls it had
// before TASK-623, unchanged; the rest were appended.
/// Threshold.
pub(super) const THRESHOLD: usize = 0;
/// One of three fixed ratios.
pub(super) const RATIO: usize = 1;
/// Attack.
pub(super) const ATTACK: usize = 2;
/// One of four fixed releases, or Auto.
pub(super) const RELEASE: usize = 3;
/// Knee.
pub(super) const KNEE: usize = 4;
/// Sidechain high-pass.
pub(super) const SIDECHAIN_HPF: usize = 5;
/// The most reduction it will apply.
pub(super) const RANGE: usize = 6;
/// Dry/wet.
pub(super) const MIX: usize = 7;
/// Makeup.
pub(super) const MAKEUP: usize = 8;
/// ⛔ TASK-623 from here. The trim after everything.
pub(super) const OUTPUT: usize = 9;
/// Feed-forward or feed-back.
pub(super) const TOPOLOGY: usize = 10;
/// The auto-fade: off, out or in.
pub(super) const FADE: usize = 11;
/// How long the fade takes.
pub(super) const FADE_TIME: usize = 12;
/// The console's hiss and colour.
pub(super) const ANALOGUE: usize = 13;
/// Bus or mastering.
pub(super) const MODE: usize = 14;
/// The mastering mode's ratio.
pub(super) const MASTERING_RATIO: usize = 15;
/// The peak path's offset over the threshold.
pub(super) const PEAK_OFFSET: usize = 16;
/// The peak path's release.
pub(super) const PEAK_RELEASE: usize = 17;
/// The RMS path's release.
pub(super) const RMS_RELEASE: usize = 18;
/// The release following the depth, or running against it.
pub(super) const DEPTH_TIMING: usize = 19;
/// The shape the ratio leans along.
pub(super) const RATIO_SHAPE: usize = 20;
/// How far it leans.
pub(super) const RATIO_SHAPE_AMOUNT: usize = 21;
/// The key high-pass's slope.
pub(super) const SIDECHAIN_SLOPE: usize = 22;
/// How much the difference between the channels counts.
pub(super) const STEREO_SENSITIVITY: usize = 23;
/// What is compressed.
pub(super) const TARGET: usize = 24;
/// The low colour.
pub(super) const LOW_COLOUR: usize = 25;
/// The high colour.
pub(super) const HIGH_COLOUR: usize = 26;
/// Only what was taken away.
pub(super) const DELTA: usize = 27;
/// What the detector listens to.
pub(super) const TRIGGER: usize = 28;
/// How many controls in all.
#[cfg(test)]
pub(super) const COUNT: usize = 29;

/// ⛔ Where each of the eight readings sits.
pub mod reading {
    /// The level the gain computer last heard, dB (the RMS path's in the mastering mode).
    pub const DETECTOR_DB: usize = 0;
    /// The release in force, seconds (the auto release's, or the RMS path's).
    pub const RELEASE_S: usize = 1;
    /// The peak path's gain, dB.
    pub const PEAK_GAIN_DB: usize = 2;
    /// The RMS path's gain, dB.
    pub const RMS_GAIN_DB: usize = 3;
    /// The fade's gain, dB.
    pub const FADE_DB: usize = 4;
    /// The programme weight: `0.0` transient, `1.0` dense.
    pub const PROGRAMME: usize = 5;
    /// The ratio in force (the mastering ratio as the frequency leans it).
    pub const RATIO: usize = 6;
    /// The gain applied last, dB.
    pub const GAIN_DB: usize = 7;
}

/// `Wavelyne Bus Compressor`'s three ratios, in its selector's order.
const BUS_COMPRESSOR_RATIOS: [f64; 3] = [2.0, 4.0, 10.0];

/// ⛔ In feed-back, the knee each ratio gives the knob: the console's knee is set by its
/// ratio — softest at 2:1, firmest at 10:1.
const FEEDBACK_KNEE: [f64; 3] = [1.5, 1.0, 0.6];

/// `Wavelyne Bus Compressor`'s four fixed releases in seconds; the fifth position is Auto.
const BUS_COMPRESSOR_RELEASES: [f64; 4] = [0.1, 0.3, 0.6, 1.2];

/// ⛔ The auto release's two ends, seconds: the selector's own.
pub(super) const AUTO_FAST_S: f64 = 0.1;
/// …and its slow end.
pub(super) const AUTO_SLOW_S: f64 = 1.2;

/// How often a moving release is re-solved, in samples.
const RELEASE_EVERY: u64 = 16;
/// The fade's depth before it falls to silence, dB.
const FADE_FLOOR_DB: f64 = -80.0;
/// The RMS path's attack, times the peak path's (the attack knob).
const RMS_ATTACK_SCALE: f64 = 4.0;
/// How hard the analogue switch pushes its colour: the console's own level, no extra drive.
const ANALOGUE_DRIVE: f64 = 1.0;

/// The fade choices.
const FADE_OFF: usize = 0;
/// Fading out.
const FADE_OUT: usize = 1;
/// Fading in.
const FADE_IN: usize = 2;

/// ⛔ **A key high-pass gentler than 12 dB/oct** — TASK-623's 6 and 3 dB/oct (the reference's
/// relaxed-lows slopes), from the crate's one-pole: 6 dB/oct is the input less its low-pass;
/// 3 dB/oct is three first-order shelves of −6 dB, a quarter of the frequency apart — 6 dB every
/// two octaves.
#[derive(Clone, Copy, Debug, Default)]
struct GentleHighPass {
    /// The one-poles.
    poles: [OnePole; 3],
}

impl GentleHighPass {
    /// Point it at `freq_hz`.
    fn set(&mut self, freq_hz: f64, sample_rate: f64) {
        for (index, pole) in self.poles.iter_mut().enumerate() {
            let freq = freq_hz / 4.0f64.powi(i32::try_from(index).unwrap_or(0));
            pole.set_frequency(freq, sample_rate);
        }
    }

    /// Empty it.
    fn reset(&mut self) {
        for pole in &mut self.poles {
            pole.reset();
        }
    }

    /// One sample, at `slope` (1: 6 dB/oct, 2: 3 dB/oct).
    fn process(&mut self, x: f64, slope: usize) -> f64 {
        if slope == 1 {
            return x - self.poles[0].process(x);
        }
        let mut y = x;
        for pole in &mut self.poles {
            y = (-0.5f64).mul_add(pole.process(y), y);
        }
        y
    }
}

impl BusCompressor {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            sidechain: Sidechain::default(),
            slopes: [GentleHighPass::default(); CHANNELS],
            follower: Follower::new(Detection::Rms, 0.01, 0.3, 48_000.0),
            peak: Follower::new(Detection::Peak, 0.01, 0.05, 48_000.0),
            flat: Follower::new(Detection::Rms, 0.04, 0.3, 48_000.0),
            shaped: Follower::new(Detection::Rms, 0.04, 0.3, 48_000.0),
            shape_filters: [Svf::default(); 2],
            program: ProgramRelease::default(),
            analogue: [ColourStage::default(); CHANNELS],
            even: [EvenColour::default(); CHANNELS],
            hiss: core::array::from_fn(|channel| Noise::new(channel, "bus_compressor/hiss")),
            makeup: Smoothed::glide(1.0),
            output: Smoothed::glide(1.0),
            fade_db: 0.0,
            fade_step: 0.0,
            fade_choice: FADE_OFF,
            last_out: [0.0; CHANNELS],
            last_gain_db: 0.0,
            last_reduction_db: 0.0,
            readings: [0.0; READINGS],
            counter: 0,
            sample_rate: 48_000.0,
        }
    }

    /// ⛔ Where the fade starts for `choice`: out from unity, in from its floor.
    const fn fade_start(choice: usize) -> f64 {
        if choice == FADE_IN {
            FADE_FLOOR_DB - 1.0
        } else {
            0.0
        }
    }

    /// ⛔ **The release the bus mode's follower runs at**, seconds, for a release choice.
    fn bus_release(&self, choice: usize) -> f64 {
        BUS_COMPRESSOR_RELEASES
            .get(choice)
            .copied()
            .unwrap_or_else(|| release_between(self.program.weight(), AUTO_FAST_S, AUTO_SLOW_S))
    }

    /// ⛔ The frequency lean's two shape sections.
    fn shape_bands(shape: usize) -> [Band; 2] {
        let flat = Band::bell(1_000.0, 1.0, 0.0);
        match shape {
            1 => [Band::low_shelf(200.0, 0.7, 6.0), flat],
            2 => [Band::high_shelf(4_000.0, 0.7, 6.0), flat],
            3 => [Band::bell(1_000.0, 0.7, 6.0), flat],
            4 => [
                Band::bell(3_000.0, 0.5, 6.0),
                Band::low_shelf(100.0, 0.7, -6.0),
            ],
            _ => [flat, flat],
        }
    }

    /// ⛔ **The mastering ratio, leaned by frequency**: `1 + (ratio − 1) · 10^(amount · lean / 20)`,
    /// where `lean` (dB, ±6 at most) is how much louder the programme is through the shape
    /// than flat — so a shelf over the top makes bright material compress harder.
    #[must_use]
    pub(super) fn leaned_ratio(ratio: f64, amount: f64, lean_db: f64) -> f64 {
        let lean = lean_db.clamp(-6.0, 6.0) * amount.clamp(-1.0, 1.0);
        (ratio - 1.0).mul_add(10.0f64.powf(lean / 20.0), 1.0)
    }
}

impl StockDevice for BusCompressor {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn reduction_db(&self) -> Option<f64> {
        Some(self.last_reduction_db)
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        *out = self.readings;
        true
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        let sample_rate = crate::devices::usable_rate(sample_rate);
        self.sample_rate = sample_rate;
        self.follower = Follower::new(Detection::Rms, 0.01, 0.3, sample_rate);
        self.peak = Follower::new(Detection::Peak, 0.01, 0.05, sample_rate);
        self.flat = Follower::new(Detection::Rms, 0.04, 0.3, sample_rate);
        self.shaped = Follower::new(Detection::Rms, 0.04, 0.3, sample_rate);
        self.program.prepare(sample_rate);
        for colour in &mut self.even {
            colour.prepare(sample_rate);
        }
        for stage in &mut self.analogue {
            stage.configure(CircuitVoice::OptoSolid.mode(), sample_rate);
        }
        for hiss in &mut self.hiss {
            hiss.prepare(sample_rate);
        }
        self.makeup.prepare(sample_rate);
        self.output.prepare(sample_rate);
        self.reset();
        self.settle();
    }

    fn settle(&mut self) {
        self.makeup.jump(level::from_db(self.params.get(MAKEUP)));
        self.output.jump(level::from_db(self.params.get(OUTPUT)));
        let choice = self.params.index_at(FADE);
        self.fade_choice = choice;
        self.fade_db = Self::fade_start(choice);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.sidechain.reset();
        for slope in &mut self.slopes {
            slope.reset();
        }
        for follower in [
            &mut self.follower,
            &mut self.peak,
            &mut self.flat,
            &mut self.shaped,
        ] {
            follower.reset();
        }
        for filter in &mut self.shape_filters {
            filter.reset();
        }
        self.program.reset();
        for stage in &mut self.analogue {
            stage.reset();
        }
        for colour in &mut self.even {
            colour.reset();
        }
        for hiss in &mut self.hiss {
            hiss.reset();
        }
        self.fade_choice = self.params.index_at(FADE);
        self.fade_db = Self::fade_start(self.fade_choice);
        self.last_out = [0.0; CHANNELS];
        self.last_gain_db = 0.0;
        self.last_reduction_db = 0.0;
        self.readings = [0.0; READINGS];
        self.counter = 0;
    }

    fn takes_key(&self) -> bool {
        true
    }

    fn process(&mut self, block: &mut Block<'_>) {
        self.run(block, None);
    }

    fn process_keyed(&mut self, block: &mut Block<'_>, key: [&[f64]; CHANNELS]) {
        self.run(block, Some(key));
    }
}

impl BusCompressor {
    /// ⛔⛔ **One block.** The audio thread: nothing allocated.
    #[allow(clippy::too_many_lines)]
    fn run(&mut self, block: &mut Block<'_>, key: Option<[&[f64]; CHANNELS]>) {
        let rate = self.sample_rate;
        let threshold = self.params.get(THRESHOLD);
        let ratio_choice = self.params.index_at(RATIO);
        let ratio = BUS_COMPRESSOR_RATIOS
            .get(ratio_choice)
            .copied()
            .unwrap_or(4.0);
        let feedback = self.params.index_at(TOPOLOGY) == 1;
        let mut knee = self.params.get(KNEE);
        if feedback {
            knee *= FEEDBACK_KNEE.get(ratio_choice).copied().unwrap_or(1.0);
        }
        let range = self.params.get(RANGE);
        let mix = self.params.get(MIX) / 100.0;
        let release_choice = self.params.index_at(RELEASE);
        let automatic = release_choice >= BUS_COMPRESSOR_RELEASES.len();
        let attack_s = self.params.get(ATTACK) / 1_000.0;
        let mastering = self.params.index_at(MODE) == 1;
        let mastering_ratio = self.params.get(MASTERING_RATIO);
        let peak_offset = self.params.get(PEAK_OFFSET);
        let peak_offset_max = self
            .params
            .spec()
            .params
            .get(PEAK_OFFSET)
            .map_or(24.0, |param| param.max);
        let rms_on = peak_offset > 0.0;
        let peak_on = peak_offset < peak_offset_max;
        let peak_release_s = self.params.get(PEAK_RELEASE) / 1_000.0;
        let rms_release_s = self.params.get(RMS_RELEASE) / 1_000.0;
        let depth_timing = self.params.get(DEPTH_TIMING) / 100.0;
        let shape = self.params.index_at(RATIO_SHAPE);
        let lean_amount = self.params.get(RATIO_SHAPE_AMOUNT) / 100.0;
        let leaning = mastering && shape > 0 && lean_amount != 0.0;
        let slope = self.params.index_at(SIDECHAIN_SLOPE);
        let sensitivity = self.params.get(STEREO_SENSITIVITY) / 100.0;
        let target = self.params.index_at(TARGET);
        let low_colour = self.params.on(LOW_COLOUR);
        let high_colour = self.params.on(HIGH_COLOUR);
        let analogue = self.params.on(ANALOGUE);
        let delta = self.params.on(DELTA);
        let keyed = self.params.index_at(TRIGGER) == 1;
        let fade = self.params.index_at(FADE);
        if fade != self.fade_choice {
            // ⛔ Off abandons the fade at once; out and in carry on from where it is.
            self.fade_choice = fade;
            if fade == FADE_OFF {
                self.fade_db = 0.0;
            }
        }
        let fade_time = self.params.get(FADE_TIME).max(0.001);
        self.fade_step = -FADE_FLOOR_DB / (fade_time * rate);

        let hpf = self.params.get(SIDECHAIN_HPF);
        self.sidechain.set(hpf, None, rate);
        for gentle in &mut self.slopes {
            gentle.set(hpf, rate);
        }
        if leaning {
            for (filter, band) in self.shape_filters.iter_mut().zip(Self::shape_bands(shape)) {
                filter.set(band, rate);
            }
        }
        self.makeup.set(level::from_db(self.params.get(MAKEUP)));
        self.output.set(level::from_db(self.params.get(OUTPUT)));

        // The followers' times. ⛔ A fixed release is set per block; a moving one (Auto, and
        // everything in the mastering mode) is re-solved on the sample count alone, every 16
        // samples from the first — at a block's edge it would be solved from the state of that
        // moment, and the output would depend on how the host splits the stream.
        if !mastering && !automatic {
            let release = self.bus_release(release_choice);
            self.follower.set_times(attack_s, release, rate);
        }

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        let mut deepest = 0.0_f64;
        let mut peak_gain = 0.0;
        let mut rms_gain = 0.0;
        let mut detector_db = level::SILENCE_DB;
        let mut ratio_now = if mastering { mastering_ratio } else { ratio };
        for index in 0..frames {
            let makeup = self.makeup.advance();
            let output = self.output.advance();
            let inputs = [finite(left[index]), finite(right[index])];
            let source = match key {
                Some([key_left, key_right]) if keyed => [
                    finite(key_left.get(index).copied().unwrap_or(0.0)),
                    finite(key_right.get(index).copied().unwrap_or(0.0)),
                ],
                _ if feedback => self.last_out,
                _ => inputs,
            };
            // ⛔ One detector, both channels — see the module note. ⛔ Filtered per channel
            // before it is rectified (CRD9; see `Sidechain`).
            let filtered = if slope == 0 {
                self.sidechain.filter(source)
            } else {
                [
                    self.slopes[0].process(source[0], slope),
                    self.slopes[1].process(source[1], slope),
                ]
            };
            let [f_left, f_right] = filtered;
            let mid = 0.5 * (f_left + f_right);
            let side = 0.5 * (f_left - f_right);
            let sensed = match target {
                1 | 2 => mid.abs(),
                3 => side.abs(),
                4 => f_left.abs(),
                5 => f_right.abs(),
                _ => (1.0 - sensitivity)
                    .mul_add(mid.abs(), sensitivity * f_left.abs().max(f_right.abs())),
            };
            let compressing = self.last_gain_db < -0.5;
            self.program.process(sensed, compressing);
            let resolve = self.counter.is_multiple_of(RELEASE_EVERY);
            self.counter = self.counter.wrapping_add(1);

            let mut reduction = if mastering {
                if resolve {
                    let depth = (-self.last_gain_db).max(0.0);
                    let timing = depth_timing.mul_add(depth / 12.0, 1.0).clamp(0.25, 4.0);
                    let weight = self.program.weight();
                    self.follower.set_times(
                        attack_s * RMS_ATTACK_SCALE,
                        rms_release_s * timing,
                        rate,
                    );
                    // ⛔ The peak path lets go faster on clicky material.
                    self.peak.set_times(
                        attack_s,
                        peak_release_s * timing * 0.5f64.mul_add(weight, 0.5),
                        rate,
                    );
                }
                let mut ratio_in_force = mastering_ratio;
                if leaning {
                    let flat = self.flat.process(mid);
                    let first = self.shape_filters[0].process(mid);
                    let through = self.shape_filters[1].process(first);
                    let shaped = self.shaped.process(through);
                    let lean = if flat > 1e-6 {
                        level::to_db(shaped) - level::to_db(flat)
                    } else {
                        0.0
                    };
                    ratio_in_force = Self::leaned_ratio(mastering_ratio, lean_amount, lean);
                }
                ratio_now = ratio_in_force;
                let rms_db = level::to_db(self.follower.process(sensed));
                let peak_db = level::to_db(self.peak.process(sensed));
                detector_db = rms_db;
                let from_rms = if rms_on {
                    gain_reduction_db(rms_db, threshold, ratio_in_force, knee)
                } else {
                    0.0
                };
                let from_peak = if peak_on {
                    gain_reduction_db(peak_db, threshold + peak_offset, ratio_in_force, knee)
                } else {
                    0.0
                };
                rms_gain = from_rms;
                peak_gain = from_peak;
                from_rms.min(from_peak)
            } else {
                if automatic && resolve {
                    let release = release_between(self.program.weight(), AUTO_FAST_S, AUTO_SLOW_S);
                    self.follower.set_times(attack_s, release, rate);
                }
                let envelope = self.follower.process(sensed);
                let level_db = level::to_db(envelope);
                detector_db = level_db;
                gain_reduction_db(level_db, threshold, ratio, knee)
            };
            // ⚠ Range caps how much it will ever take off, which is what makes a bus
            // compressor safe to leave running.
            reduction = reduction.max(-range);
            self.last_gain_db = reduction;
            deepest = deepest.min(reduction);
            let gain = level::from_db(reduction);

            // ⛔ The auto-fade.
            match self.fade_choice {
                FADE_OUT => self.fade_db = (self.fade_db - self.fade_step).max(FADE_FLOOR_DB - 1.0),
                FADE_IN => self.fade_db = (self.fade_db + self.fade_step).min(0.0),
                _ => {}
            }
            let faded = if self.fade_db < FADE_FLOOR_DB {
                0.0
            } else {
                level::from_db(self.fade_db)
            };

            // ⛔ The gain on what the Target names.
            let mid_in = 0.5 * (inputs[0] + inputs[1]);
            let side_in = 0.5 * (inputs[0] - inputs[1]);
            let compressed = match target {
                1 => [mid_in * gain, mid_in * gain],
                2 => [
                    mid_in.mul_add(gain, side_in),
                    mid_in.mul_add(gain, -side_in),
                ],
                3 => [
                    side_in.mul_add(gain, mid_in),
                    (-side_in).mul_add(gain, mid_in),
                ],
                4 => [inputs[0] * gain, inputs[1]],
                5 => [inputs[0], inputs[1] * gain],
                _ => [inputs[0] * gain, inputs[1] * gain],
            };
            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let dry = inputs[channel];
                let mut shaped = compressed[channel];
                if analogue {
                    shaped = self.analogue[channel].process(shaped, ANALOGUE_DRIVE, 0.0);
                }
                shaped = self.even[channel].process(shaped, low_colour, high_colour);
                let wet = shaped * makeup;
                self.last_out[channel] = wet;
                let mut out = if delta {
                    dry - shaped
                } else {
                    mix.mul_add(wet - dry, dry)
                };
                if analogue {
                    out += self.hiss[channel].process(out, 1);
                }
                lane[index] = out * output * faded;
            }
        }
        self.last_reduction_db = deepest;
        #[allow(clippy::cast_possible_truncation)]
        {
            self.readings[reading::DETECTOR_DB] = detector_db as f32;
            self.readings[reading::RELEASE_S] = if mastering {
                rms_release_s as f32
            } else {
                self.bus_release(release_choice) as f32
            };
            self.readings[reading::PEAK_GAIN_DB] = peak_gain as f32;
            self.readings[reading::RMS_GAIN_DB] = rms_gain as f32;
            self.readings[reading::FADE_DB] = self.fade_db.max(FADE_FLOOR_DB) as f32;
            self.readings[reading::PROGRAMME] = self.program.weight() as f32;
            self.readings[reading::RATIO] = ratio_now as f32;
            self.readings[reading::GAIN_DB] = self.last_gain_db as f32;
        }
    }
}

/// ⛔ A sample the detector can hold: anything not finite is silence.
fn finite(sample: f64) -> f64 {
    if sample.is_finite() {
        sample
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::Context;
    use crate::registry;
    use crate::testing::{magnitude_at, render, render_stereo, sine, GATE_RATE};

    const RATE: f64 = GATE_RATE;

    fn bus(saved: &[(usize, f64)]) -> Box<dyn StockDevice> {
        registry::build_with("bus_compressor", saved, RATE, 512).expect("it builds")
    }

    /// `device` one frame at a time: the output and the readings after each frame.
    fn trace(device: &mut dyn StockDevice, input: &[f64]) -> (Vec<f64>, Vec<[f32; READINGS]>) {
        let mut out = Vec::with_capacity(input.len());
        let mut readings = Vec::with_capacity(input.len());
        for sample in input {
            let mut l = [*sample];
            let mut r = [*sample];
            let mut block = Block {
                lanes: [&mut l, &mut r],
                notes: &[],
                context: Context {
                    sample_rate: RATE,
                    rolling: true,
                    ..Context::default()
                },
            };
            device.process(&mut block);
            out.push(l[0]);
            let mut read = [0.0; READINGS];
            device.readings(&mut read);
            readings.push(read);
        }
        (out, readings)
    }

    fn steady_gain(device: &mut dyn StockDevice, level_db: f64, freq_hz: f64) -> f64 {
        let input = sine(freq_hz, level::from_db(level_db), 96_000, RATE);
        let output = render(device, &input, 480);
        level::to_db(
            magnitude_at(&output[48_000..], freq_hz, RATE)
                / magnitude_at(&input[48_000..], freq_hz, RATE),
        )
    }

    /// ⛔ **The bus compressor as it was before TASK-623**, at a fixed release.
    struct Before {
        values: [f64; 9],
        sidechain: Sidechain,
        follower: Follower,
        makeup: Smoothed,
    }

    impl Before {
        fn new(saved: &[(usize, f64)]) -> Self {
            let spec = registry::find("bus_compressor").expect("in the roster");
            let mut values = [0.0; 9];
            for (index, value) in values.iter_mut().enumerate() {
                *value = spec.params[index].default;
            }
            for (index, value) in saved {
                values[*index] = spec.params[*index].clamp(*value);
            }
            let mut makeup = Smoothed::glide(1.0);
            makeup.prepare(RATE);
            makeup.jump(level::from_db(values[MAKEUP]));
            Self {
                values,
                sidechain: Sidechain::default(),
                follower: Follower::new(Detection::Rms, 0.01, 0.3, RATE),
                makeup,
            }
        }

        fn process(&mut self, left: &mut [f64], right: &mut [f64]) {
            let v = self.values;
            let ratio = BUS_COMPRESSOR_RATIOS[v[RATIO].round() as usize];
            let mix = v[MIX] / 100.0;
            let release = BUS_COMPRESSOR_RELEASES[v[RELEASE].round() as usize];
            self.follower.set_times(v[ATTACK] / 1_000.0, release, RATE);
            self.sidechain.set(v[SIDECHAIN_HPF], None, RATE);
            self.makeup.set(level::from_db(v[MAKEUP]));
            for index in 0..left.len() {
                let makeup = self.makeup.advance();
                let inputs = [left[index], right[index]];
                let sensed = self.sidechain.sense(inputs);
                let envelope = self.follower.process(sensed);
                let reduction =
                    gain_reduction_db(level::to_db(envelope), v[THRESHOLD], ratio, v[KNEE])
                        .max(-v[RANGE]);
                let gain = level::from_db(reduction);
                for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                    let dry = inputs[channel];
                    let wet = dry * gain * makeup;
                    lane[index] = mix.mul_add(wet - dry, dry);
                }
            }
        }
    }

    #[test]
    fn an_old_project_at_a_fixed_release_sounds_as_it_did_to_the_bit() {
        // ⛔ Back-compat. ⚠ Only the Auto position changed (TASK-623: a release of our own,
        // and an attack that now answers its knob there too); every fixed release is the
        // compressor it was.
        let (left, right) = crate::testing::host_signal(24_000);
        for saved in [
            vec![(RELEASE, 1.0)],
            vec![
                (RELEASE, 2.0),
                (THRESHOLD, -30.0),
                (RATIO, 2.0),
                (ATTACK, 0.3),
                (KNEE, 0.0),
                (SIDECHAIN_HPF, 120.0),
                (RANGE, 9.0),
                (MIX, 70.0),
                (MAKEUP, 4.0),
            ],
        ] {
            let mut device = bus(&saved);
            let mut before = Before::new(&saved);
            let (new_left, new_right) = render_stereo(device.as_mut(), &left, &right, 480);
            let (mut old_left, mut old_right) = (left.clone(), right.clone());
            for (l, r) in old_left.chunks_mut(480).zip(old_right.chunks_mut(480)) {
                before.process(l, r);
            }
            for (new, old) in new_left
                .iter()
                .zip(&old_left)
                .chain(new_right.iter().zip(&old_right))
            {
                assert_eq!(new.to_bits(), old.to_bits(), "{saved:?}");
            }
        }
    }

    /// The time constant of `values` relaxing towards `towards`, from where it has half its
    /// way left to where it has a tenth, in seconds.
    #[allow(clippy::cast_precision_loss)]
    fn tail_constant(values: &[f64], towards: f64) -> f64 {
        let start = values[0] - towards;
        let first = values
            .iter()
            .position(|v| (v - towards).abs() <= 0.5 * start.abs())
            .expect("half way");
        let second = values
            .iter()
            .position(|v| (v - towards).abs() <= 0.1 * start.abs())
            .expect("nine tenths of the way");
        (second - first) as f64
            / ((values[first] - towards) / (values[second] - towards)).ln()
            / RATE
    }

    #[test]
    fn the_auto_release_follows_its_programme_dependent_curve() {
        // ⛔ TASK-623's Verify. A dense passage held over the threshold for three seconds, and
        // a short run of drum-like hits: each lets go on the constant its weight gives
        // (`release_between(weight, 0.1 s, 1.2 s)`), measured on the detector to 5 %, and the
        // dense passage weighs far slower than the hits.
        let dense: Vec<f64> = sine(220.0, 0.5, 144_000, RATE);
        let hits: Vec<f64> = (0..12_000)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let t = (n % 3_000) as f64 / RATE;
                0.9 * (core::f64::consts::TAU * 120.0 * t).sin() * (-t / 0.008).exp()
            })
            .collect();
        let mut weights = Vec::new();
        for programme in [&dense, &hits] {
            let mut device = bus(&[(THRESHOLD, -30.0), (RATIO, 2.0), (ATTACK, 1.0)]);
            let mut input = programme.clone();
            let stop = input.len();
            input.extend(vec![0.0; 192_000]);
            let (_, readings) = trace(device.as_mut(), &input);
            let weight = f64::from(readings[stop - 1][reading::PROGRAMME]);
            let expected = release_between(weight, AUTO_FAST_S, AUTO_SLOW_S);
            let envelope: Vec<f64> = readings[stop + 480..]
                .iter()
                .map(|read| level::from_db(f64::from(read[reading::DETECTOR_DB])))
                .collect();
            let measured = tail_constant(&envelope, 0.0);
            assert!(
                (measured / expected - 1.0).abs() < 0.05,
                "weight {weight:.3}: released in {measured:.3} s, its curve says {expected:.3} s"
            );
            weights.push(weight);
        }
        assert!(
            weights[0] > weights[1] + 0.3,
            "the dense passage weighed {:.2} and the hits {:.2}",
            weights[0],
            weights[1]
        );
    }

    #[test]
    fn the_attack_answers_its_knob_in_the_auto_position_too() {
        // ⛔ The old auto position smoothed the reduction itself, so its attack was 100 ms
        // whatever the knob said. A 0.1 ms attack now grabs a step within a few milliseconds.
        let mut device = bus(&[(THRESHOLD, -30.0), (RATIO, 2.0), (ATTACK, 0.1)]);
        let mut input = vec![0.0; 4_800];
        input.extend(sine(1_000.0, 0.5, 4_800, RATE));
        let mut gains = Vec::new();
        for chunk in input.chunks(48) {
            let _ = render(device.as_mut(), chunk, 48);
            gains.push(device.reduction_db().unwrap_or(0.0));
        }
        // 10 ms after the step: most of the 10:1… of the 2:1's reduction is in.
        let settled = gains[gains.len() - 1];
        assert!(
            gains[110] < 0.8 * settled,
            "{:.2} of {settled:.2}",
            gains[110]
        );
    }

    #[test]
    fn the_mastering_mode_has_a_peak_path_and_an_rms_path_each_with_its_release() {
        let burst = |peak_release: f64, rms_release: f64, offset: f64| {
            let mut device = bus(&[
                (MODE, 1.0),
                (THRESHOLD, -30.0),
                (MASTERING_RATIO, 4.0),
                (PEAK_OFFSET, offset),
                (PEAK_RELEASE, peak_release),
                (RMS_RELEASE, rms_release),
                (ATTACK, 1.0),
            ]);
            let mut input = sine(500.0, 0.5, 24_000, RATE);
            input.extend(vec![0.0; 24_000]);
            let (_, readings) = trace(device.as_mut(), &input);
            readings
        };
        // A quick peak path and a slow RMS path: 200 ms after, the peak path has let go.
        let quick_peak = burst(20.0, 2_000.0, 6.0);
        let after = &quick_peak[24_000 + 9_600];
        assert!(f64::from(after[reading::PEAK_GAIN_DB]) > -0.5);
        assert!(f64::from(after[reading::RMS_GAIN_DB]) < -3.0);
        // …and the other way about.
        let quick_rms = burst(2_000.0, 60.0, 6.0);
        let after = &quick_rms[24_000 + 9_600];
        assert!(f64::from(after[reading::RMS_GAIN_DB]) > -0.5);
        assert!(f64::from(after[reading::PEAK_GAIN_DB]) < -3.0);
        // ⛔ Each end of the offset switches a path off.
        let peak_only = burst(50.0, 300.0, 0.0);
        assert!(peak_only.iter().all(|r| r[reading::RMS_GAIN_DB] == 0.0));
        assert!(peak_only[20_000][reading::PEAK_GAIN_DB] < -3.0);
        let rms_only = burst(50.0, 300.0, 24.0);
        assert!(rms_only.iter().all(|r| r[reading::PEAK_GAIN_DB] == 0.0));
    }

    #[test]
    fn the_ratio_leans_with_the_frequency_it_is_asked_to() {
        assert!((BusCompressor::leaned_ratio(3.0, 0.0, 6.0) - 3.0).abs() < 1e-12);
        assert!(
            (BusCompressor::leaned_ratio(3.0, 1.0, 6.0) - (1.0 + 2.0 * 10.0f64.powf(0.3))).abs()
                < 1e-12
        );
        // A high shelf, all the way: a bright tone is compressed harder than a dark one at the
        // same level, where flat they are compressed alike.
        let at = |amount: f64, freq_hz: f64| {
            let mut device = bus(&[
                (MODE, 1.0),
                (THRESHOLD, -30.0),
                (MASTERING_RATIO, 3.0),
                (PEAK_OFFSET, 24.0),
                (RATIO_SHAPE, 2.0),
                (RATIO_SHAPE_AMOUNT, amount),
                (KNEE, 0.0),
            ]);
            steady_gain(device.as_mut(), -6.0, freq_hz)
        };
        let flat = (at(0.0, 200.0), at(0.0, 8_000.0));
        assert!((flat.0 - flat.1).abs() < 0.3, "flat: {flat:?}");
        let leaned = (at(100.0, 200.0), at(100.0, 8_000.0));
        assert!(leaned.1 < leaned.0 - 2.0, "leaned: {leaned:?}");
    }

    #[test]
    fn depth_timing_slows_a_deep_release_or_speeds_it() {
        let left_after = |timing: f64| {
            // ⚠ 21 dB over at 7:1: 18 off, inside the range, so the release is seen whole.
            let mut device = bus(&[
                (MODE, 1.0),
                (THRESHOLD, -30.0),
                (MASTERING_RATIO, 7.0),
                (PEAK_OFFSET, 24.0),
                (RMS_RELEASE, 300.0),
                (DEPTH_TIMING, timing),
            ]);
            let mut input = sine(500.0, 0.5, 24_000, RATE);
            input.extend(vec![0.0; 24_000]);
            let (_, readings) = trace(device.as_mut(), &input);
            f64::from(readings[24_000 + 14_400][reading::GAIN_DB])
        };
        let plain = left_after(0.0);
        assert!(
            left_after(100.0) < plain - 1.0,
            "slower: {:.2} against {plain:.2}",
            left_after(100.0)
        );
        assert!(
            left_after(-100.0) > plain + 1.0,
            "faster: {:.2} against {plain:.2}",
            left_after(-100.0)
        );
    }

    #[test]
    fn the_fade_goes_out_comes_back_and_is_abandoned_at_once() {
        let tone = sine(1_000.0, 0.5, 96_000, RATE);
        let mut out_device = bus(&[
            (FADE, 1.0),
            (FADE_TIME, 1.0),
            (RATIO, 0.0),
            (THRESHOLD, 0.0),
        ]);
        let out = render(out_device.as_mut(), &tone, 480);
        assert!(
            out[50_000..].iter().all(|x| *x == 0.0),
            "it never went quiet"
        );
        // ⛔ Straight in decibels: half way through, half way down to its −80 dB floor.
        let half = magnitude_at(&out[23_760..24_240], 1_000.0, RATE);
        assert!(
            (level::to_db(half / 0.5) - -40.0).abs() < 1.0,
            "half way through the fade it was {:.1} dB down",
            level::to_db(half / 0.5)
        );
        let mut in_device = bus(&[(FADE, 2.0), (FADE_TIME, 1.0), (THRESHOLD, 0.0)]);
        let back = render(in_device.as_mut(), &tone, 480);
        assert!(back[..400].iter().all(|x| *x == 0.0), "it began loud");
        let late = magnitude_at(&back[60_000..], 1_000.0, RATE);
        assert!(
            (late - 0.5).abs() < 1e-6,
            "it did not come back to unity: {late}"
        );
        // Off abandons it on the next block.
        out_device.set_param(FADE, 0.0);
        let abandoned = render(out_device.as_mut(), &tone[..4_800], 480);
        assert!(magnitude_at(&abandoned[960..], 1_000.0, RATE) > 0.49);
    }

    #[test]
    fn the_target_compresses_only_what_it_names() {
        let left = sine(1_000.0, 0.5, 48_000, RATE);
        let right = sine(700.0, 0.5, 48_000, RATE);
        let (_, untouched) = render_stereo(
            bus(&[(TARGET, 4.0), (THRESHOLD, -30.0), (RATIO, 2.0)]).as_mut(),
            &left,
            &right,
            480,
        );
        assert_eq!(untouched, right, "the left target moved the right");
        let (squeezed, _) = render_stereo(
            bus(&[(TARGET, 4.0), (THRESHOLD, -30.0), (RATIO, 2.0)]).as_mut(),
            &left,
            &right,
            480,
        );
        assert!(magnitude_at(&squeezed[24_000..], 1_000.0, RATE) < 0.1);
        // A pure side signal: no reduction where only the mid is heard (sensitivity 0).
        let negative: Vec<f64> = left.iter().map(|x| -x).collect();
        let (out, _) = render_stereo(
            bus(&[(STEREO_SENSITIVITY, 0.0), (THRESHOLD, -30.0), (RATIO, 2.0)]).as_mut(),
            &left,
            &negative,
            480,
        );
        assert!((magnitude_at(&out[24_000..], 1_000.0, RATE) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn feedback_softens_the_curve_and_the_key_drives_it() {
        let ff = steady_gain(
            bus(&[(THRESHOLD, -30.0), (RATIO, 2.0), (RELEASE, 1.0)]).as_mut(),
            -6.0,
            1_000.0,
        );
        let fb = steady_gain(
            bus(&[
                (THRESHOLD, -30.0),
                (RATIO, 2.0),
                (RELEASE, 1.0),
                (TOPOLOGY, 1.0),
            ])
            .as_mut(),
            -6.0,
            1_000.0,
        );
        assert!(
            fb > ff + 3.0,
            "feed-back {fb:.2} against feed-forward {ff:.2}"
        );
        // The key: a quiet input ducked by a loud key, only when the Trigger says Key.
        let quiet = sine(1_000.0, 0.01, 48_000, RATE);
        let loud = sine(1_000.0, 0.7, 48_000, RATE);
        for (trigger, ducked) in [(1.0, true), (0.0, false)] {
            let mut device = bus(&[(TRIGGER, trigger), (THRESHOLD, -30.0), (RATIO, 2.0)]);
            let (mut l, mut r) = (quiet.clone(), quiet.clone());
            for at in (0..quiet.len()).step_by(480) {
                let mut block = Block {
                    lanes: [&mut l[at..at + 480], &mut r[at..at + 480]],
                    notes: &[],
                    context: Context::default(),
                };
                device.process_keyed(&mut block, [&loud[at..at + 480], &loud[at..at + 480]]);
            }
            let reduction = device.reduction_db().unwrap_or(0.0);
            assert_eq!(
                reduction < -10.0,
                ducked,
                "trigger {trigger}: {reduction:.2}"
            );
        }
    }

    #[test]
    fn the_gentle_key_high_passes_have_their_slopes() {
        let response = |slope: usize, freq_hz: f64| {
            let mut filter = GentleHighPass::default();
            filter.set(400.0, RATE);
            let input = sine(freq_hz, 0.5, 96_000, RATE);
            let out: Vec<f64> = input.iter().map(|x| filter.process(*x, slope)).collect();
            level::to_db(magnitude_at(&out[48_000..], freq_hz, RATE) / 0.5)
        };
        // Six per octave two octaves down, give or take the corner.
        let six = response(1, 100.0) - response(1, 3_200.0);
        assert!(
            (six - -12.3).abs() < 1.0,
            "6 dB/oct: {six:.2} two octaves down"
        );
        // Three per octave over four octaves.
        let three = response(2, 25.0) - response(2, 400.0);
        assert!(
            (three - -12.0).abs() < 2.5,
            "3 dB/oct: {three:.2} four octaves down"
        );
    }

    #[test]
    fn the_colours_delta_and_analogue_switch_do_what_they_say() {
        let (left, right) = crate::testing::host_signal(24_000);
        let base = [(THRESHOLD, -30.0), (RATIO, 2.0), (RELEASE, 1.0)];
        let mut delta = base.to_vec();
        delta.push((DELTA, 1.0));
        let (wet, _) = render_stereo(bus(&base).as_mut(), &left, &right, 480);
        let (taken, _) = render_stereo(bus(&delta).as_mut(), &left, &right, 480);
        for (index, input) in left.iter().enumerate() {
            assert!(
                (wet[index] + taken[index] - input).abs() < 1e-12,
                "the delta did not null"
            );
        }
        // The low colour: even harmonics on a bass tone.
        let mut low = bus(&[(LOW_COLOUR, 1.0), (RATIO, 0.0), (THRESHOLD, 0.0)]);
        let bass = sine(100.0, 0.7, 48_000, RATE);
        let out = render(low.as_mut(), &bass, 480);
        let second = level::to_db(
            magnitude_at(&out[24_000..], 200.0, RATE) / magnitude_at(&out[24_000..], 100.0, RATE),
        );
        assert!(
            second > -50.0,
            "the low colour made {second:.1} dB of second harmonic"
        );
        // The analogue switch hisses only while something passes.
        let mut analogue = bus(&[(ANALOGUE, 1.0)]);
        assert!(render(analogue.as_mut(), &[0.0; 4_800], 480)
            .iter()
            .all(|x| *x == 0.0));
    }

    #[test]
    fn it_does_not_depend_on_how_the_host_splits_the_stream() {
        let (left, right) = crate::testing::host_signal(24_000);
        for saved in [
            vec![(THRESHOLD, -30.0)],
            vec![
                (MODE, 1.0),
                (THRESHOLD, -30.0),
                (RATIO_SHAPE, 4.0),
                (RATIO_SHAPE_AMOUNT, 70.0),
                (DEPTH_TIMING, 50.0),
            ],
            vec![
                (TOPOLOGY, 1.0),
                (SIDECHAIN_SLOPE, 2.0),
                (TARGET, 2.0),
                (THRESHOLD, -30.0),
            ],
            vec![
                (ANALOGUE, 1.0),
                (LOW_COLOUR, 1.0),
                (HIGH_COLOUR, 1.0),
                (FADE, 1.0),
                (FADE_TIME, 1.0),
            ],
            vec![
                (STEREO_SENSITIVITY, 30.0),
                (TARGET, 1.0),
                (DELTA, 1.0),
                (THRESHOLD, -30.0),
            ],
        ] {
            let (block, worst) =
                crate::testing::block_size_deviation("bus_compressor", &saved, &left, &right)
                    .expect("built");
            assert!(
                worst < 1e-9,
                "{saved:?}: {block}-frame blocks differed by {worst:e}"
            );
        }
    }
}
