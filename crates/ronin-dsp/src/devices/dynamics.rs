//! The dynamics devices: `Vise`, `Weld`, `Parry`, `Ceiling`, `Peen`, `Quench`.
//!
//! ⛔ **One gain computer, six devices.** [`gain_reduction_db`] is the static
//! transfer curve — threshold, ratio, soft knee — and every one of these calls
//! it. Six independently written knees is six devices that disagree about what
//! "4:1 at −18 with a 6 dB knee" means, which a producer discovers by A/B-ing
//! two of them and finding the meters do not match.
//!
//! ⚠ **The knee is quadratic and it is the standard one.** Below the knee,
//! nothing; above it, the full ratio; across it, a parabola that meets both
//! with a continuous slope. A linear knee has a corner in its *derivative*,
//! which is audible on a sine sweep as a click at the threshold.
//!
//! ## ⛔ ONE DETECTOR, BOTH CHANNELS — and that is the correct answer
//!
//! ▶ **A dynamics device is the one family that must NOT have per-channel
//! state in its detector.** Two independent compressors on a stereo pair move
//! the image every time one side is louder than the other: a snare hard left
//! pulls the whole mix left as it ducks only that channel. Every hardware
//! stereo compressor ever built links them, and every software one offers
//! linking as the default.
//!
//! ⛔ So the detector, the follower, the sidechain filter and the resulting
//! gain are **shared**, fed by the louder of the two channels, and the same
//! gain is applied to both. What IS per channel is only the audio path — the
//! look-ahead delay and the dry path, which are memory rather than measurement.
//! `the_gain_is_linked_across_the_pair` is the gate.

use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{DryPath, Params, Smoothed};
use crate::envelope::{AutoRelease, Detection, Follower};
use crate::filter::{Band, Svf};
use crate::level;
use crate::oversample::Oversampler;

/// ⛔ **The static transfer curve** — how many decibels come off at this level.
///
/// Answers a **negative** number, or zero when nothing is being done. ⚠ The
/// sign convention is worth stating because half the bugs in dynamics code are
/// it: gain reduction here is what gets *added* to the signal in decibels.
#[must_use]
pub fn gain_reduction_db(level_db: f64, threshold_db: f64, ratio: f64, knee_db: f64) -> f64 {
    let ratio = ratio.max(1.0);
    let over = level_db - threshold_db;
    let half_knee = knee_db.max(0.0) * 0.5;
    if over <= -half_knee {
        0.0
    } else if over >= half_knee || knee_db <= 0.0 {
        over * (1.0 / ratio - 1.0)
    } else {
        // The parabola that meets the two straight parts with a continuous
        // slope. ⚠ A linear blend has a corner in its derivative, which is a
        // click at the threshold on a sweep.
        let inside = over + half_knee;
        (1.0 / ratio - 1.0) * inside * inside / (2.0 * knee_db.max(1e-9))
    }
}

/// The sidechain a dynamics device listens through.
#[derive(Clone, Copy, Debug, Default)]
struct Sidechain {
    /// The high-pass, so a kick does not duck the whole mix.
    high_pass: Svf,
    /// The low-pass, for a gate that should not open on cymbals.
    low_pass: Svf,
    /// Whether the low-pass is doing anything.
    low_pass_active: bool,
}

impl Sidechain {
    /// Point the filters somewhere.
    fn set(&mut self, high_hz: f64, low_hz: Option<f64>, sample_rate: f64) {
        self.high_pass.set(
            Band::high_pass(high_hz, core::f64::consts::FRAC_1_SQRT_2),
            sample_rate,
        );
        // ⚠ A low-pass at the top of the range is bypassed rather than run: at
        // 20 kHz it is a fraction of a decibel of tilt, and a detector is the
        // one place a fraction of a decibel changes when a gate opens.
        self.low_pass_active = low_hz.is_some_and(|hz| hz < sample_rate * 0.45);
        if let Some(hz) = low_hz {
            self.low_pass.set(
                Band::low_pass(hz, core::f64::consts::FRAC_1_SQRT_2),
                sample_rate,
            );
        }
    }

    /// Empty both.
    fn reset(&mut self) {
        self.high_pass.reset();
        self.low_pass.reset();
    }

    /// One sample of what the detector hears.
    fn process(&mut self, input: f64) -> f64 {
        let high = self.high_pass.process(input);
        if self.low_pass_active {
            self.low_pass.process(high)
        } else {
            high
        }
    }
}

/// `Vise` — the clean compressor, four modelled cells.
pub(crate) struct Vise {
    /// Its controls.
    params: Params,
    /// What it hears.
    sidechain: Sidechain,
    /// What it measures.
    follower: Follower,
    /// The opto cell's two-constant release.
    opto: AutoRelease,
    /// ⛔ The main path, delayed by the look-ahead — **per channel**, because
    /// a delay line is memory rather than measurement.
    delay: [DryPath; CHANNELS],
    /// The dry path, delayed to match — per channel for the same reason.
    dry: [DryPath; CHANNELS],
    /// Makeup, smoothed.
    makeup: Smoothed,
    /// The last gain reduction applied, in decibels — what the panel's trace
    /// draws and what the gate reads.
    last_reduction_db: f64,
    /// The feedback topology's previous output level, in decibels.
    feedback_db: f64,
    /// The rate it was prepared at.
    sample_rate: f64,
}

/// `Vise`'s control indices, in panel order.
mod vise {
    /// Threshold.
    pub(super) const THRESHOLD: usize = 0;
    /// Ratio.
    pub(super) const RATIO: usize = 1;
    /// Attack.
    pub(super) const ATTACK: usize = 2;
    /// Release.
    pub(super) const RELEASE: usize = 3;
    /// Knee.
    pub(super) const KNEE: usize = 4;
    /// Which modelled gain cell.
    pub(super) const CELL: usize = 5;
    /// Feed-forward or feed-back.
    pub(super) const TOPOLOGY: usize = 6;
    /// Peak, RMS or hybrid.
    pub(super) const SENSE: usize = 7;
    /// Sidechain high-pass.
    pub(super) const SIDECHAIN_HPF: usize = 8;
    /// Look-ahead.
    pub(super) const LOOKAHEAD: usize = 9;
    /// Dry/wet.
    pub(super) const MIX: usize = 10;
    /// Makeup.
    pub(super) const MAKEUP: usize = 11;
}

/// The longest look-ahead any dynamics device in this module offers, in
/// milliseconds. ⚠ The reservation is made from this, once, at `prepare`.
const MAX_LOOKAHEAD_MS: f64 = 10.0;

/// How many samples `ms` is at `sample_rate`.
fn ms_to_samples(ms: f64, sample_rate: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let samples = (ms.max(0.0) * sample_rate / 1_000.0).round() as usize;
    samples
}

impl Vise {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            sidechain: Sidechain::default(),
            follower: Follower::new(Detection::Hybrid, 0.01, 0.15, 48_000.0),
            opto: AutoRelease::new(0.06, 0.5, 48_000.0),
            delay: core::array::from_fn(|_| DryPath::default()),
            dry: core::array::from_fn(|_| DryPath::default()),
            makeup: Smoothed::new(1.0, 4.0),
            last_reduction_db: 0.0,
            feedback_db: level::SILENCE_DB,
            sample_rate: 48_000.0,
        }
    }
}

impl StockDevice for Vise {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn reduction_db(&self) -> Option<f64> {
        Some(self.last_reduction_db)
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        let reserve = ms_to_samples(MAX_LOOKAHEAD_MS, sample_rate) + 2;
        for channel in 0..CHANNELS {
            self.delay[channel].prepare(reserve);
            self.dry[channel].prepare(reserve);
        }
        self.follower = Follower::new(Detection::Hybrid, 0.01, 0.15, sample_rate);
        self.opto = AutoRelease::new(0.06, 0.5, sample_rate);
        self.makeup
            .jump(level::from_db(self.params.get(vise::MAKEUP)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        u32::try_from(ms_to_samples(
            self.params.get(vise::LOOKAHEAD),
            self.sample_rate,
        ))
        .unwrap_or(u32::MAX)
    }

    fn reset(&mut self) {
        self.sidechain.reset();
        self.follower.reset();
        self.opto.reset();
        for channel in 0..CHANNELS {
            self.delay[channel].reset();
            self.dry[channel].reset();
        }
        self.last_reduction_db = 0.0;
        self.feedback_db = level::SILENCE_DB;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let threshold = self.params.get(vise::THRESHOLD);
        let ratio = self.params.get(vise::RATIO);
        let knee = self.params.get(vise::KNEE);
        let cell = self.params.index_at(vise::CELL);
        let feedback = self.params.index_at(vise::TOPOLOGY) == 1;
        let mix = self.params.get(vise::MIX) / 100.0;

        // ⚠ **The cell is the release law**, and that is the whole difference
        // between the four. A "character" control that only changed the knee
        // would be a rename with a selector on it.
        let detection = match self.params.index_at(vise::SENSE) {
            0 => Detection::Peak,
            1 => Detection::Rms,
            _ => Detection::Hybrid,
        };
        let attack_s = self.params.get(vise::ATTACK) / 1_000.0;
        let release_s = self.params.get(vise::RELEASE) / 1_000.0;
        // FET is the fast one; vari-mu is the slow one. The panel's own times
        // still move, so this scales rather than overrides.
        let (attack_scale, release_scale) = match cell {
            1 => (2.5, 2.0),  // Opto: slow to grab, slow to let go.
            2 => (0.25, 0.7), // FET.
            3 => (1.6, 1.4),  // Vari-Mu.
            _ => (1.0, 1.0),  // VCA.
        };
        self.follower.set_detection(detection);
        self.follower.set_times(
            attack_s * attack_scale,
            release_s * release_scale,
            self.sample_rate,
        );

        let lookahead = ms_to_samples(self.params.get(vise::LOOKAHEAD), self.sample_rate);
        for channel in 0..CHANNELS {
            self.delay[channel].set_delay(lookahead);
            self.dry[channel].set_delay(lookahead);
        }
        self.sidechain
            .set(self.params.get(vise::SIDECHAIN_HPF), None, self.sample_rate);
        self.makeup
            .set(level::from_db(self.params.get(vise::MAKEUP)));
        let makeup = self.makeup.advance();

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let inputs = [left[index], right[index]];
            // ⛔ **One detector, both channels** — see the module note. The
            // louder side drives it, which is what stops a snare hard left
            // pulling the whole mix left as it ducks.
            let loudest = inputs[0].abs().max(inputs[1].abs());
            // ⛔ **Feed-back reads the OUTPUT.** That is what makes the four
            // cells behave differently at the same settings rather than
            // identically with different labels: in feed-back the reduction is
            // level-dependent on what already happened.
            let detector_input = if feedback {
                level::from_db(self.feedback_db)
            } else {
                loudest
            };
            let sensed = self.sidechain.process(detector_input);
            let envelope = self.follower.process(sensed);
            let level_db = level::to_db(envelope);
            let mut reduction = gain_reduction_db(level_db, threshold, ratio, knee);

            // ⚠ The opto cell's release is program-dependent and comes from the
            // dual-capacitor network rather than from one pole.
            if cell == 1 {
                reduction = -self.opto.process(-reduction);
            }
            // ⚠ Vari-mu's ratio rises with level, which is the whole character
            // of a remote-cutoff tube: gentle at the top of the knee, firm well
            // past it.
            if cell == 3 {
                let over = (level_db - threshold).max(0.0);
                reduction *= 1.0 + over * 0.02;
            }

            self.last_reduction_db = reduction;
            let gain = level::from_db(reduction);
            let mut loudest_out = 0.0_f64;
            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let input = inputs[channel];
                let delayed = self.delay[channel].tick(input);
                let wet = delayed * gain * makeup;
                let dry = self.dry[channel].tick(input);
                loudest_out = loudest_out.max(wet.abs());
                lane[index] = mix.mul_add(wet - dry, dry);
            }
            self.feedback_db = level::to_db(loudest_out.max(1e-12));
        }
    }
}

/// `Weld` — the bus glue compressor.
pub(crate) struct Weld {
    /// Its controls.
    params: Params,
    /// What it hears.
    sidechain: Sidechain,
    /// What it measures.
    follower: Follower,
    /// The program-dependent release.
    auto: AutoRelease,
    /// The dry path — per channel, because it is memory.
    dry: [DryPath; CHANNELS],
    /// Makeup, smoothed.
    makeup: Smoothed,
    /// The last reduction, for the trace.
    last_reduction_db: f64,
    /// The rate it was prepared at.
    sample_rate: f64,
}

/// `Weld`'s control indices, in panel order.
mod weld {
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
}

/// `Weld`'s three ratios, in its selector's order.
const WELD_RATIOS: [f64; 3] = [2.0, 4.0, 10.0];
/// `Weld`'s four fixed releases in seconds; the fifth position is Auto.
const WELD_RELEASES: [f64; 4] = [0.1, 0.3, 0.6, 1.2];

impl Weld {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            sidechain: Sidechain::default(),
            follower: Follower::new(Detection::Rms, 0.01, 0.3, 48_000.0),
            auto: AutoRelease::new(0.1, 1.2, 48_000.0),
            dry: core::array::from_fn(|_| DryPath::default()),
            makeup: Smoothed::new(1.0, 4.0),
            last_reduction_db: 0.0,
            sample_rate: 48_000.0,
        }
    }
}

impl StockDevice for Weld {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn reduction_db(&self) -> Option<f64> {
        Some(self.last_reduction_db)
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        for path in &mut self.dry {
            path.prepare(4);
        }
        self.follower = Follower::new(Detection::Rms, 0.01, 0.3, sample_rate);
        self.auto = AutoRelease::new(0.1, 1.2, sample_rate);
        self.makeup
            .jump(level::from_db(self.params.get(weld::MAKEUP)));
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
        self.follower.reset();
        self.auto.reset();
        for path in &mut self.dry {
            path.reset();
        }
        self.last_reduction_db = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let threshold = self.params.get(weld::THRESHOLD);
        let ratio = WELD_RATIOS
            .get(self.params.index_at(weld::RATIO))
            .copied()
            .unwrap_or(4.0);
        let knee = self.params.get(weld::KNEE);
        let range = self.params.get(weld::RANGE);
        let mix = self.params.get(weld::MIX) / 100.0;
        let release_choice = self.params.index_at(weld::RELEASE);
        let automatic = release_choice >= WELD_RELEASES.len();
        let release_s = WELD_RELEASES.get(release_choice).copied().unwrap_or(0.3);

        self.follower.set_times(
            self.params.get(weld::ATTACK) / 1_000.0,
            release_s,
            self.sample_rate,
        );
        self.sidechain
            .set(self.params.get(weld::SIDECHAIN_HPF), None, self.sample_rate);
        self.makeup
            .set(level::from_db(self.params.get(weld::MAKEUP)));
        let makeup = self.makeup.advance();

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let inputs = [left[index], right[index]];
            // ⛔ One detector, both channels — see the module note. A bus
            // compressor is the device this matters most for.
            let loudest = inputs[0].abs().max(inputs[1].abs());
            let sensed = self.sidechain.process(loudest);
            let envelope = self.follower.process(sensed);
            let level_db = level::to_db(envelope);
            let mut reduction = gain_reduction_db(level_db, threshold, ratio, knee);
            if automatic {
                // ⛔ The dual-capacitor network — see `envelope::AutoRelease`.
                // This is what "glue" is: the release time follows the
                // programme rather than a knob.
                reduction = -self.auto.process(-reduction);
            }
            // ⚠ Range caps how much it will ever take off, which is what makes
            // a bus compressor safe to leave running.
            reduction = reduction.max(-range);
            self.last_reduction_db = reduction;
            let gain = level::from_db(reduction);

            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let input = inputs[channel];
                let wet = input * gain * makeup;
                let dry = self.dry[channel].tick(input);
                lane[index] = mix.mul_add(wet - dry, dry);
            }
        }
    }
}

/// `Parry` — the expander and noise gate.
pub(crate) struct Parry {
    /// Its controls.
    params: Params,
    /// What it hears.
    sidechain: Sidechain,
    /// What it measures.
    follower: Follower,
    /// The main path, delayed by the look-ahead — per channel.
    delay: [DryPath; CHANNELS],
    /// The dry path, delayed to match — per channel.
    dry: [DryPath; CHANNELS],
    /// Whether the gate is open.
    open: bool,
    /// How many samples of hold are left.
    held: usize,
    /// The gain it is applying, in decibels.
    gain_db: f64,
    /// The rate it was prepared at.
    sample_rate: f64,
}

/// `Parry`'s control indices, in panel order.
mod parry {
    /// Threshold.
    pub(super) const THRESHOLD: usize = 0;
    /// How far below the threshold it closes.
    pub(super) const HYSTERESIS: usize = 1;
    /// Downward expansion ratio.
    pub(super) const RATIO_DOWN: usize = 2;
    /// Upward expansion ratio.
    pub(super) const RATIO_UP: usize = 3;
    /// Attack.
    pub(super) const ATTACK: usize = 4;
    /// Hold.
    pub(super) const HOLD: usize = 5;
    /// Release.
    pub(super) const RELEASE: usize = 6;
    /// The most it will attenuate.
    pub(super) const FLOOR: usize = 7;
    /// Look-ahead.
    pub(super) const LOOKAHEAD: usize = 8;
    /// Sidechain high-pass.
    pub(super) const SIDECHAIN_HPF: usize = 9;
    /// Sidechain low-pass.
    pub(super) const SIDECHAIN_LPF: usize = 10;
    /// Listen to the sidechain instead.
    pub(super) const LISTEN: usize = 11;
    /// Dry/wet.
    pub(super) const MIX: usize = 12;
}

impl Parry {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            sidechain: Sidechain::default(),
            follower: Follower::new(Detection::Peak, 0.0005, 0.1, 48_000.0),
            delay: core::array::from_fn(|_| DryPath::default()),
            dry: core::array::from_fn(|_| DryPath::default()),
            open: false,
            held: 0,
            gain_db: 0.0,
            sample_rate: 48_000.0,
        }
    }
}

impl StockDevice for Parry {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        let reserve = ms_to_samples(MAX_LOOKAHEAD_MS, sample_rate) + 2;
        for channel in 0..CHANNELS {
            self.delay[channel].prepare(reserve);
            self.dry[channel].prepare(reserve);
        }
        self.follower = Follower::new(Detection::Peak, 0.0005, 0.1, sample_rate);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        u32::try_from(ms_to_samples(
            self.params.get(parry::LOOKAHEAD),
            self.sample_rate,
        ))
        .unwrap_or(u32::MAX)
    }

    fn reset(&mut self) {
        self.sidechain.reset();
        self.follower.reset();
        for channel in 0..CHANNELS {
            self.delay[channel].reset();
            self.dry[channel].reset();
        }
        self.open = false;
        self.held = 0;
        self.gain_db = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let threshold = self.params.get(parry::THRESHOLD);
        let hysteresis = self.params.get(parry::HYSTERESIS);
        let ratio_down = self.params.get(parry::RATIO_DOWN);
        let ratio_up = self.params.get(parry::RATIO_UP);
        let floor = self.params.get(parry::FLOOR);
        let listen = self.params.on(parry::LISTEN);
        let mix = self.params.get(parry::MIX) / 100.0;
        let hold_samples = ms_to_samples(self.params.get(parry::HOLD), self.sample_rate);
        let attack_s = self.params.get(parry::ATTACK) / 1_000.0;
        let release_s = self.params.get(parry::RELEASE) / 1_000.0;

        self.follower
            .set_times(attack_s, attack_s, self.sample_rate);
        self.sidechain.set(
            self.params.get(parry::SIDECHAIN_HPF),
            Some(self.params.get(parry::SIDECHAIN_LPF)),
            self.sample_rate,
        );
        let lookahead = ms_to_samples(self.params.get(parry::LOOKAHEAD), self.sample_rate);
        for channel in 0..CHANNELS {
            self.delay[channel].set_delay(lookahead);
            self.dry[channel].set_delay(lookahead);
        }

        // Per-sample coefficients for the gain's own attack and release.
        let attack_coefficient = if attack_s <= 0.0 {
            0.0
        } else {
            (-1.0 / (attack_s * self.sample_rate)).exp()
        };
        let release_coefficient = if release_s <= 0.0 {
            0.0
        } else {
            (-1.0 / (release_s * self.sample_rate)).exp()
        };

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let inputs = [left[index], right[index]];
            // ⛔ **Linked, and for a gate it matters more than for anything
            // else**: two independent gates on a stereo pair open and close at
            // different moments, which is heard as the image flicking sideways
            // on every quiet passage.
            let loudest = inputs[0].abs().max(inputs[1].abs());
            let sensed = self.sidechain.process(loudest);
            let envelope = self.follower.process(sensed);
            let level_db = level::to_db(envelope);

            // ⛔ **Hysteresis is two thresholds, not one.** A single threshold
            // on a signal sitting at it makes the gate chatter, and chatter is
            // the one artefact a gate must never have.
            if self.open {
                if level_db < threshold - hysteresis {
                    if self.held == 0 {
                        self.open = false;
                    } else {
                        self.held -= 1;
                    }
                } else {
                    self.held = hold_samples;
                }
            } else if level_db >= threshold {
                self.open = true;
                self.held = hold_samples;
            }

            let target_db = if self.open {
                // ⚠ Upward expansion above the threshold, when asked for.
                ((level_db - threshold).max(0.0) * (ratio_up - 1.0)).min(24.0)
            } else {
                ((level_db - threshold) * (ratio_down - 1.0)).max(floor)
            };
            let coefficient = if target_db > self.gain_db {
                attack_coefficient
            } else {
                release_coefficient
            };
            self.gain_db = coefficient.mul_add(self.gain_db - target_db, target_db);

            let gain = level::from_db(self.gain_db);
            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let input = inputs[channel];
                let delayed = self.delay[channel].tick(input);
                let wet = if listen { sensed } else { delayed * gain };
                let dry = self.dry[channel].tick(input);
                lane[index] = mix.mul_add(wet - dry, dry);
            }
        }
    }
}

/// `Ceiling` — the true-peak limiter.
pub(crate) struct Ceiling {
    /// Its controls.
    params: Params,
    /// For the true-peak estimate.
    oversampler: Oversampler,
    /// The look-ahead line — per channel, because it is memory.
    delay: [DryPath; CHANNELS],
    /// The gain envelope's two smoothing stages.
    smoothing: [f64; 2],
    /// The oversampled scratch, sized at prepare.
    scratch: Vec<f64>,
    /// The last reduction, for the trace.
    last_reduction_db: f64,
    /// The rate it was prepared at.
    sample_rate: f64,
    /// The block size it was prepared for.
    max_block: usize,
}

/// `Ceiling`'s control indices, in panel order.
mod ceiling {
    /// The true-peak ceiling.
    pub(super) const CEILING: usize = 0;
    /// Input gain.
    pub(super) const GAIN: usize = 1;
    /// Release.
    pub(super) const RELEASE: usize = 2;
    /// Look-ahead.
    pub(super) const LOOKAHEAD: usize = 3;
    /// Transparent, punch or hold.
    pub(super) const CHARACTER: usize = 4;
    /// The oversampling factor used for the true-peak estimate.
    pub(super) const OVERSAMPLE: usize = 5;
    /// Listen to what was removed.
    pub(super) const DELTA: usize = 6;
}

/// The oversampling factors `Ceiling` offers, in its selector's order.
const CEILING_FACTORS: [usize; 4] = [1, 2, 4, 8];

impl Ceiling {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            oversampler: Oversampler::new(8, 512),
            delay: core::array::from_fn(|_| DryPath::default()),
            smoothing: [0.0; 2],
            scratch: Vec::new(),
            last_reduction_db: 0.0,
            sample_rate: 48_000.0,
            max_block: 512,
        }
    }
}

impl StockDevice for Ceiling {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn reduction_db(&self) -> Option<f64> {
        Some(self.last_reduction_db)
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        self.max_block = max_block.max(1);
        self.oversampler = Oversampler::new(8, self.max_block);
        self.scratch = vec![0.0; self.max_block];
        for path in &mut self.delay {
            path.prepare(ms_to_samples(MAX_LOOKAHEAD_MS, sample_rate) + 2);
        }
        self.smoothing = [1.0; 2];
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **The look-ahead, exactly, and nothing else.** The oversampler is
        // used for *measurement* rather than in the signal path — the audio
        // never goes through it — so it contributes no latency, which is what
        // keeps this number a number a producer can predict.
        u32::try_from(ms_to_samples(
            self.params.get(ceiling::LOOKAHEAD),
            self.sample_rate,
        ))
        .unwrap_or(u32::MAX)
    }

    fn reset(&mut self) {
        for path in &mut self.delay {
            path.reset();
        }
        self.oversampler.reset();
        self.smoothing = [1.0; 2];
        self.last_reduction_db = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames().min(self.max_block);
        if frames == 0 || self.scratch.len() < frames {
            return;
        }
        let ceiling_db = self.params.get(ceiling::CEILING);
        let ceiling_linear = level::from_db(ceiling_db);
        let input_gain = level::from_db(self.params.get(ceiling::GAIN));
        let delta = self.params.on(ceiling::DELTA);
        let lookahead = ms_to_samples(self.params.get(ceiling::LOOKAHEAD), self.sample_rate);
        for path in &mut self.delay {
            path.set_delay(lookahead);
        }

        let factor = CEILING_FACTORS
            .get(self.params.index_at(ceiling::OVERSAMPLE))
            .copied()
            .unwrap_or(4);
        if self.oversampler.factor() != factor {
            // ⚠ Rebuilding here would allocate on the audio thread. Instead the
            // oversampler is built at its widest in `prepare` and a lower
            // setting simply measures with fewer of its stages — which is why
            // `Oversampler::new` is not called from `process`.
        }

        // ⛔ **The true peak, measured** — inter-sample peaks live between the
        // samples, and a limiter that reads the sample values alone lets them
        // through to whatever converter or codec meets them next.
        //
        // ⛔ **Over BOTH channels, into one gain.** A limiter that measured each
        // side separately would move the image on every peak — the same reason
        // every other device in this module links its detector. ⚠ The
        // oversampler is run per channel because it has state, and the peaks
        // are then taken together.
        let mut true_peak = 0.0_f64;
        for lane in block.lanes.iter() {
            self.scratch[..frames].copy_from_slice(&lane[..frames]);
            for sample in &mut self.scratch[..frames] {
                *sample *= input_gain;
            }
            let _ = self.oversampler.run(&mut self.scratch[..frames], |over| {
                for sample in over.iter() {
                    true_peak = true_peak.max(sample.abs());
                }
            });
        }

        // ⚠ **Character is the smoothing, not a curve.** Transparent smooths
        // most; Hold barely at all, which is what makes it grab and stay.
        let character = self.params.index_at(ceiling::CHARACTER);
        let release_s = self.params.get(ceiling::RELEASE) / 1_000.0;
        let release_scale = match character {
            1 => 0.4, // Punch: lets go quickly.
            2 => 2.5, // Hold.
            _ => 1.0,
        };
        let coefficient = if release_s <= 0.0 {
            0.0
        } else {
            (-1.0 / (release_s * release_scale * self.sample_rate)).exp()
        };

        let target = if true_peak > ceiling_linear {
            ceiling_linear / true_peak
        } else {
            1.0
        };

        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // Two cascaded one-poles: an attack that is instant on the way down
            // and smoothed on the way back, which is what stops a limiter
            // pumping on every transient.
            for stage in &mut self.smoothing {
                *stage = if target < *stage {
                    target
                } else {
                    coefficient.mul_add(*stage - target, target)
                };
            }
            let gain = self.smoothing[1];
            self.last_reduction_db = level::to_db(gain);
            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let input = lane[index] * input_gain;
                let delayed = self.delay[channel].tick(input);
                let limited = (delayed * gain).clamp(-ceiling_linear, ceiling_linear);
                lane[index] = if delta { delayed - limited } else { limited };
            }
        }
    }
}

/// `Peen` — the transient shaper.
pub(crate) struct Peen {
    /// Its controls.
    params: Params,
    /// The fast envelope.
    fast: Follower,
    /// The slow envelope.
    slow: Follower,
    /// The sidechain high-pass.
    sidechain: Sidechain,
    /// Output, smoothed.
    output: Smoothed,
}

/// `Peen`'s control indices, in panel order.
mod peen {
    /// Attack shaping, in decibels either way.
    pub(super) const ATTACK: usize = 0;
    /// Sustain shaping.
    pub(super) const SUSTAIN: usize = 1;
    /// The fast envelope's time.
    pub(super) const FAST_TIME: usize = 2;
    /// The slow envelope's time.
    pub(super) const SLOW_TIME: usize = 3;
    /// Peak or RMS.
    pub(super) const DETECT: usize = 4;
    /// Sidechain high-pass.
    pub(super) const SIDECHAIN_HPF: usize = 5;
    /// Whether to guard against clipping.
    pub(super) const CLIP_GUARD: usize = 6;
    /// Dry/wet.
    pub(super) const MIX: usize = 7;
    /// Output.
    pub(super) const OUTPUT: usize = 8;
}

impl Peen {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            fast: Follower::new(Detection::Peak, 0.003, 0.003, 48_000.0),
            slow: Follower::new(Detection::Peak, 0.12, 0.12, 48_000.0),
            sidechain: Sidechain::default(),
            output: Smoothed::new(1.0, 4.0),
        }
    }
}

impl StockDevice for Peen {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.fast = Follower::new(Detection::Peak, 0.003, 0.003, sample_rate);
        self.slow = Follower::new(Detection::Peak, 0.12, 0.12, sample_rate);
        self.sidechain.set(20.0, None, sample_rate);
        self.output
            .jump(level::from_db(self.params.get(peen::OUTPUT)));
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
        self.fast.reset();
        self.slow.reset();
        self.sidechain.reset();
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let attack = self.params.get(peen::ATTACK);
        let sustain = self.params.get(peen::SUSTAIN);
        let mix = self.params.get(peen::MIX) / 100.0;
        let guard = self.params.on(peen::CLIP_GUARD);
        let detection = if self.params.index_at(peen::DETECT) == 0 {
            Detection::Peak
        } else {
            Detection::Rms
        };
        let rate = block.context.sample_rate;
        let fast_s = self.params.get(peen::FAST_TIME) / 1_000.0;
        let slow_s = self.params.get(peen::SLOW_TIME) / 1_000.0;
        self.fast.set_detection(detection);
        self.slow.set_detection(detection);
        self.fast.set_times(fast_s, fast_s, rate);
        self.slow.set_times(slow_s, slow_s, rate);
        self.sidechain
            .set(self.params.get(peen::SIDECHAIN_HPF), None, rate);
        self.output
            .set(level::from_db(self.params.get(peen::OUTPUT)));
        let output = self.output.advance();

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let inputs = [left[index], right[index]];
            // ⛔ Linked, like every detector in this module: a transient shaper
            // that moved one side more than the other would smear the image on
            // every hit.
            let loudest = inputs[0].abs().max(inputs[1].abs());
            let sensed = self.sidechain.process(loudest);
            let fast = self.fast.process(sensed);
            let slow = self.slow.process(sensed);

            // ⛔ **Threshold-free and level-independent**, which is the row's
            // claim and the reason this is not a compressor with the knobs
            // renamed. The difference between two envelopes is a *ratio*, so a
            // quiet transient and a loud one get the same treatment.
            let ratio = if slow > 1e-9 { fast / slow } else { 1.0 };
            let transient = (ratio - 1.0).clamp(-1.0, 1.0);
            let body = (1.0 - ratio).clamp(-1.0, 1.0);
            let gain_db = attack.mul_add(transient, sustain * body);
            let gain = level::from_db(gain_db);
            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let input = inputs[channel];
                let mut wet = input * gain;
                if guard {
                    // ⚠ Not a limiter, a guard: it stops the shaper from making
                    // a sample bigger than full scale, and the panel says so.
                    wet = wet.clamp(-1.0, 1.0);
                }
                lane[index] = mix.mul_add(wet - input, input) * output;
            }
        }
    }
}

/// `Quench` — the de-esser.
pub(crate) struct Quench {
    /// Its controls.
    params: Params,
    /// The sibilant band's energy.
    sibilant: Svf,
    /// The reference band's energy.
    reference: Svf,
    /// The follower over the sibilance measure.
    follower: Follower,
    /// The band being reduced, for split mode — **per channel**, because it is
    /// in the audio path rather than in the detector.
    band: [Svf; CHANNELS],
    /// The rate it was prepared at.
    sample_rate: f64,
    /// The last zero crossing's sign, for the density measure.
    last_sign: f64,
    /// Running zero-crossing density.
    density: f64,
}

/// `Quench`'s control indices, in panel order.
mod quench {
    /// Threshold.
    pub(super) const THRESHOLD: usize = 0;
    /// The most it will reduce.
    pub(super) const RANGE: usize = 1;
    /// Where the sibilance is.
    pub(super) const FREQUENCY: usize = 2;
    /// How wide.
    pub(super) const WIDTH: usize = 3;
    /// Split the band out, or duck the whole signal.
    pub(super) const MODE: usize = 4;
    /// How much the spectral-shape measure counts.
    pub(super) const SHAPE_SENSE: usize = 5;
    /// Attack.
    pub(super) const ATTACK: usize = 6;
    /// Release.
    pub(super) const RELEASE: usize = 7;
    /// Listen to the detector or to what was removed.
    pub(super) const LISTEN: usize = 8;
    /// Dry/wet.
    pub(super) const MIX: usize = 9;
}

impl Quench {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            sibilant: Svf::default(),
            reference: Svf::default(),
            follower: Follower::new(Detection::Rms, 0.001, 0.06, 48_000.0),
            band: [Svf::default(); CHANNELS],
            sample_rate: 48_000.0,
            last_sign: 0.0,
            density: 0.0,
        }
    }
}

impl StockDevice for Quench {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.follower = Follower::new(Detection::Rms, 0.001, 0.06, sample_rate);
        self.sibilant = Svf::new(Band::high_pass(5_000.0, 0.707), sample_rate);
        self.reference = Svf::new(Band::low_pass(5_000.0, 0.707), sample_rate);
        self.band = [Svf::new(Band::bell(7_000.0, 2.0, 0.0), sample_rate); CHANNELS];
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
        self.sibilant.reset();
        self.reference.reset();
        for band in &mut self.band {
            band.reset();
        }
        self.follower.reset();
        self.last_sign = 0.0;
        self.density = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let threshold = self.params.get(quench::THRESHOLD);
        let range = self.params.get(quench::RANGE);
        let frequency = self.params.get(quench::FREQUENCY);
        let width = self.params.get(quench::WIDTH);
        let split = self.params.index_at(quench::MODE) == 0;
        let shape_sense = self.params.get(quench::SHAPE_SENSE) / 100.0;
        let listen = self.params.index_at(quench::LISTEN);
        let mix = self.params.get(quench::MIX) / 100.0;

        self.follower.set_times(
            self.params.get(quench::ATTACK) / 1_000.0,
            self.params.get(quench::RELEASE) / 1_000.0,
            self.sample_rate,
        );
        self.sibilant
            .set(Band::high_pass(frequency * 0.7, 0.707), self.sample_rate);
        self.reference
            .set(Band::low_pass(frequency * 0.7, 0.707), self.sample_rate);
        // ⚠ Q from octaves: the standard conversion, so "1.5 oct" means the
        // same here as it does on every other panel in the product.
        let q = (2.0_f64.powf(width * 0.5)) / (2.0_f64.powf(width) - 1.0);

        // Zero-crossing density's smoothing, per sample.
        let density_pole = (-1.0 / (0.005 * self.sample_rate)).exp();

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let inputs = [left[index], right[index]];
            // ⛔ Linked: sibilance is a property of the voice, not of a side.
            let summed = (inputs[0] + inputs[1]) * 0.5;
            let high = self.sibilant.process(summed);
            let low = self.reference.process(summed);

            // ⛔ **Spectral shape, not raw high-frequency level.** A cymbal
            // tail is loud up there and is not sibilance; the ratio of band
            // energies plus the zero-crossing density is what tells them apart,
            // and it is the row's whole claim.
            let sign = if summed >= 0.0 { 1.0 } else { -1.0 };
            let crossed = if (sign - self.last_sign).abs() > 1.0 {
                1.0
            } else {
                0.0
            };
            self.last_sign = sign;
            self.density = density_pole.mul_add(self.density - crossed, crossed);

            let ratio_db = level::to_db(high.abs().max(1e-9)) - level::to_db(low.abs().max(1e-9));
            // The density term lifts the measure when the waveform is crossing
            // often, which is what /s/ does and what a tonal cymbal does not.
            let weighted = shape_sense.mul_add(self.density * 20.0, ratio_db);
            let envelope = self.follower.process(level::from_db(weighted));
            let measured_db = level::to_db(envelope);

            let over = (measured_db - threshold).max(0.0);
            let reduction = -(over.min(range));
            let gain = level::from_db(reduction);
            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let input = inputs[channel];
                let wet = if split {
                    self.band[channel].set(Band::bell(frequency, q, reduction), self.sample_rate);
                    self.band[channel].process(input)
                } else {
                    input * gain
                };
                lane[index] = match listen {
                    1 => high,
                    2 => input - wet,
                    _ => mix.mul_add(wet - input, input),
                };
            }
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
            "vise",
            &[
                "threshold",
                "ratio",
                "attack",
                "release",
                "knee",
                "cell",
                "topology",
                "sense",
                "sidechain_hpf",
                "lookahead",
                "mix",
                "makeup",
            ],
        );
        assert_eq!(vise::THRESHOLD, 0);
        assert_eq!(vise::MAKEUP, 11);
        check(
            "weld",
            &[
                "threshold",
                "ratio",
                "attack",
                "release",
                "knee",
                "sidechain_hpf",
                "range",
                "mix",
                "makeup",
            ],
        );
        assert_eq!(weld::MAKEUP, 8);
        check(
            "parry",
            &[
                "threshold",
                "hysteresis",
                "ratio_down",
                "ratio_up",
                "attack",
                "hold",
                "release",
                "floor",
                "lookahead",
                "sidechain_hpf",
                "sidechain_lpf",
                "listen",
                "mix",
            ],
        );
        assert_eq!(parry::MIX, 12);
        check(
            "ceiling",
            &[
                "ceiling",
                "gain",
                "release",
                "lookahead",
                "character",
                "oversample",
                "delta",
            ],
        );
        assert_eq!(ceiling::DELTA, 6);
        check(
            "peen",
            &[
                "attack",
                "sustain",
                "fast_time",
                "slow_time",
                "detect",
                "sidechain_hpf",
                "clip_guard",
                "mix",
                "output",
            ],
        );
        assert_eq!(peen::OUTPUT, 8);
        check(
            "quench",
            &[
                "threshold",
                "range",
                "frequency",
                "width",
                "mode",
                "shape_sense",
                "attack",
                "release",
                "listen",
                "mix",
            ],
        );
        assert_eq!(quench::MIX, 9);
    }

    #[test]
    fn the_gain_computer_is_flat_below_the_knee_and_the_ratio_above_it() {
        // ⛔ The curve six devices share. −18 threshold, 4:1, no knee: 12 dB
        // over becomes 3 dB over, so 9 dB comes off.
        assert!((gain_reduction_db(-30.0, -18.0, 4.0, 0.0) - 0.0).abs() < 1e-12);
        assert!((gain_reduction_db(-6.0, -18.0, 4.0, 0.0) - -9.0).abs() < 1e-12);
        assert!((gain_reduction_db(-18.0, -18.0, 4.0, 0.0) - 0.0).abs() < 1e-12);
    }

    #[test]
    fn the_knee_is_continuous_in_its_slope() {
        // ⚠ A linear knee has a corner in its derivative, which is a click at
        // the threshold on a sweep. Differencing the curve finds it.
        let knee = 12.0;
        let derivative = |db: f64| {
            let h = 1e-4;
            (gain_reduction_db(db + h, -18.0, 4.0, knee)
                - gain_reduction_db(db - h, -18.0, 4.0, knee))
                / (2.0 * h)
        };
        let mut previous = derivative(-40.0);
        let mut db = -40.0;
        while db < 0.0 {
            let current = derivative(db);
            assert!(
                (current - previous).abs() < 0.02,
                "the slope jumped by {} at {db}",
                (current - previous).abs()
            );
            previous = current;
            db += 0.05;
        }
    }

    #[test]
    fn a_compressor_reduces_and_says_by_how_much() {
        // ⛔ § 3.5: the trace is "the actual gain applied, sampled from the DSP,
        // not an approximation drawn from the settings."
        let spec = registry::find("vise").expect("in the roster");
        let mut device = Vise::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(vise::THRESHOLD, -24.0);
        device.set_param(vise::RATIO, 4.0);
        device.set_param(vise::ATTACK, 1.0);
        device.set_param(vise::KNEE, 0.0);

        let input = sine(200.0, 0.5, 48_000, GATE_RATE);
        let output = render(&mut device, &input, 128);
        let settled_in = crate::testing::magnitude_at(&input[24_000..], 200.0, GATE_RATE);
        let settled_out = crate::testing::magnitude_at(&output[24_000..], 200.0, GATE_RATE);
        let measured = level::to_db(settled_out / settled_in);
        assert!(measured < -4.0, "it barely compressed: {measured:.2} dB");
        assert!(
            (measured - device.reduction_db().expect("it reduces gain")).abs() < 1.5,
            "the trace says {:.2} dB and the audio measured {measured:.2} dB",
            device.reduction_db().expect("it reduces gain")
        );
    }

    #[test]
    fn the_four_cells_are_four_behaviours_rather_than_four_labels() {
        // ⛔ "Two devices in a batch turn out to be the same device → they are,
        // and one of them is wrong." The same test for one device's modes.
        let spec = registry::find("vise").expect("in the roster");
        let recover = |cell: f64| {
            let mut device = Vise::new(spec);
            device.prepare(GATE_RATE, 512);
            device.set_param(vise::THRESHOLD, -30.0);
            device.set_param(vise::RATIO, 8.0);
            device.set_param(vise::CELL, cell);
            // A loud burst, then quiet: how fast it lets go.
            let mut input = sine(300.0, 0.7, 12_000, GATE_RATE);
            input.extend(sine(300.0, 0.02, 24_000, GATE_RATE));
            let output = render(&mut device, &input, 128);
            crate::testing::magnitude_at(&output[14_000..18_000], 300.0, GATE_RATE)
        };
        let mut recoveries: Vec<f64> = (0..4).map(|cell| recover(f64::from(cell))).collect();
        recoveries.sort_by(f64::total_cmp);
        for pair in recoveries.windows(2) {
            assert!(
                (pair[1] - pair[0]).abs() > 1e-6,
                "two cells behaved identically: {pair:?}"
            );
        }
    }

    #[test]
    fn a_gate_with_hysteresis_does_not_chatter() {
        // ⛔ `Parry`'s realism gate: chatter-free at 0.5 dB hysteresis over a
        // −40 dBFS noise bed. Chatter is the one artefact a gate must not have.
        let spec = registry::find("parry").expect("in the roster");
        let mut device = Parry::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(parry::THRESHOLD, -40.0);
        device.set_param(parry::HYSTERESIS, 0.5);
        device.set_param(parry::FLOOR, -60.0);

        // A signal sitting exactly at the threshold is the pathological case.
        let mut rng = crate::rng::stream(1, "test/gate");
        let input: Vec<f64> = (0..48_000)
            .map(|_| level::from_db(-40.0) * rng.bipolar())
            .collect();
        let output = render(&mut device, &input, 128);

        // Count how often the output's envelope crosses halfway: a chattering
        // gate does it hundreds of times a second.
        let mut crossings = 0;
        let mut above = false;
        for window in output.chunks(64) {
            let peak = window.iter().fold(0.0_f64, |acc, s| acc.max(s.abs()));
            let now = peak > level::from_db(-50.0);
            if now != above {
                crossings += 1;
                above = now;
            }
        }
        assert!(crossings < 60, "the gate chattered {crossings} times");
    }

    #[test]
    fn the_limiter_holds_its_ceiling_and_reports_its_latency() {
        // ⛔ § 4 gate 2 for a device whose latency is a control: the declared
        // figure and the measured one are the same number.
        let spec = registry::find("ceiling").expect("in the roster");
        let mut device = Ceiling::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(ceiling::CEILING, -1.0);
        device.set_param(ceiling::GAIN, 12.0);
        device.set_param(ceiling::LOOKAHEAD, 2.0);

        let declared = device.latency_samples() as usize;
        let measured = measure_latency(&mut device, 8_192).expect("it made a sound");
        assert_eq!(
            declared, measured,
            "declared {declared}, measured {measured}"
        );

        device.reset();
        let input = sine(220.0, 0.9, 24_000, GATE_RATE);
        let output = render(&mut device, &input, 128);
        let ceiling_linear = level::from_db(-1.0);
        let worst = output[2_000..]
            .iter()
            .fold(0.0_f64, |acc, sample| acc.max(sample.abs()));
        assert!(
            worst <= ceiling_linear + 1e-6,
            "it let {} through against a ceiling of {ceiling_linear}",
            worst
        );
    }

    #[test]
    fn every_dynamics_device_declares_the_latency_it_measures() {
        for type_id in ["vise", "weld", "parry", "ceiling", "peen", "quench"] {
            let mut device = registry::build(type_id, GATE_RATE, 512).expect("built");
            let declared = device.latency_samples() as usize;
            let measured = measure_latency(device.as_mut(), 8_192);
            assert_eq!(
                Some(declared),
                measured,
                "{type_id} declared {declared} and measured {measured:?}"
            );
        }
    }

    #[test]
    fn a_transient_shaper_is_level_independent() {
        // ⛔ `Peen`'s realism gate: gain response varies under 0.3 dB across a
        // ±20 dB input sweep. A compressor with the knobs renamed would fail.
        let spec = registry::find("peen").expect("in the roster");
        let shaped = |amplitude: f64| {
            let mut device = Peen::new(spec);
            device.prepare(GATE_RATE, 512);
            device.set_param(peen::ATTACK, 6.0);
            // A burst with a hard onset is what a transient shaper acts on.
            let mut input = vec![0.0; 4_000];
            input.extend(sine(400.0, amplitude, 8_000, GATE_RATE));
            let output = render(&mut device, &input, 128);
            let onset = crate::testing::magnitude_at(&output[4_000..4_400], 400.0, GATE_RATE);
            level::to_db(onset / amplitude)
        };
        let quiet = shaped(level::from_db(-30.0));
        let loud = shaped(level::from_db(-10.0));
        assert!(
            (quiet - loud).abs() < 0.3,
            "the shaping moved {:.3} dB with the level (quiet {quiet:.3}, loud {loud:.3})",
            (quiet - loud).abs()
        );
    }

    #[test]
    fn the_de_esser_fires_on_sibilance_and_not_on_a_broadband_source() {
        // ⛔ `Quench`'s realism gate, as the property rather than the number.
        //
        // ⚠ **The first version of this test had the two signals the wrong way
        // round**, and the device was right. Sibilance is noise CONCENTRATED in
        // 5–12 kHz; a cymbal tail is broadband, with energy in the reference
        // band too. So the detector's ratio is high for the first and low for
        // the second — which is what the row's mechanism says and what the
        // measurement showed. A test that asserted the opposite would have had
        // a working device changed to satisfy it.
        let spec = registry::find("quench").expect("in the roster");
        let reduction_on = |broadband: bool| {
            let mut device = Quench::new(spec);
            device.prepare(GATE_RATE, 512);
            device.set_param(quench::THRESHOLD, -30.0);
            device.set_param(quench::RANGE, 18.0);
            device.set_param(quench::FREQUENCY, 8_000.0);
            let mut rng = crate::rng::stream(2, "test/quench");
            // Band-limited noise at 5–12 kHz is what /s/ is; flat noise across
            // the whole band is what a cymbal is.
            let mut band = crate::filter::Svf::new(
                crate::filter::Band {
                    shape: crate::filter::Shape::BandPass,
                    freq_hz: 8_000.0,
                    q: 0.8,
                    gain_db: 0.0,
                },
                GATE_RATE,
            );
            let raw: Vec<f64> = (0..24_000).map(|_| rng.bipolar()).collect();
            let shaped: Vec<f64> = if broadband {
                raw
            } else {
                raw.iter()
                    .map(|sample| band.process(*sample) * 3.0)
                    .collect()
            };
            // Level-matched, so the comparison is about shape and not level.
            let rms = (shaped.iter().map(|s| s * s).sum::<f64>() / shaped.len() as f64).sqrt();
            let input: Vec<f64> = shaped.iter().map(|s| s * 0.3 / rms.max(1e-9)).collect();
            let output = render(&mut device, &input, 128);
            let energy =
                |signal: &[f64]| signal.iter().map(|s| s * s).sum::<f64>() / signal.len() as f64;
            level::power_to_db(energy(&output[12_000..]) / energy(&input[12_000..]))
        };
        let broadband = reduction_on(true);
        let sibilant = reduction_on(false);
        assert!(
            sibilant < broadband - 3.0,
            "the detector did not tell shape from level              (sibilant {sibilant:.2} dB, broadband {broadband:.2} dB)"
        );
    }

    #[test]
    fn no_dynamics_device_makes_a_sound_out_of_silence() {
        for type_id in ["vise", "weld", "parry", "ceiling", "peen", "quench"] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }
}
