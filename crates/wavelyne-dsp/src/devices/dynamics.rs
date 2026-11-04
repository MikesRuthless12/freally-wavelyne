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
use crate::filter::{Band, OnePole, Svf};
use crate::level;
use wavelyne_studio::loudness::TruePeak;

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
///
/// ⛔⛔ **CRD9 — THE FILTERS RUN ON EACH CHANNEL'S SIGNAL, AND ONLY THEN IS
/// ANYTHING RECTIFIED.**
///
/// ▶ It used to be handed `max(|L|, |R|)` and filter THAT. A rectified sine is
/// a DC level of 0.637 of its peak with a ripple on top, and a high-pass — even
/// at 20 Hz — takes the DC away, so what reached the detector was the ripple:
/// every threshold in `Vise`, `Weld`, `Parry` and `Peen` sat several decibels
/// away from where the panel said (−5.7 dB of reduction measured as −1.9), and
/// `Parry`'s Listen played the rectified ripple — an octave up — instead of
/// the band. The filters are therefore per channel (state is per channel;
/// the DETECTOR stays linked — see the module note) and the link is taken
/// after them, which is where a stereo compressor's link is.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Sidechain {
    /// The high-pass, so a kick does not duck the whole mix — per channel.
    high_pass: [Svf; CHANNELS],
    /// The low-pass, for a gate that should not open on cymbals — per
    /// channel.
    low_pass: [Svf; CHANNELS],
    /// Whether the low-pass is doing anything.
    low_pass_active: bool,
}

impl Sidechain {
    /// Point the filters somewhere.
    pub(super) fn set(&mut self, high_hz: f64, low_hz: Option<f64>, sample_rate: f64) {
        let high =
            Band::high_pass(high_hz, core::f64::consts::FRAC_1_SQRT_2).coefficients(sample_rate);
        for filter in &mut self.high_pass {
            filter.set_coefficients(high);
        }
        // ⚠ A low-pass at the top of the range is bypassed rather than run: at
        // 20 kHz it is a fraction of a decibel of tilt, and a detector is the
        // one place a fraction of a decibel changes when a gate opens.
        self.low_pass_active = low_hz.is_some_and(|hz| hz < sample_rate * 0.45);
        if let Some(hz) = low_hz {
            let low =
                Band::low_pass(hz, core::f64::consts::FRAC_1_SQRT_2).coefficients(sample_rate);
            for filter in &mut self.low_pass {
                filter.set_coefficients(low);
            }
        }
    }

    /// Empty every filter.
    pub(super) fn reset(&mut self) {
        for filter in self.high_pass.iter_mut().chain(self.low_pass.iter_mut()) {
            filter.reset();
        }
    }

    /// ⛔ **The band each channel's detector hears — signed, not rectified.**
    /// `Parry`'s Listen plays exactly this.
    pub(super) fn filter(&mut self, inputs: [f64; CHANNELS]) -> [f64; CHANNELS] {
        let mut out = [0.0_f64; CHANNELS];
        for (channel, input) in inputs.into_iter().enumerate() {
            let high = self.high_pass[channel].process(input);
            out[channel] = if self.low_pass_active {
                self.low_pass[channel].process(high)
            } else {
                high
            };
        }
        out
    }

    /// ⛔ **One sample of what the linked detector hears**: each channel
    /// filtered, THEN rectified, and the louder of the two — see the type's
    /// note.
    pub(super) fn sense(&mut self, inputs: [f64; CHANNELS]) -> f64 {
        let [left, right] = self.filter(inputs);
        left.abs().max(right.abs())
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
    ///
    /// ⚠ **It is the dry path too.** The dry has to be delayed by exactly the
    /// look-ahead to line up, which is exactly this line's output — there used
    /// to be a second line per channel, prepared, set and fed identically, that
    /// answered the same sample.
    delay: [DryPath; CHANNELS],
    /// Makeup, smoothed.
    makeup: Smoothed,
    /// The last gain reduction applied, in decibels — what the panel's trace
    /// draws and what the gate reads.
    last_reduction_db: f64,
    /// ⛔ **The feedback topology's previous OUTPUT, per channel and signed** —
    /// so feed-back goes through the same per-channel sidechain filters as
    /// feed-forward does (CRD9) rather than a level being high-passed.
    last_out: [f64; CHANNELS],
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
            makeup: Smoothed::glide(1.0),
            last_reduction_db: 0.0,
            last_out: [0.0; CHANNELS],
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
        for path in &mut self.delay {
            path.prepare(reserve);
        }
        self.follower = Follower::new(Detection::Hybrid, 0.01, 0.15, sample_rate);
        self.opto = AutoRelease::new(0.06, 0.5, sample_rate);
        self.makeup.prepare(sample_rate);
        self.settle();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn settle(&mut self) {
        self.makeup
            .jump(level::from_db(self.params.get(vise::MAKEUP)));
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
        for path in &mut self.delay {
            path.reset();
        }
        self.last_reduction_db = 0.0;
        self.last_out = [0.0; CHANNELS];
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
        for path in &mut self.delay {
            path.set_delay(lookahead);
        }
        self.sidechain
            .set(self.params.get(vise::SIDECHAIN_HPF), None, self.sample_rate);
        self.makeup
            .set(level::from_db(self.params.get(vise::MAKEUP)));

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let makeup = self.makeup.advance();
            let inputs = [left[index], right[index]];
            // ⛔ **Feed-back reads the OUTPUT.** That is what makes the four
            // cells behave differently at the same settings rather than
            // identically with different labels: in feed-back the reduction is
            // level-dependent on what already happened.
            let detector_input = if feedback { self.last_out } else { inputs };
            // ⛔ **One detector, both channels** — see the module note. The
            // louder side drives it, which is what stops a snare hard left
            // pulling the whole mix left as it ducks — and it is the louder
            // side AFTER each is filtered (CRD9; see `Sidechain`).
            let sensed = self.sidechain.sense(detector_input);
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
            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                // ⚠ The delayed input is the dry as well — see `Vise::delay`.
                let dry = self.delay[channel].tick(inputs[channel]);
                let wet = dry * gain * makeup;
                self.last_out[channel] = wet;
                lane[index] = mix.mul_add(wet - dry, dry);
            }
        }
    }
}

/// `Weld` — the bus glue compressor.
///
/// ⚠ **No dry path.** `Weld` has no look-ahead and declares no latency, so its
/// dry is the input itself. It used to run the input through a `DryPath` that
/// was never given a delay — an identity with a buffer.
pub(crate) struct Weld {
    /// Its controls.
    params: Params,
    /// What it hears.
    sidechain: Sidechain,
    /// What it measures.
    follower: Follower,
    /// The program-dependent release.
    auto: AutoRelease,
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
            makeup: Smoothed::glide(1.0),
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
        self.follower = Follower::new(Detection::Rms, 0.01, 0.3, sample_rate);
        self.auto = AutoRelease::new(0.1, 1.2, sample_rate);
        self.makeup.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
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

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let makeup = self.makeup.advance();
            let inputs = [left[index], right[index]];
            // ⛔ One detector, both channels — see the module note. A bus
            // compressor is the device this matters most for. ⛔ Filtered
            // per channel before it is rectified (CRD9; see `Sidechain`).
            let sensed = self.sidechain.sense(inputs);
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
                let dry = inputs[channel];
                let wet = dry * gain * makeup;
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
    /// The main path, delayed by the look-ahead — per channel. ⚠ And the dry
    /// path, for the reason `Vise::delay` gives.
    delay: [DryPath; CHANNELS],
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
        for path in &mut self.delay {
            path.prepare(reserve);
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
        for path in &mut self.delay {
            path.reset();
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
        for path in &mut self.delay {
            path.set_delay(lookahead);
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
            // ⛔ Each channel filtered, THEN rectified (CRD9; see
            // `Sidechain`) — and the filtered pair is what Listen plays.
            let band = self.sidechain.filter(inputs);
            let sensed = band[0].abs().max(band[1].abs());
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
                // ⚠ The delayed input is the dry as well — see `Parry::delay`.
                let dry = self.delay[channel].tick(inputs[channel]);
                // ⛔ **Listen is the BAND, per channel and signed** — it used
                // to be the rectified detector level, a 1 kHz tone heard as a
                // 2 kHz buzz (CRD9).
                let wet = if listen { band[channel] } else { dry * gain };
                lane[index] = mix.mul_add(wet - dry, dry);
            }
        }
    }
}

/// ⛔ **The smallest of the last `window` values**, per sample, in constant
/// amortised time and without allocating after [`Self::prepare`].
///
/// ▶ A monotonic queue: every value that can never be the minimum again — one
/// with a smaller value arriving after it — is dropped as it is overtaken, so
/// the front is always the answer. `Ceiling`'s look-ahead hold.
#[derive(Clone, Debug, Default)]
struct WindowMin {
    /// The queue's values, a ring.
    values: Vec<f64>,
    /// When each arrived, by [`Self::clock`].
    stamps: Vec<u64>,
    /// The front of the queue — increasing, masked into the ring.
    head: usize,
    /// One past the back.
    tail: usize,
    /// The ring's length less one.
    mask: usize,
    /// How many values have been pushed.
    clock: u64,
}

impl WindowMin {
    /// Room for a window of up to `capacity`.
    fn prepare(&mut self, capacity: usize) {
        let size = (capacity + 2).next_power_of_two();
        self.values = vec![1.0; size];
        self.stamps = vec![0; size];
        self.mask = size - 1;
        self.reset();
    }

    /// Empty it.
    fn reset(&mut self) {
        self.head = 0;
        self.tail = 0;
        self.clock = 0;
    }

    /// Push `value` and answer the smallest of the last `window` pushed.
    fn push(&mut self, value: f64, window: usize) -> f64 {
        if self.values.is_empty() {
            return value;
        }
        while self.tail > self.head && self.values[(self.tail - 1) & self.mask] >= value {
            self.tail -= 1;
        }
        self.values[self.tail & self.mask] = value;
        self.stamps[self.tail & self.mask] = self.clock;
        self.tail += 1;
        // ⚠ The queue holds at most `window` entries, and the ring one more.
        let window = window.clamp(1, self.mask) as u64;
        while self.clock - self.stamps[self.head & self.mask] >= window {
            self.head += 1;
        }
        self.clock += 1;
        self.values[self.head & self.mask]
    }
}

/// ⛔ **The mean of the last `window` values**, per sample — `Ceiling`'s
/// attack ramp. Values before the first push count as one: unity gain.
#[derive(Clone, Debug, Default)]
struct WindowMean {
    /// The last values, a ring.
    values: Vec<f64>,
    /// Where the next is written.
    cursor: usize,
    /// The ring's length less one.
    mask: usize,
    /// The window it averages over.
    window: usize,
    /// The running sum of the window.
    sum: f64,
}

impl WindowMean {
    /// Room for a window of up to `capacity`.
    fn prepare(&mut self, capacity: usize) {
        let size = (capacity + 1).next_power_of_two();
        self.values = vec![1.0; size];
        self.mask = size - 1;
        self.window = 1;
        self.reset();
    }

    /// Back to unity.
    fn reset(&mut self) {
        self.values.fill(1.0);
        self.cursor = 0;
        #[allow(clippy::cast_precision_loss)]
        let sum = self.window as f64;
        self.sum = sum;
    }

    /// The sum of the last `window` values, from scratch.
    fn resum(&self, window: usize) -> f64 {
        (1..=window)
            .map(|back| self.values[(self.cursor + self.values.len() - back) & self.mask])
            .sum()
    }

    /// Push `value` and answer the mean of the last `window` pushed.
    fn push(&mut self, value: f64, window: usize) -> f64 {
        if self.values.is_empty() {
            return value;
        }
        let window = window.clamp(1, self.values.len());
        if window != self.window {
            // ⚠ The look-ahead moved: re-sum once rather than carry a sum of
            // the wrong length.
            self.window = window;
            self.sum = self.resum(window);
        }
        let leaving = self.values[(self.cursor + self.values.len() - window) & self.mask];
        self.values[self.cursor] = value;
        self.sum += value - leaving;
        self.cursor = (self.cursor + 1) & self.mask;
        if self.cursor == 0 {
            // ⚠ Once a lap, from scratch — so rounding in the running sum
            // cannot drift for the length of a session.
            self.sum = self.resum(window);
        }
        #[allow(clippy::cast_precision_loss)]
        let mean = self.sum / window as f64;
        mean.min(1.0)
    }
}

/// `Ceiling` — the true-peak limiter.
///
/// ⛔⛔ **CRD10 — ONE GAIN A SAMPLE, FROM A LOOK-AHEAD HOLD, MEASURED PER
/// CHANNEL, AT THE FACTOR THE PANEL CHOSE.** ▶ It used to take ONE gain per
/// block from the whole block's true peak, so a peak at the end of a 480-frame
/// block ducked the block's first sample; one oversampler measured both
/// channels in turn; and the Oversample selector's branch was empty.
///
/// ⛔⛔ **ITS DETECTOR AND ITS HOLD ARE THE STUDIO'S — TASK-411.** ▶ *"The name
/// stays, the better DSP goes inside"* (the owner, 2026-11-04). Freally
/// Handscore's master limiter (the merge's `wavelyne_studio::limiter`) was
/// measured against this one (`tests/never_two_of_the_same.rs`) with a −1 dBTP
/// ceiling, a fs/4 tone at +6 dBTP and then music at +9: by BS.1770's own
/// meter the studio's held the ceiling and this one let −0.92 dBTP out at 8×
/// (−0.91 at 4×) — its half-band oversampler read a little under the meter's
/// interpolator; read at 16× both went over (the studio's by 0.22 dB, this
/// one by 0.09); the studio's was cleaner at 100 Hz and this one at 1 kHz; and
/// the studio's cost a quarter as much a block with 28 fewer samples of
/// latency. So the standard's own test, the cost and the latency went the
/// studio's way, and its DSP is inside: **the detector is the BS.1770 meter's
/// interpolator** (`wavelyne_studio::loudness::TruePeak`, the same kernel at
/// the panel's 1, 2, 4 or 8 points a sample — 4× is the meter's own, tap for
/// tap), **aimed 0.02 dB under the ceiling**, the needed gain **held from the
/// first sample a between-sample peak is made of to the last** (the look-ahead
/// and the interpolator's eleven-sample span), released, then ramped down in a
/// straight line over the look-ahead less that span, so it is down before the
/// first of those samples comes out. The release, the character, the
/// look-ahead, the gain, the delta and every preset are this device's as they
/// were; the half-band oversamplers it detected with are gone from here. ⚠
/// The look-ahead is never under twelve samples now (the span and one), so its
/// shortest setting declares that.
pub(crate) struct Ceiling {
    /// Its controls.
    params: Params,
    /// ⛔ The true-peak detectors — per channel, one per factor
    /// ([`CEILING_FACTORS`]), all built here so the selector never allocates.
    detectors: [[TruePeak; CEILING_FACTORS.len()]; CHANNELS],
    /// The selector position the detectors were last run at.
    active_choice: usize,
    /// The look-ahead line — per channel, because it is memory.
    delay: [DryPath; CHANNELS],
    /// The smallest needed gain over the look-ahead and the span.
    hold: WindowMin,
    /// The straight-line ramp into it.
    ramp: WindowMean,
    /// The gain envelope's two release stages.
    smoothing: [f64; 2],
    /// The last reduction, for the trace.
    last_reduction_db: f64,
    /// The rate it was prepared at.
    sample_rate: f64,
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

/// ⛔ How far under the ceiling the gain aims, in decibels — the studio's
/// margin, for what a gain changing under the interpolator's taps adds between
/// samples (TASK-411).
const CEILING_MARGIN_DB: f64 = 0.02;

impl Ceiling {
    /// A new one at its defaults. ⚠ Builds every detector, so it allocates:
    /// off the audio thread, as every device is built.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            detectors: core::array::from_fn(|_| CEILING_FACTORS.map(TruePeak::with_factor)),
            active_choice: 0,
            delay: core::array::from_fn(|_| DryPath::default()),
            hold: WindowMin::default(),
            ramp: WindowMean::default(),
            smoothing: [1.0; 2],
            last_reduction_db: 0.0,
            sample_rate: 48_000.0,
        }
    }

    /// The selector's position, in range.
    fn choice(&self) -> usize {
        self.params
            .index_at(ceiling::OVERSAMPLE)
            .min(CEILING_FACTORS.len() - 1)
    }

    /// ⛔ **The look-ahead, in samples** — the panel's, and never under the
    /// interpolator's span and one: a between-sample peak is made of the
    /// samples either side of it, and every one of them has to be turned down.
    fn lookahead(&self) -> usize {
        ms_to_samples(self.params.get(ceiling::LOOKAHEAD), self.sample_rate).max(TruePeak::SPAN + 1)
    }
}

impl StockDevice for Ceiling {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn reduction_db(&self) -> Option<f64> {
        Some(self.last_reduction_db)
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        // ⚠ The detectors hold nothing that depends on the rate or the block:
        // they were built with the device, and are emptied by `reset`.
        let longest = ms_to_samples(MAX_LOOKAHEAD_MS, sample_rate).max(TruePeak::SPAN + 1);
        for path in &mut self.delay {
            path.prepare(longest + 2);
        }
        self.hold.prepare(longest + 2);
        self.ramp.prepare(longest + 2);
        self.reset();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **The look-ahead, and nothing else** — TASK-411: the detector's
        // six samples sit inside it (see the type's note), at every factor.
        u32::try_from(self.lookahead()).unwrap_or(u32::MAX)
    }

    fn reset(&mut self) {
        for path in &mut self.delay {
            path.reset();
        }
        for detector in self.detectors.iter_mut().flatten() {
            detector.reset();
        }
        self.hold.reset();
        self.ramp.reset();
        self.smoothing = [1.0; 2];
        self.last_reduction_db = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        if frames == 0 {
            return;
        }
        let ceiling_linear = level::from_db(self.params.get(ceiling::CEILING));
        let target = level::from_db(self.params.get(ceiling::CEILING) - CEILING_MARGIN_DB);
        let input_gain = level::from_db(self.params.get(ceiling::GAIN));
        let delta = self.params.on(ceiling::DELTA);
        let lookahead = self.lookahead();
        for path in &mut self.delay {
            path.set_delay(lookahead);
        }
        let choice = self.choice();
        if choice != self.active_choice {
            // ⚠ A detector that sat idle holds history from whenever it last
            // ran, which would read as a peak that is not there.
            for detectors in &mut self.detectors {
                detectors[choice].reset();
            }
            self.active_choice = choice;
        }

        // ⚠ **Character is the release, not a curve.** Transparent smooths
        // most; Hold barely lets go, which is what makes it grab and stay.
        let release_s = self.params.get(ceiling::RELEASE) / 1_000.0;
        let release_scale = match self.params.index_at(ceiling::CHARACTER) {
            1 => 0.4, // Punch: lets go quickly.
            2 => 2.5, // Hold.
            _ => 1.0,
        };
        let coefficient = if release_s <= 0.0 {
            0.0
        } else {
            (-1.0 / (release_s * release_scale * self.sample_rate)).exp()
        };

        let [left, right] = &mut block.lanes;
        let mut gain = 1.0;
        for index in 0..frames {
            let inputs = [left[index] * input_gain, right[index] * input_gain];
            // ⛔ **The true peak, per frame, both channels into one gain** — a
            // limiter that measured each side separately would move the image
            // on every peak. The meter's interpolator reads `f32`, as a print
            // is written.
            #[allow(clippy::cast_possible_truncation)]
            let peak = inputs
                .iter()
                .zip(self.detectors.iter_mut())
                .map(|(input, detectors)| f64::from(detectors[choice].push(*input as f32)))
                .fold(0.0_f64, f64::max);
            let required = if peak > target { target / peak } else { 1.0 };
            // ⛔ TASK-411, the studio's: held from the first sample the peak is
            // made of to the last, released on the way back up (instant down),
            // then ramped in a straight line so it is fully down before the
            // first of them leaves the line.
            let held = self.hold.push(required, lookahead + 1);
            for stage in &mut self.smoothing {
                *stage = if held < *stage {
                    held
                } else {
                    coefficient.mul_add(*stage - held, held)
                };
            }
            gain = self
                .ramp
                .push(self.smoothing[1], lookahead - TruePeak::SPAN)
                .min(1.0);
            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let delayed = self.delay[channel].tick(inputs[channel]);
                // ⚠ The clamp is the sample-peak backstop, not the limiter:
                // with the gain above it very rarely moves.
                let limited = (delayed * gain).clamp(-ceiling_linear, ceiling_linear);
                lane[index] = if delta { delayed - limited } else { limited };
            }
        }
        // ⚠ The trace reads the block's last gain, so it is converted once
        // here rather than a `log10` every sample (425.1).
        self.last_reduction_db = level::to_db(gain);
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
            output: Smoothed::glide(1.0),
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
        self.output.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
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

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let output = self.output.advance();
            let inputs = [left[index], right[index]];
            // ⛔ Linked, like every detector in this module: a transient shaper
            // that moved one side more than the other would smear the image on
            // every hit. ⛔ Filtered per channel, then rectified (CRD9).
            let sensed = self.sidechain.sense(inputs);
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

/// ⛔ **How long `Quench` averages each band's power over**, in seconds.
///
/// ⚠ Five milliseconds: longer than a cycle of anything in the reference band
/// down to 200 Hz, so a zero crossing is averaged away, and short against an
/// /s/, which lasts a hundred.
const QUENCH_POWER_S: f64 = 0.005;

/// Below this total band power — −140 dB — there is nothing to de-ess.
const QUENCH_SILENT_POWER: f64 = 1e-14;

/// `Quench` — the de-esser.
///
/// ⛔⛔ **ITS SPLIT BAND IS THE STUDIO'S — TASK-411.** ▶ *"The name stays, the
/// better DSP goes inside"* (the owner, 2026-11-04). Freally Handscore's
/// de-esser (the merge's `wavelyne_studio::deesser`) was measured against this
/// one (`tests/never_two_of_the_same.rs`): set to take the same 6 dB from a
/// voice's "s", the two touched the voice alike (−0.05 and −0.08 dB under it),
/// neither caught an "s" out of phase, the studio's took 0.6 dB less from a
/// cymbal, and it cost a quarter as much a block — most of this one's went on
/// redesigning a bell filter EVERY SAMPLE as the reduction moved. Its detector
/// could not come in: it measures an absolute band level where this one's
/// Threshold measures the band's share of the sound (with Shape Sense's
/// crossing density), so every preset's Threshold would have meant something
/// else and Shape Sense nothing. **Its split did**: `x + (g − 1)·band(x)`, the
/// band a band-pass per channel, its frequency designed once a block. ⚠ With
/// the studio's fixed band the cut came out narrower than the bell's (a
/// broadband "s" lost 4.8 dB where it had lost 6.0, and this device's own
/// sibilance-against-broadband test failed), so the band's Q follows the cut
/// — `q·√g`, one division a sample — which makes the split exactly the bell
/// it replaced: every preset cuts the same shape, and the `tan` and `powf` a
/// sample are gone. The studio's de-esser is gone.
pub(crate) struct Quench {
    /// Its controls.
    params: Params,
    /// The sibilant band's energy.
    sibilant: Svf,
    /// The reference band's energy.
    reference: Svf,
    /// ⛔ **The sibilant band's POWER, smoothed** — see `Quench::process`
    /// (CRD5).
    sibilant_power: OnePole,
    /// ⛔ **And the reference band's.**
    reference_power: OnePole,
    /// The follower over the sibilance measure.
    follower: Follower,
    /// The band being reduced, for split mode — a band-pass, 0 dB at its
    /// centre, **per channel**, because it is in the audio path rather than in
    /// the detector. See the type's note (TASK-411).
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
            sibilant_power: OnePole::from_time(QUENCH_POWER_S, 48_000.0),
            reference_power: OnePole::from_time(QUENCH_POWER_S, 48_000.0),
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
        self.sibilant_power = OnePole::from_time(QUENCH_POWER_S, sample_rate);
        self.reference_power = OnePole::from_time(QUENCH_POWER_S, sample_rate);
        self.sibilant = Svf::new(Band::high_pass(5_000.0, 0.707), sample_rate);
        self.reference = Svf::new(Band::low_pass(5_000.0, 0.707), sample_rate);
        self.band = [Svf::new(Band::band_pass(7_000.0, 2.0), sample_rate); CHANNELS];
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
        self.sibilant_power.reset();
        self.reference_power.reset();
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
        // ⛔ TASK-411: the split band's frequency, designed once a block; its
        // width follows the reduction a sample at a time (see the type).
        let design = Band::band_pass(frequency, q).coefficients(self.sample_rate);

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

            // ⛔⛔ **CRD5 — A RATIO OF SMOOTHED ENERGIES, NOT OF TWO SAMPLES.**
            //
            // ▶ It was `|high| / |low|` sample by sample, and a band crosses
            // zero twice a cycle: at every crossing of the low band the ratio
            // shot to +180 dB, the RMS follower caught the spike, and a vowel
            // with nothing above 2 kHz was ducked by the full Range. Each
            // band's power is averaged first, over a few milliseconds, and the
            // measure is their quotient — which is what "the ratio of band
            // energies" in the note below always meant.
            let high_power = self.sibilant_power.process(high * high);
            let low_power = self.reference_power.process(low * low);
            let ratio_db = if high_power + low_power < QUENCH_SILENT_POWER {
                // ⚠ Nothing in either band is nothing to de-ess, not a ratio
                // of two zeros.
                level::SILENCE_DB
            } else {
                level::power_to_db(high_power / low_power.max(QUENCH_SILENT_POWER))
            };
            // The density term lifts the measure when the waveform is crossing
            // often, which is what /s/ does and what a tonal cymbal does not.
            let weighted = shape_sense.mul_add(self.density * 20.0, ratio_db);
            let envelope = self.follower.process(level::from_db(weighted));
            let measured_db = level::to_db(envelope);

            let over = (measured_db - threshold).max(0.0);
            let reduction = -(over.min(range));
            let gain = level::from_db(reduction);
            // ⚠ `q·√g`: at no reduction the band is the panel's; as the cut
            // deepens it widens, exactly as the bell's did.
            let shaped = design.normalised_band_pass(q * gain.sqrt());
            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let input = inputs[channel];
                // ⛔ TASK-411: the studio's split — the band taken down by the
                // reduction and the rest untouched. ⚠ The band runs every sample,
                // reducing or not, so it is warm the moment an "s" arrives.
                self.band[channel].set_coefficients(shaped);
                let banded = self.band[channel].process(input);
                let wet = if split {
                    (gain - 1.0).mul_add(banded, input)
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
    use crate::oversample::Oversampler;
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

    /// The steady gain `device` applies to a 1 kHz tone at `level_db`, in
    /// decibels, once it has settled.
    fn steady_gain_db(device: &mut dyn StockDevice, level_db: f64) -> f64 {
        let amplitude = level::from_db(level_db);
        let input = sine(1_000.0, amplitude, 48_000, GATE_RATE);
        let output = render(device, &input, 480);
        let settled_in = crate::testing::magnitude_at(&input[24_000..], 1_000.0, GATE_RATE);
        let settled_out = crate::testing::magnitude_at(&output[24_000..], 1_000.0, GATE_RATE);
        level::to_db(settled_out / settled_in)
    }

    #[test]
    fn a_compressor_threshold_means_the_level_of_the_signal() {
        // ⛔⛔ **CRD9 — THE SIDECHAIN HIGH-PASS RAN AFTER THE RECTIFIER.**
        //
        // ▶ `|sin|` is a DC level of 0.637 of the peak with ripple on top, and
        // a high-pass — even at 20 Hz — takes the DC away. What reached the
        // detector was the ripple alone, 0.36 of the peak: every threshold in
        // `Vise`, `Weld`, `Parry`, `Peen` and `Guard` sat almost nine decibels
        // below where the panel said. The filter belongs on each channel's
        // signal, before anything is rectified.
        //
        // ⚠ A −6 dBFS tone against a −12 dB threshold at 20:1, peak sensing,
        // no knee: six decibels over, so a little under six come off.
        let spec = registry::find("vise").expect("in the roster");
        let mut device = Vise::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(vise::THRESHOLD, -12.0);
        device.set_param(vise::RATIO, 20.0);
        device.set_param(vise::KNEE, 0.0);
        device.set_param(vise::ATTACK, 0.1);
        device.set_param(vise::RELEASE, 200.0);
        device.set_param(vise::SENSE, 0.0);
        let measured = steady_gain_db(&mut device, -6.0);
        let expected = gain_reduction_db(-6.0, -12.0, 20.0, 0.0);
        assert!(
            (measured - expected).abs() < 1.0,
            "a tone 6 dB over the threshold came off by {measured:.2} dB, expected {expected:.2}"
        );

        let spec = registry::find("weld").expect("in the roster");
        let mut device = Weld::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(weld::THRESHOLD, -30.0);
        device.set_param(weld::RATIO, 2.0); // 10:1
        device.set_param(weld::KNEE, 0.0);
        device.set_param(weld::RANGE, 40.0);
        // ⚠ Weld senses RMS: a sine's RMS is 3 dB under its peak, so a −6 dBFS
        // tone is −9 dB RMS and 21 dB over, and 10:1 takes 18.9 off.
        let measured = steady_gain_db(&mut device, -6.0);
        let expected = gain_reduction_db(-9.03, -30.0, 10.0, 0.0);
        assert!(
            (measured - expected).abs() < 1.5,
            "Weld took {measured:.2} dB off a tone its threshold says should lose {expected:.2}"
        );
    }

    #[test]
    fn a_gate_opens_for_a_tone_above_its_threshold() {
        // ⛔ CRD9 for `Parry`: a steady tone six decibels over the threshold
        // is a signal, and a gate that heard it nine decibels quieter shut on
        // it.
        let spec = registry::find("parry").expect("in the roster");
        let mut device = Parry::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(parry::THRESHOLD, -36.0);
        device.set_param(parry::FLOOR, -60.0);
        device.set_param(parry::RATIO_UP, 1.0);
        let measured = steady_gain_db(&mut device, -30.0);
        assert!(
            measured.abs() < 0.5,
            "a tone 6 dB above the gate's threshold came through at {measured:.2} dB"
        );
    }

    #[test]
    fn listening_to_the_sidechain_hears_the_filtered_signal_not_its_rectified_octave() {
        // ⛔ CRD9: `Parry`'s Listen answered the RECTIFIED sidechain — a
        // 1 kHz tone came back as a buzz at 2 kHz, which is what `|x|` of a
        // sine is. Listen has to be the band the detector hears.
        let spec = registry::find("parry").expect("in the roster");
        let mut device = Parry::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(parry::LISTEN, 1.0);
        device.set_param(parry::SIDECHAIN_HPF, 20.0);
        device.set_param(parry::SIDECHAIN_LPF, 20_000.0);
        let input = sine(1_000.0, 0.5, 24_000, GATE_RATE);
        let output = render(&mut device, &input, 480);
        let fundamental = crate::testing::magnitude_at(&output[12_000..], 1_000.0, GATE_RATE);
        let octave = crate::testing::magnitude_at(&output[12_000..], 2_000.0, GATE_RATE);
        assert!(
            fundamental > 0.4 && octave < 0.01,
            "Listen answered {fundamental:.3} at 1 kHz and {octave:.3} at 2 kHz"
        );
    }

    #[test]
    fn a_de_esser_leaves_a_tone_with_no_top_end_alone() {
        // ⛔⛔ **CRD5 — THE DETECTOR DIVIDED TWO INSTANTANEOUS SAMPLES.**
        //
        // ▶ `|high| / |low|`, per sample: every time the low band crossed zero
        // — twice a cycle of anything — the ratio went to infinity, the
        // follower caught the spike, and the de-esser ducked a bass note. The
        // ratio is of the two bands' ENERGIES, each smoothed first.
        let spec = registry::find("quench").expect("in the roster");
        let reduction = |input: &[f64]| -> f64 {
            let mut device = Quench::new(spec);
            device.prepare(GATE_RATE, 512);
            device.set_param(quench::MODE, 1.0); // Wide: the whole signal ducks.
            let output = render(&mut device, input, 480);
            let energy =
                |signal: &[f64]| signal.iter().map(|s| s * s).sum::<f64>() / signal.len() as f64;
            level::power_to_db(energy(&output[12_000..]) / energy(&input[12_000..]))
        };
        // A 220 Hz tone with its first eight harmonics — a voice's vowel,
        // nothing above 2 kHz.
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
        assert!(
            on_vowel > -0.5,
            "a vowel with nothing above 2 kHz was de-essed by {on_vowel:.2} dB"
        );
        // ⚠ The presence half: /s/ still comes down.
        let mut rng = crate::rng::stream(3, "test/quench/s");
        let mut band =
            crate::filter::Svf::new(crate::filter::Band::band_pass(8_000.0, 1.5), GATE_RATE);
        let sibilance: Vec<f64> = (0..48_000).map(|_| band.process(rng.bipolar())).collect();
        let on_sibilance = reduction(&sibilance);
        assert!(
            on_sibilance < -3.0,
            "sibilance came down by only {on_sibilance:.2} dB"
        );
    }

    #[test]
    fn a_limiter_does_not_duck_before_the_look_ahead_can_see_the_peak() {
        // ⛔⛔ **CRD10 — ONE GAIN A BLOCK, FROM THE WHOLE BLOCK'S PEAK.** A peak
        // at the end of a 480-frame block ducked everything from the block's
        // first sample: ten milliseconds of pre-duck, where the look-ahead is
        // one and a half. And where the block boundaries fell changed the
        // answer, which the host's period decides.
        let spec = registry::find("ceiling").expect("in the roster");
        let mut device = Ceiling::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(ceiling::CEILING, -1.0);
        device.set_param(ceiling::LOOKAHEAD, 1.5);
        let latency = device.latency_samples() as usize;
        let lookahead = ms_to_samples(1.5, GATE_RATE);
        let onset = 10_000;
        let mut input = sine(500.0, 0.1, 20_000, GATE_RATE);
        for sample in &mut input[onset..] {
            *sample *= 18.0;
        }
        let output = render(&mut device, &input, 480);
        // ⚠ Everything that leaves before the look-ahead window opens is the
        // quiet tone, untouched.
        let untouched_until = onset - lookahead - 2;
        let mut worst = 0.0_f64;
        for index in 1_000..untouched_until {
            worst = worst.max((output[index + latency] - input[index]).abs());
        }
        assert!(
            worst < 1e-6,
            "the limiter moved a quiet tone by {worst:.5} before the peak was in sight"
        );
        // ⚠ And the peak itself is held — as a TRUE peak, measured by an
        // oversampler of its own as a meter would. ⛔ The sample values alone
        // prove nothing here: the limiter's last line is a clamp at the
        // ceiling, so every sample is under it whatever the gain did.
        let mut meter = Oversampler::new(8, 480);
        let mut true_peak = 0.0_f64;
        let mut held = output[onset + latency..].to_vec();
        for chunk in held.chunks_mut(480) {
            let _ = meter.run(chunk, |over| {
                for sample in over.iter() {
                    true_peak = true_peak.max(sample.abs());
                }
            });
        }
        let true_peak_db = level::to_db(true_peak);
        assert!(
            true_peak_db < -0.9,
            "the held peak reached {true_peak_db:.2} dBTP against a -1 dBTP ceiling"
        );
    }

    #[test]
    fn the_limiter_declares_its_latency_at_every_oversampling_setting() {
        // ⛔ **The look-ahead, at every setting** — since TASK-411 the detector
        // is the BS.1770 meter's interpolator at each factor, and its six
        // samples sit inside the look-ahead (before it, a different oversampler
        // at each setting added 0, 16, 24 or 28). Declared against measured at
        // all four, at the host's own period.
        for choice in 0..4_u8 {
            let mut device = registry::build("ceiling", GATE_RATE, 512).expect("built");
            device.set_param(ceiling::OVERSAMPLE, f64::from(choice));
            device.set_param(ceiling::GAIN, 12.0);
            let declared = device.latency_samples() as usize;
            let mut input = vec![0.0_f64; 8_192];
            input[1_000] = 1.0;
            let output = render(device.as_mut(), &input, 441);
            let (peak, _) = output
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                .expect("an output");
            assert_eq!(
                peak - 1_000,
                declared,
                "at oversampling choice {choice} the limiter declared {declared}"
            );
        }
    }

    #[test]
    fn the_oversample_selector_chooses_how_the_true_peak_is_measured() {
        // ⛔ **CRD10 — the selector's branch was EMPTY.** Every setting
        // measured at 8×. At 1× the limiter reads the samples alone, and a
        // quarter-rate sine at 45° — samples at 0.707 of a peak that is
        // between them — goes past the ceiling by three decibels between the
        // samples. At 8× it does not.
        let spec = registry::find("ceiling").expect("in the roster");
        let inter_sample_peak = |choice: f64| -> f64 {
            let mut device = Ceiling::new(spec);
            device.prepare(GATE_RATE, 512);
            device.set_param(ceiling::CEILING, -6.0);
            device.set_param(ceiling::OVERSAMPLE, choice);
            let input: Vec<f64> = (0..24_000)
                .map(|n| {
                    #[allow(clippy::cast_precision_loss)]
                    let phase =
                        core::f64::consts::FRAC_PI_2 * n as f64 + core::f64::consts::FRAC_PI_4;
                    0.9 * phase.sin()
                })
                .collect();
            let mut output = render(&mut device, &input, 480);
            // ⚠ Measured by an oversampler of its own, as a meter would.
            let mut meter = Oversampler::new(8, 480);
            let mut peak = 0.0_f64;
            for chunk in output[8_000..].chunks_mut(480) {
                let _ = meter.run(chunk, |over| {
                    for sample in over.iter() {
                        peak = peak.max(sample.abs());
                    }
                });
            }
            level::to_db(peak)
        };
        let measured_at_one = inter_sample_peak(0.0);
        let measured_at_eight = inter_sample_peak(3.0);
        assert!(
            measured_at_eight < -5.8,
            "at 8x the true peak reached {measured_at_eight:.2} dBTP against a -6 ceiling"
        );
        assert!(
            measured_at_one > measured_at_eight + 1.5,
            "1x and 8x measured the same thing ({measured_at_one:.2} and {measured_at_eight:.2} dBTP)"
        );
    }

    #[test]
    fn no_dynamics_device_makes_a_sound_out_of_silence() {
        for type_id in ["vise", "weld", "parry", "ceiling", "peen", "quench"] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }
}
