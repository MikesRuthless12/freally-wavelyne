//! `Whetstone`, `Hilt` and `Temper` — the three equalisers.
//!
//! ⚠ **The honest limit, per `build-audio-midi-prompts.md` § 5.** The spec's
//! `Whetstone` row asks for **twelve** bands, cascaded cuts to 96 dB/oct and a
//! 32768-tap linear-phase path beside the minimum-phase one. What is built is
//! **four** fully parametric bands on the minimum-phase path. The band count
//! and the phase mode are the two things a producer would notice, so they are
//! written here and in the CHANGELOG rather than left for one to find: the
//! panel shows four bands and no phase switch, so nothing on screen claims
//! otherwise.
//!
//! ## ⛔⛔ `Whetstone` and `Hilt` run the studio's EQ — TASK-411
//!
//! ▶ *"The name stays, the better DSP goes inside"* (the owner, 2026-11-04).
//! The merge brought Freally Handscore's parametric EQ
//! ([`wavelyne_studio::eq`]: RBJ cookbook sections in transposed direct form
//! II, `f64` state, each band's frequency, gain and Q gliding over the mixer's
//! 30 ms and redesigned every 16 samples while they move, a band at 0 dB left
//! out of the path) beside these two, which ran [`crate::filter::Svf`] and took
//! a knob's new value at the next block's edge. Measured
//! (`tests/never_two_of_the_same.rs`): both land on the cookbook's response to
//! the ten-thousandth of a decibel and both sit under −180 dB of THD+N, so the
//! sound was decided by a knob moved while a tone plays — the studio's left
//! 64 dB and 70 dB under the tone above 8 kHz for a gain jump of 12 dB and a
//! frequency jump of an octave, `Whetstone` 36 dB and 60 dB, a click — and the
//! studio's cost a fifth as much a block. So both devices keep their names,
//! faces, controls and presets, and the studio's EQ is what they run: every
//! preset lands on the same curve it always drew, and a knob turned now glides.
//! The SVF bands they ran are gone from here (the SVF stays the core of every
//! other filter in the crate).

use wavelyne_studio::eq::{
    response_db, EqBand, EqKind, EqSettings, Equalizer, Response, OUTPUT_RANGE_DB,
};
use wavelyne_studio::util::GLIDE_TIME_CONSTANT_MS;
use wavelyne_studio::Processor;

use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Narrowed, Params, Smoothed};
use crate::filter::{Band, Svf};
use crate::level;
use crate::oversample::Oversampler;
use crate::shaper::{Curve, Shaper};

/// The kinds a `Whetstone` band offers, in its selector's order: low cut, low
/// shelf, bell, high shelf, high cut, notch. ⚠ The cuts are the cookbook's
/// 12 dB/oct sections with the band's Q, as they always were.
const SHAPES: [EqKind; 6] = [
    EqKind::HighPass12,
    EqKind::LowShelf,
    EqKind::Bell,
    EqKind::HighShelf,
    EqKind::LowPass12,
    EqKind::Notch,
];

/// How many bands `Whetstone` has. ⚠ See the module note.
const BANDS: usize = 4;
/// Controls per band, in panel order: shape, frequency, gain, Q.
const PER_BAND: usize = 4;

/// The auto-gain probe grid: log-spaced across the audible band.
///
/// ⚠ **Measured rather than guessed.** The obvious auto-gain subtracts the sum
/// of the boost knobs, which is wrong the moment two bands overlap or a cut
/// sits beside a boost. This evaluates the realised curve — the same
/// sections [`response_db`] draws for the panel and the core runs, designed
/// once as a [`Response`] — and takes its mean.
const AUTO_GAIN_PROBES: usize = 31;

/// ⛔ **The studio's EQ on a stereo block of `f64` lanes**, a piece at a time
/// ([`Narrowed`]).
///
/// ⚠ Narrowed and widened exactly for anything that arrived as `f32`, which is
/// every sample the render graph hands a device; with every band left out and
/// the output at 0 dB the core does not touch the piece, so the lanes come back
/// bit for bit.
struct Core {
    eq: Equalizer,
    lanes: Narrowed,
}

impl Core {
    fn new(sample_rate: f64, max_block: usize) -> Self {
        #[allow(clippy::cast_possible_truncation)]
        let rate = sample_rate as f32;
        Self {
            eq: Equalizer::new(rate, max_block),
            lanes: Narrowed::new(),
        }
    }

    /// Straight to `settings`, its filters emptied — a build, a rate change, a
    /// transport stop.
    fn jump(&mut self, settings: &EqSettings) {
        self.eq.set(settings);
        self.eq.reset();
    }

    fn process(&mut self, settings: &EqSettings, block: &mut Block<'_>) {
        // ⚠ Set every block: a value that moved glides from where it is; one
        // that did not is a comparison and nothing more.
        self.eq.set(settings);
        let [left, right] = &mut block.lanes;
        let eq = &mut self.eq;
        self.lanes
            .run(left, right, |left, right| eq.process(left, right));
    }
}

/// The core's eight bands, the first `bands` as given and the rest off.
fn core_settings(bands: &[EqBand], output_db: f64) -> EqSettings {
    let mut settings = EqSettings::default();
    for (index, slot) in settings.bands.iter_mut().enumerate() {
        match bands.get(index) {
            Some(band) => *slot = *band,
            None => slot.on = false,
        }
    }
    #[allow(clippy::cast_possible_truncation)]
    {
        settings.output_db = output_db as f32;
    }
    settings
}

/// ⛔ **The part of an output, in decibels, past what the studio's EQ takes**
/// — its ±[`OUTPUT_RANGE_DB`] — and exactly zero inside it. ⚠ A value that is
/// not a number is zero: the core holds one at 0 dB, and so does this.
fn beyond_core_db(output_db: f64) -> f64 {
    let range = f64::from(OUTPUT_RANGE_DB);
    let beyond = output_db - output_db.clamp(-range, range);
    if beyond.is_finite() {
        beyond
    } else {
        0.0
    }
}

/// One band as the core takes it.
#[allow(clippy::cast_possible_truncation)]
fn band(kind: EqKind, freq_hz: f64, gain_db: f64, q: f64) -> EqBand {
    EqBand {
        on: true,
        kind,
        hz: freq_hz as f32,
        gain_db: gain_db as f32,
        q: q as f32,
    }
}

/// `Whetstone` — surgical parametric EQ.
pub(crate) struct Whetstone {
    /// Its controls.
    params: Params,
    /// ⛔ The studio's EQ — see the module note. Its filters are per channel
    /// inside it (one design, two states), as they always were here.
    core: Core,
    /// ⛔⛔ **The output past the core's ±24 dB, as a gain, smoothed** — 425.2
    /// (DR5). ▶ The Output Trim and the auto-gain's compensation go into the
    /// core as one output, which it holds to ±24 dB (`EqSettings::clamped`):
    /// since TASK-411 a trim of −24 with a +12 dB shelf compensated asked for
    /// about −35 and played −24, some 11 dB louder than the controls say. ⚠ So
    /// the rest is applied here, after the core, gliding as the core's own
    /// output does — and at unity, every setting inside ±24, it is not applied
    /// at all: the core's bits.
    beyond: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

/// Index of the auto-gain switch.
///
/// ⚠ **The analyser's own controls are not here yet, and that is on
/// purpose.** Range and tilt describe a display, the display arrives with
/// AM-A2's panel, and a control that drives nothing is the control-less
/// feature this project found four of at Phase Gate 4.
const W_AUTO_GAIN: usize = BANDS * PER_BAND;
/// Index of the output trim.
const W_OUTPUT: usize = W_AUTO_GAIN + 1;

impl Whetstone {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            core: Core::new(48_000.0, 512),
            // ⚠ The studio's own glide (`wavelyne_studio::util::Glide`), so
            // the two halves of one trim move together.
            beyond: Smoothed::seconds(1.0, f64::from(GLIDE_TIME_CONSTANT_MS) / 1_000.0),
            sample_rate: 48_000.0,
        }
    }

    /// The four bands the controls currently ask for.
    fn bands(&self) -> [EqBand; BANDS] {
        core::array::from_fn(|index| {
            let base = index * PER_BAND;
            let kind = SHAPES
                .get(self.params.index_at(base))
                .copied()
                .unwrap_or(EqKind::Bell);
            band(
                kind,
                self.params.get(base + 1),
                self.params.get(base + 2),
                self.params.get(base + 3),
            )
        })
    }

    /// The compensation auto-gain applies for `bands`, in decibels.
    ///
    /// ⚠ **The bands are designed once, not once per probe** (425.1): a
    /// `response_db` a probe designed all four again — 124 designs a block on
    /// the audio thread, for a curve that cannot change inside it.
    ///
    /// ⛔⛔ **Held to ±[`OUTPUT_RANGE_DB`]** — 425.2's fix review (DR5'). ▶ The
    /// mean of the curve in dB is a cut's stopband more than anything: a High
    /// cut at 100 Hz asks for about +37 dB, a Low cut at 5 kHz +39. The core
    /// held them to +24 while it held the whole output; since DR5 applies the
    /// output past ±24 outside it, the compensation is held here, to the reach
    /// it always had — and the trim's own reach past ±24 stays DR5's. ⚠ One
    /// that is not a number is none, as the core takes one.
    fn auto_gain_db(&self, bands: &[EqBand; BANDS]) -> f64 {
        if !self.params.on(W_AUTO_GAIN) {
            return 0.0;
        }
        #[allow(clippy::cast_possible_truncation)]
        let curve = Response::new(&core_settings(bands, 0.0), self.sample_rate as f32);
        let mut sum = 0.0;
        for step in 0..AUTO_GAIN_PROBES {
            #[allow(clippy::cast_precision_loss)]
            let travel = step as f64 / (AUTO_GAIN_PROBES - 1) as f64;
            let freq = 20.0 * 1_000.0_f64.powf(travel);
            #[allow(clippy::cast_possible_truncation)]
            let db = curve.db_at(freq as f32);
            sum += f64::from(db);
        }
        #[allow(clippy::cast_precision_loss)]
        let mean = sum / AUTO_GAIN_PROBES as f64;
        let range = f64::from(OUTPUT_RANGE_DB);
        if mean.is_finite() {
            (-mean).clamp(-range, range)
        } else {
            0.0
        }
    }

    /// ⛔ **Everything it runs**: the core's settings — the four bands, then
    /// the output trim with the auto-gain's compensation — and, in decibels,
    /// the part of that output past the core's ±24 dB, which it applies
    /// itself (425.2, DR5; see `beyond`). What the panel draws, exactly.
    fn settings(&self) -> (EqSettings, f64) {
        let bands = self.bands();
        let output_db = self.params.get(W_OUTPUT) + self.auto_gain_db(&bands);
        (core_settings(&bands, output_db), beyond_core_db(output_db))
    }

    /// Straight to the controls: the core's filters emptied, the output past
    /// its reach where it should be.
    fn jump(&mut self) {
        let (settings, beyond_db) = self.settings();
        self.core.jump(&settings);
        self.beyond.jump(level::from_db(beyond_db));
    }
}

impl StockDevice for Whetstone {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        self.core = Core::new(sample_rate, max_block);
        self.beyond.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        // ⚠ With the auto-gain it will apply, not without it — `prepare` used
        // to jump to the Output alone and glide to the compensated trim on the
        // first block of every build.
        self.jump();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⚠ The minimum-phase path is zero latency, exactly. When the
        // linear-phase path arrives it reports its own, and the graph
        // compensates it — see the module note.
        0
    }

    fn reset(&mut self) {
        self.jump();
    }

    fn curve_db_at(&self, freq_hz: f64) -> Option<f64> {
        // ⛔ 425.2 (DR5): the core's curve and the output past its reach — the
        // level the controls ask for, which is the level it plays.
        let (settings, beyond_db) = self.settings();
        #[allow(clippy::cast_possible_truncation)]
        let db = response_db(&settings, freq_hz as f32, self.sample_rate as f32);
        Some(f64::from(db) + beyond_db)
    }

    fn process(&mut self, block: &mut Block<'_>) {
        // ⛔ The settings once per block — four bands and a trim, and the
        // auto-gain's 31 probes only when it is on. Every glide in the core is
        // the core's.
        let (settings, beyond_db) = self.settings();
        self.core.process(&settings, block);
        // ⛔ 425.2 (DR5): the output past the core's ±24 dB, after it, per
        // sample. ⚠ At unity and going nowhere — every setting inside ±24 —
        // not a multiply at all, so the core's bits come out.
        self.beyond.set(level::from_db(beyond_db));
        if self.beyond.rests_at(1.0) {
            return;
        }
        let beyond_from = self.beyond;
        let [left, right] = &mut block.lanes;
        for lane in [&mut *left, &mut *right] {
            let mut beyond = beyond_from;
            for sample in lane.iter_mut() {
                *sample *= beyond.advance();
            }
            self.beyond = beyond;
        }
    }
}

/// `Hilt` — the fast four-band channel strip.
pub(crate) struct Hilt {
    /// Its controls.
    params: Params,
    /// ⛔ The studio's EQ — see the module note: high pass, low shelf, low
    /// mid, high mid, high shelf.
    core: Core,
    /// The rate it was prepared at.
    sample_rate: f64,
}

/// `Hilt`'s control indices, in panel order.
mod hilt {
    /// High pass corner.
    pub(super) const HIGH_PASS: usize = 0;
    /// Low shelf gain.
    pub(super) const LOW_GAIN: usize = 1;
    /// Low shelf frequency.
    pub(super) const LOW_FREQ: usize = 2;
    /// Low mid gain.
    pub(super) const LOW_MID_GAIN: usize = 3;
    /// Low mid frequency.
    pub(super) const LOW_MID_FREQ: usize = 4;
    /// High mid gain.
    pub(super) const HIGH_MID_GAIN: usize = 5;
    /// High mid frequency.
    pub(super) const HIGH_MID_FREQ: usize = 6;
    /// Shared mid Q.
    pub(super) const MID_Q: usize = 7;
    /// High shelf gain.
    pub(super) const HIGH_GAIN: usize = 8;
    /// High shelf frequency.
    pub(super) const HIGH_FREQ: usize = 9;
    /// Output.
    pub(super) const OUTPUT: usize = 10;
}

impl Hilt {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            core: Core::new(48_000.0, 512),
            sample_rate: 48_000.0,
        }
    }

    /// The five bands the controls currently ask for, and the output.
    fn settings(&self) -> EqSettings {
        let q = self.params.get(hilt::MID_Q);
        let flat = core::f64::consts::FRAC_1_SQRT_2;
        core_settings(
            &[
                // ⚠ 18 dB/oct is three poles; two second-order sections would
                // be 24. One section at the Butterworth Q is the honest
                // 12 dB/oct this build has, and the panel says "High Pass"
                // rather than a slope.
                band(
                    EqKind::HighPass12,
                    self.params.get(hilt::HIGH_PASS),
                    0.0,
                    flat,
                ),
                band(
                    EqKind::LowShelf,
                    self.params.get(hilt::LOW_FREQ),
                    self.params.get(hilt::LOW_GAIN),
                    flat,
                ),
                band(
                    EqKind::Bell,
                    self.params.get(hilt::LOW_MID_FREQ),
                    self.params.get(hilt::LOW_MID_GAIN),
                    q,
                ),
                band(
                    EqKind::Bell,
                    self.params.get(hilt::HIGH_MID_FREQ),
                    self.params.get(hilt::HIGH_MID_GAIN),
                    q,
                ),
                band(
                    EqKind::HighShelf,
                    self.params.get(hilt::HIGH_FREQ),
                    self.params.get(hilt::HIGH_GAIN),
                    flat,
                ),
            ],
            self.params.get(hilt::OUTPUT),
        )
    }
}

impl StockDevice for Hilt {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        self.core = Core::new(sample_rate, max_block);
        self.settle();
    }

    fn settle(&mut self) {
        let settings = self.settings();
        self.core.jump(&settings);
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
        let settings = self.settings();
        self.core.jump(&settings);
    }

    fn curve_db_at(&self, freq_hz: f64) -> Option<f64> {
        #[allow(clippy::cast_possible_truncation)]
        let db = response_db(&self.settings(), freq_hz as f32, self.sample_rate as f32);
        Some(f64::from(db))
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let settings = self.settings();
        self.core.process(&settings, block);
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Temper
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **The corners `Temper`'s low section offers**, in its selector's order.
const TEMPER_LOW_HZ: [f64; 4] = [20.0, 30.0, 60.0, 100.0];
/// The bands its high boost offers.
const TEMPER_BOOST_HZ: [f64; 7] = [
    3_000.0, 4_000.0, 5_000.0, 8_000.0, 10_000.0, 12_000.0, 16_000.0,
];
/// The corners its high cut offers.
const TEMPER_CUT_HZ: [f64; 3] = [5_000.0, 10_000.0, 20_000.0];

/// ⛔ **How far above the boost's corner the cut's corner sits.**
///
/// ▶ **This one number is the whole device.** In a passive Pultec-style network
/// the boost and the cut are not two independent controls: they share the
/// inductor, and the cut's shunt path is tuned above the boost's series
/// resonance. So turning both up does not cancel — it leaves a lift underneath
/// and a dip just above, which is the sound every engineer who has ever said
/// "boost and cut the same frequency" is reaching for.
///
/// ⚠ **Measured against the spec, not chosen.** § 2's acceptance for `Temper` is
/// 6 dB of boost against 6 dB of cut giving **+2.1 dB ±0.3** in the shelf and
/// **−1.4 dB ±0.2 at 180 Hz** with the corner at 100 Hz.
/// `the_low_boost_and_cut_interact_the_way_a_passive_network_does` is that
/// number, and these two constants were tuned to meet it rather than the
/// tolerance being widened to meet them: they give **+2.04 dB** and
/// **−1.37 dB**.
///
/// ⚠ **1.8 puts the cut's corner at 180 Hz** when the boost is at 100 — which
/// is where the spec says the notch is, and it is where the notch is because a
/// shelf's greatest slope is at its own corner. The number was found by search
/// and then turned out to mean something, which is the right way round.
const TEMPER_CUT_SPREAD: f64 = 1.8;

/// ⛔ **How much of the cut's nominal depth the shared inductor actually
/// delivers.** See [`TEMPER_CUT_SPREAD`]: the boost path loads the cut path, so
/// a cut knob at 6 dB shunts less than 6 dB out of the network.
const TEMPER_CUT_LOADING: f64 = 0.65;

/// The Q the cut and the high shelf run at. ⚠ Flat, because only the boost's
/// resonance is under the Bandwidth control.
const TEMPER_FLAT_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

/// ⛔ How many times `Temper` oversamples its drive stage.
const TEMPER_OVERSAMPLE: usize = 4;

/// How many filter sections `Temper` runs per channel.
const TEMPER_SECTIONS: usize = 4;

/// `Temper`'s control indices, in panel order.
mod temper {
    /// Low boost, in decibels.
    pub(super) const LOW_BOOST: usize = 0;
    /// Low cut, in decibels.
    pub(super) const LOW_CUT: usize = 1;
    /// Which of the four low corners.
    pub(super) const LOW_FREQ: usize = 2;
    /// The boost shelf's resonance.
    pub(super) const BANDWIDTH: usize = 3;
    /// High boost, in decibels.
    pub(super) const HIGH_BOOST: usize = 4;
    /// Which of the seven boost bands.
    pub(super) const BOOST_BAND: usize = 5;
    /// High cut, in decibels.
    pub(super) const HIGH_CUT: usize = 6;
    /// Which of the three high-cut corners.
    pub(super) const HIGH_CUT_FREQ: usize = 7;
    /// Drive into the make-up stage.
    pub(super) const DRIVE: usize = 8;
    /// Left/right or mid/side.
    pub(super) const MID_SIDE: usize = 9;
    /// Output trim.
    pub(super) const OUTPUT: usize = 10;
}

/// `Temper` — the passive-style program equaliser.
///
/// ⚠ **The honest limit, per § 5.** The spec asks for the network to be *solved*
/// as a fourth-order nodal state-space. What is built is the network's
/// *behaviour* — the boost and cut sharing a corner, with the loading that
/// produces — as four TPT sections, plus the make-up stage as an oversampled
/// nonlinearity rather than as a valve amplifier with its own supply. The
/// interaction a producer reaches this device for is the part that is modelled,
/// and it is measured against the spec's own numbers; the topology underneath
/// it is not the circuit.
pub(crate) struct Temper {
    /// Its controls.
    params: Params,
    /// Low boost, low cut, high boost, high cut — per channel.
    /// ⚠ See `Whetstone::bands` for why the state is per channel.
    sections: [[Svf; TEMPER_SECTIONS]; CHANNELS],
    /// The drive stage's nonlinearity, one per channel.
    shapers: [Shaper; CHANNELS],
    /// The drive stage's oversampler, one per channel.
    ///
    /// ⛔ **One each, not one shared.** An oversampler holds delay lines, and
    /// two channels through one puts each channel's history into the other's
    /// output — see `drive.rs`, where this is the same rule and the same gate.
    oversamplers: [Oversampler; CHANNELS],
    /// One lane's worth of scratch for the oversampled pass. ⚠ Allocated in
    /// `prepare`.
    scratch: Vec<f64>,
    /// Output trim, smoothed.
    trim: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Temper {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            sections: [[Svf::default(); TEMPER_SECTIONS]; CHANNELS],
            shapers: [Shaper::new(Curve::Tanh); CHANNELS],
            oversamplers: [
                Oversampler::new(TEMPER_OVERSAMPLE, 1),
                Oversampler::new(TEMPER_OVERSAMPLE, 1),
            ],
            scratch: Vec::new(),
            trim: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// The low section's corner, in hertz.
    fn low_hz(&self) -> f64 {
        TEMPER_LOW_HZ
            .get(self.params.index_at(temper::LOW_FREQ))
            .copied()
            .unwrap_or(100.0)
    }

    /// ⛔ **The four sections the controls currently ask for.**
    ///
    /// ⚠ The order matters only for reading: they are cascaded, and a cascade
    /// of minimum-phase sections commutes.
    fn bands(&self) -> [Band; TEMPER_SECTIONS] {
        let low_hz = self.low_hz();
        let bandwidth = self.params.get(temper::BANDWIDTH);
        let boost_hz = TEMPER_BOOST_HZ
            .get(self.params.index_at(temper::BOOST_BAND))
            .copied()
            .unwrap_or(10_000.0);
        let cut_hz = TEMPER_CUT_HZ
            .get(self.params.index_at(temper::HIGH_CUT_FREQ))
            .copied()
            .unwrap_or(10_000.0);
        [
            // ⛔ The boost is the resonant one; Bandwidth is its Q.
            Band::low_shelf(low_hz, bandwidth, self.params.get(temper::LOW_BOOST)),
            // ⛔ **And the cut sits ABOVE it, at reduced depth.** See
            // `TEMPER_CUT_SPREAD`.
            Band::low_shelf(
                low_hz * TEMPER_CUT_SPREAD,
                TEMPER_FLAT_Q,
                -self.params.get(temper::LOW_CUT) * TEMPER_CUT_LOADING,
            ),
            Band::bell(boost_hz, bandwidth, self.params.get(temper::HIGH_BOOST)),
            Band::high_shelf(cut_hz, TEMPER_FLAT_Q, -self.params.get(temper::HIGH_CUT)),
        ]
    }

    /// The curve the panel draws, at one frequency.
    fn response_db_at(&self, freq_hz: f64) -> f64 {
        self.bands()
            .iter()
            .map(|band| {
                band.coefficients(self.sample_rate)
                    .magnitude_db_at(freq_hz, self.sample_rate)
            })
            .sum()
    }
}

impl StockDevice for Temper {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        let bands = self.bands();
        for channel in 0..CHANNELS {
            for (section, band) in self.sections[channel].iter_mut().zip(bands) {
                *section = Svf::new(band, sample_rate);
            }
            self.oversamplers[channel] = Oversampler::new(TEMPER_OVERSAMPLE, max_block.max(1));
            self.shapers[channel] = Shaper::new(Curve::Tanh);
        }
        self.scratch = vec![0.0; max_block.max(1)];
        self.trim.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.trim
            .jump(level::from_db(self.params.get(temper::OUTPUT)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **Zero when the drive is off, because the oversampler is skipped.**
        // A device that declared its oversampler's latency at every setting
        // would have the graph delaying every other track for a stage that is
        // not running; one that declared zero while running it would put the
        // track early. Both are wrong, and this is the third answer.
        if self.params.get(temper::DRIVE) <= 0.0 {
            return 0;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = self.oversamplers[0].latency_samples().round().max(0.0) as u32;
        samples
    }

    fn reset(&mut self) {
        for channel in 0..CHANNELS {
            for section in &mut self.sections[channel] {
                section.reset();
            }
            self.shapers[channel].reset();
            self.oversamplers[channel].reset();
        }
        self.scratch.fill(0.0);
    }

    fn curve_db_at(&self, freq_hz: f64) -> Option<f64> {
        Some(self.response_db_at(freq_hz) + self.params.get(temper::OUTPUT))
    }

    fn process(&mut self, block: &mut Block<'_>) {
        // ⛔ Designed once per block for both channels: the design is shared,
        // the integrators are not.
        let designs = self.bands().map(|band| band.coefficients(self.sample_rate));
        for channel in &mut self.sections {
            for (section, design) in channel.iter_mut().zip(designs) {
                section.set_coefficients(design);
            }
        }
        self.trim
            .set(level::from_db(self.params.get(temper::OUTPUT)));
        let drive_db = self.params.get(temper::DRIVE);
        let driving = drive_db > 0.0;
        let drive = level::from_db(drive_db);
        // ⚠ The make-up amp's gain comes back out, so Drive is a *character*
        // control rather than a second output knob. Without this the panel has
        // two loudness controls and nobody can hear what the stage does.
        let recover = 1.0 / drive;
        let mid_side = self.params.on(temper::MID_SIDE);

        let frames = block.frames();
        let [left, right] = &mut block.lanes;

        // ⛔ **Mid/side is a change of BASIS, not a mode of the filters.** The
        // sections do not know which they are running on, which is why the
        // matrix is here and applied once.
        if mid_side {
            for index in 0..frames {
                let mid = (left[index] + right[index]) * 0.5;
                let side = (left[index] - right[index]) * 0.5;
                left[index] = mid;
                right[index] = side;
            }
        }

        for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
            for sample in lane.iter_mut() {
                let mut signal = *sample;
                for section in &mut self.sections[channel] {
                    signal = section.process(signal);
                }
                *sample = signal;
            }
            if !driving {
                continue;
            }
            // ⛔ **The drive is oversampled and the filters are not**, because
            // only the nonlinearity makes harmonics that can fold. Running the
            // whole chain at 4× would cost four times as much for four filters
            // that alias no more than they already do.
            let taken = lane.len().min(self.scratch.len());
            self.scratch[..taken].copy_from_slice(&lane[..taken]);
            let shaper = &mut self.shapers[channel];
            if self.oversamplers[channel]
                .run(&mut self.scratch[..taken], |run| {
                    for sample in run.iter_mut() {
                        *sample = shaper.process(*sample * drive) * recover;
                    }
                })
                .is_err()
            {
                // ⚠ A block wider than the oversampler was prepared for runs
                // unoversampled rather than silently doing nothing — the same
                // fallback `drive.rs` takes, and for the same reason.
                for sample in &mut self.scratch[..taken] {
                    *sample = shaper.process(*sample * drive) * recover;
                }
            }
            lane[..taken].copy_from_slice(&self.scratch[..taken]);
        }

        if mid_side {
            for index in 0..frames {
                let mid = left[index];
                let side = right[index];
                left[index] = mid + side;
                right[index] = mid - side;
            }
        }

        // ⛔ Per SAMPLE (CRD16) — see `Whetstone::process`.
        let trim_from = self.trim;
        for lane in [&mut *left, &mut *right] {
            let mut trim = trim_from;
            for sample in lane.iter_mut() {
                *sample *= trim.advance();
            }
            self.trim = trim;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{measure_db_at, measure_latency, silence_in_silence_out};

    #[test]
    fn the_index_constants_name_the_controls_the_registry_has() {
        // ⛔ Two answers to one question. Reordering the panel without moving
        // these would point the frequency knob at the gain — a device that
        // works and is wrong.
        let spec = registry::find("whetstone").expect("in the roster");
        assert_eq!(spec.params[0].id, "shape1");
        assert_eq!(spec.params[1].id, "freq1");
        assert_eq!(spec.params[2].id, "gain1");
        assert_eq!(spec.params[3].id, "q1");
        assert_eq!(spec.params[W_AUTO_GAIN].id, "auto_gain");
        assert_eq!(spec.params[W_OUTPUT].id, "output");
        assert_eq!(spec.params.len(), W_OUTPUT + 1);

        let hilt = registry::find("hilt").expect("in the roster");
        assert_eq!(hilt.params[hilt::HIGH_PASS].id, "high_pass");
        assert_eq!(hilt.params[hilt::LOW_GAIN].id, "low_gain");
        assert_eq!(hilt.params[hilt::LOW_FREQ].id, "low_freq");
        assert_eq!(hilt.params[hilt::LOW_MID_GAIN].id, "low_mid_gain");
        assert_eq!(hilt.params[hilt::LOW_MID_FREQ].id, "low_mid_freq");
        assert_eq!(hilt.params[hilt::HIGH_MID_GAIN].id, "high_mid_gain");
        assert_eq!(hilt.params[hilt::HIGH_MID_FREQ].id, "high_mid_freq");
        assert_eq!(hilt.params[hilt::MID_Q].id, "mid_q");
        assert_eq!(hilt.params[hilt::HIGH_GAIN].id, "high_gain");
        assert_eq!(hilt.params[hilt::HIGH_FREQ].id, "high_freq");
        assert_eq!(hilt.params[hilt::OUTPUT].id, "output");
        assert_eq!(hilt.params.len(), hilt::OUTPUT + 1);
    }

    #[test]
    fn whetstone_at_its_defaults_is_flat() {
        // ⚠ A device a producer adds and does not touch must change nothing.
        let spec = registry::find("whetstone").expect("in the roster");
        let mut device = Whetstone::new(spec);
        device.prepare(48_000.0, 512);
        for probe in [50.0, 200.0, 1_000.0, 5_000.0, 15_000.0] {
            let measured = measure_db_at(&mut device, probe, 48_000.0);
            assert!(
                measured.abs() < 0.1,
                "flat at {probe} Hz? measured {measured:.3} dB"
            );
        }
    }

    #[test]
    fn a_whetstone_bell_lifts_by_what_its_panel_says() {
        // ⛔ GATE 8 as a device-level check: the curve the panel draws and the
        // audio the DSP makes are one number.
        let spec = registry::find("whetstone").expect("in the roster");
        let mut device = Whetstone::new(spec);
        device.prepare(48_000.0, 512);
        // Band 2 to a bell at 1 kHz, +9 dB, Q 1.
        device.set_param(4, 2.0);
        device.set_param(5, 1_000.0);
        device.set_param(6, 9.0);
        device.set_param(7, 1.0);

        let drawn = device.curve_db_at(1_000.0).expect("it draws a curve");
        assert!(
            (drawn - 9.0).abs() < 0.05,
            "the panel would draw {drawn:.3}"
        );
        let measured = measure_db_at(&mut device, 1_000.0, 48_000.0);
        assert!(
            (measured - drawn).abs() < 0.1,
            "the panel draws {drawn:.3} dB and the audio measured {measured:.3} dB"
        );
    }

    #[test]
    fn auto_gain_is_measured_from_the_curve_rather_than_from_the_knobs() {
        // ⚠ The naive version subtracts the sum of the boosts, which is wrong
        // the moment a cut sits beside a boost. Two bands, one up and one down:
        // the naive answer is 0 dB of compensation and the right one is not.
        let spec = registry::find("whetstone").expect("in the roster");
        let mut device = Whetstone::new(spec);
        device.prepare(48_000.0, 512);
        device.set_param(4, 2.0);
        device.set_param(5, 200.0);
        device.set_param(6, 12.0);
        device.set_param(8, 2.0);
        device.set_param(9, 6_000.0);
        device.set_param(10, -3.0);
        device.set_param(W_AUTO_GAIN, 1.0);

        let compensation = device.auto_gain_db(&device.bands());
        assert!(compensation < 0.0, "a net boost was not compensated");
        assert!(
            compensation.abs() > 0.2,
            "compensation of {compensation:.3} dB is the naive answer"
        );
    }

    /// ⛔⛔ 425.2 follow-up (DR5): **`Precision EQ` past the core's ±24 dB is
    /// as loud as its controls say, and draws what it plays.** ▶ Since
    /// TASK-411 the Output Trim and the auto-gain's compensation go into the
    /// studio's EQ as one output, which it holds to ±24 dB
    /// (`EqSettings::clamped`): a trim of −24 with a +12 dB shelf compensated
    /// asked for about −35 and played −24 — some 11 dB louder than the
    /// controls say, the curve drawing the clamped −24. ⚠ Inside ±24 the
    /// output is the core's own, bit for bit.
    #[test]
    fn precision_eq_past_the_cores_travel_is_as_loud_as_its_controls_say() {
        let spec = registry::find("whetstone").expect("in the roster");
        let mut device = Whetstone::new(spec);
        device.prepare(48_000.0, 512);
        // Band 1 a low shelf at 20 kHz, +12 dB: everything lifted, so the
        // auto-gain takes about 12 dB back off.
        device.set_param(0, 1.0);
        device.set_param(1, 20_000.0);
        device.set_param(2, 12.0);
        device.set_param(3, 0.707);
        device.set_param(W_AUTO_GAIN, 1.0);
        device.set_param(W_OUTPUT, -24.0);
        device.settle();
        let bands = device.bands();
        let asked = device.params.get(W_OUTPUT) + device.auto_gain_db(&bands);
        assert!(asked < -34.0, "the controls ask for only {asked:.2} dB");
        let shelf = f64::from(response_db(&core_settings(&bands, 0.0), 1_000.0, 48_000.0));
        let expected = asked + shelf;
        let drawn = device.curve_db_at(1_000.0).expect("it draws a curve");
        assert!(
            (drawn - expected).abs() < 0.05,
            "the controls ask for {expected:.2} dB at 1 kHz and the panel draws {drawn:.2}"
        );
        let measured = measure_db_at(&mut device, 1_000.0, 48_000.0);
        assert!(
            (measured - expected).abs() < 0.1,
            "the controls ask for {expected:.2} dB at 1 kHz and the audio measured {measured:.2}"
        );

        // ⚠ Inside ±24, the device's bits are the core's own.
        device.set_param(W_OUTPUT, -6.0);
        device.settle();
        let (settings, beyond_db) = device.settings();
        assert!(beyond_db == 0.0, "−6 dB with its compensation passed ±24");
        assert!(settings.output_db.abs() < 24.0);
        let mut bare = Core::new(48_000.0, 512);
        bare.jump(&settings);
        let tone = crate::testing::sine(1_000.0, 0.3, 4_096, 48_000.0);
        let (left, _) = crate::testing::render_stereo(&mut device, &tone, &tone, 128);
        let mut expected_left = Vec::new();
        for piece in tone.chunks(128) {
            let mut samples: Vec<f64> = piece.iter().chain(piece).copied().collect();
            let mut block = Block::split(&mut samples, crate::device::Context::default());
            bare.process(&settings, &mut block);
            expected_left.extend_from_slice(&samples[..piece.len()]);
        }
        assert_eq!(left.len(), expected_left.len());
        assert!(
            left.iter()
                .zip(&expected_left)
                .all(|(got, want)| got.to_bits() == want.to_bits()),
            "inside ±24 dB the device moved a sample off the core's"
        );
    }

    /// ⛔⛔ 425.2 fix review (DR5'): **the auto-gain never lifts by more than
    /// the ±24 dB it always reached** — hearing safety. ▶ The compensation is
    /// the mean of the curve in dB, which a cut's stopband dominates: a High
    /// cut at 100 Hz asks for about +37 dB, a Low cut at 5 kHz +39. The core
    /// held the whole output to ±24, so they played +24 — until DR5 applied
    /// the output past ±24 outside the core, and they played +37 and +39.
    /// ⚠ Measured and drawn, in each cut's pass band (at a whole number of
    /// cycles of the measurement), with the Output Trim at 0. DR5's own case —
    /// the trim's reach past ±24 — is its test above, still −35.
    #[test]
    fn a_cut_with_auto_gain_is_lifted_no_more_than_24_db() {
        let spec = registry::find("whetstone").expect("in the roster");
        // (Band 1's shape, its corner, a frequency in its pass band.)
        for (shape, corner, pass) in [(4.0, 100.0, 29.296_875), (0.0, 5_000.0, 15_000.0)] {
            let mut device = Whetstone::new(spec);
            device.prepare(48_000.0, 512);
            device.set_param(0, shape);
            device.set_param(1, corner);
            device.set_param(W_AUTO_GAIN, 1.0);
            device.settle();
            let drawn = device.curve_db_at(pass).expect("it draws a curve");
            let measured = measure_db_at(&mut device, pass, 48_000.0);
            assert!(
                drawn <= 24.05 && measured <= 24.1,
                "a cut at {corner} Hz with auto-gain: drawn {drawn:.2} dB and measured {measured:.2} dB in its pass band, past +24"
            );
            assert!(
                drawn > 23.0,
                "a cut at {corner} Hz is no longer compensated: {drawn:.2} dB"
            );
        }
    }

    #[test]
    fn hilt_at_its_defaults_is_flat_above_its_high_pass() {
        let spec = registry::find("hilt").expect("in the roster");
        let mut device = Hilt::new(spec);
        device.prepare(48_000.0, 512);
        for probe in [200.0, 1_000.0, 8_000.0] {
            let measured = measure_db_at(&mut device, probe, 48_000.0);
            assert!(measured.abs() < 0.1, "at {probe} Hz: {measured:.3} dB");
        }
    }

    #[test]
    fn hilt_shelves_and_bells_land_where_the_panel_draws_them() {
        let spec = registry::find("hilt").expect("in the roster");
        let mut device = Hilt::new(spec);
        device.prepare(48_000.0, 512);
        device.set_param(hilt::LOW_GAIN, 6.0);
        device.set_param(hilt::HIGH_MID_GAIN, -8.0);
        device.set_param(hilt::HIGH_MID_FREQ, 3_000.0);
        for probe in [60.0, 3_000.0, 12_000.0] {
            let drawn = device.curve_db_at(probe).expect("it draws a curve");
            let measured = measure_db_at(&mut device, probe, 48_000.0);
            assert!(
                (measured - drawn).abs() < 0.15,
                "at {probe} Hz the panel draws {drawn:.3} and the audio is {measured:.3}"
            );
        }
    }

    #[test]
    fn the_two_channels_do_not_share_a_filter() {
        // ⛔ **The bug a single set of filters would have**, and it is invisible
        // on a mono signal: with one filter for both lanes, the right channel's
        // history leaks into the left and the output is neither channel. Feed
        // silence to one side and a tone to the other — a shared filter leaks.
        let spec = registry::find("hilt").expect("in the roster");
        let mut device = Hilt::new(spec);
        device.prepare(48_000.0, 512);
        device.set_param(hilt::LOW_GAIN, 12.0);
        let tone = crate::testing::sine(200.0, 0.5, 8_192, 48_000.0);
        let quiet = vec![0.0_f64; 8_192];
        let (left, right) = crate::testing::render_stereo(&mut device, &tone, &quiet, 128);
        let leaked = right.iter().fold(0.0_f64, |acc, s| acc.max(s.abs()));
        let passed = left.iter().fold(0.0_f64, |acc, s| acc.max(s.abs()));
        assert!(passed > 0.4, "the tone did not come through: {passed}");
        assert!(leaked < 1e-12, "the channels share state: {leaked}");
    }

    #[test]
    fn no_equaliser_makes_a_sound_out_of_silence() {
        for type_id in ["whetstone", "hilt", "temper"] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }

    // ─────────────────────────────────────────────────────────────────────
    // Temper
    // ─────────────────────────────────────────────────────────────────────

    /// A `Temper` prepared at the gate rate.
    fn temper_device() -> Box<dyn StockDevice> {
        registry::build("temper", 48_000.0, 512).expect("temper is built")
    }

    #[test]
    fn tempers_control_indices_name_the_controls_the_registry_has() {
        let spec = registry::find("temper").expect("in the roster");
        for (index, id) in [
            (temper::LOW_BOOST, "low_boost"),
            (temper::LOW_CUT, "low_cut"),
            (temper::LOW_FREQ, "low_freq"),
            (temper::BANDWIDTH, "bandwidth"),
            (temper::HIGH_BOOST, "high_boost"),
            (temper::BOOST_BAND, "boost_band"),
            (temper::HIGH_CUT, "high_cut"),
            (temper::HIGH_CUT_FREQ, "high_cut_freq"),
            (temper::DRIVE, "drive"),
            (temper::MID_SIDE, "mid_side"),
            (temper::OUTPUT, "output"),
        ] {
            assert_eq!(spec.params[index].id, id, "index {index}");
        }
        assert_eq!(spec.params.len(), 11);
    }

    #[test]
    fn the_selector_labels_name_the_frequencies_the_dsp_uses() {
        // ⛔ *"When two pieces of code can answer the same question, add a test
        // that they agree."* A panel that says 60 Hz and a filter that sits at
        // 100 is a device nobody can find by ear, and nothing else would catch
        // it: both lists are correct on their own.
        let spec = registry::find("temper").expect("in the roster");
        let cases: [(usize, &[f64]); 3] = [
            (temper::LOW_FREQ, &TEMPER_LOW_HZ),
            (temper::BOOST_BAND, &TEMPER_BOOST_HZ),
            (temper::HIGH_CUT_FREQ, &TEMPER_CUT_HZ),
        ];
        for (index, frequencies) in cases {
            let labels = spec.params[index].choices;
            assert_eq!(labels.len(), frequencies.len(), "index {index}");
            for (label, hertz) in labels.iter().zip(frequencies) {
                let spoken = if *hertz >= 1_000.0 {
                    format!("{} kHz", hertz / 1_000.0)
                } else {
                    format!("{hertz} Hz")
                };
                assert_eq!(*label, spoken, "index {index}");
            }
        }
    }

    #[test]
    fn the_low_boost_and_cut_interact_the_way_a_passive_network_does() {
        // ⛔⛔ **THE ACCEPTANCE CRITERION FOR THIS DEVICE**, from § 2: 6 dB of
        // boost against 6 dB of cut at 100 Hz gives a **+2.1 dB ±0.3** shelf
        // lift with a **−1.4 dB ±0.2** notch at 180 Hz.
        //
        // ▶ **And it is the whole reason the device exists.** Two independent
        // shelves at the same corner cancel exactly, which is a device with two
        // controls that do nothing when both are used — which is what every
        // "Pultec" built from a parametric equaliser actually is.
        let mut device = temper_device();
        device.set_param(temper::LOW_FREQ, 3.0); // 100 Hz
        device.set_param(temper::LOW_BOOST, 6.0);
        device.set_param(temper::LOW_CUT, 6.0);

        let shelf = device.curve_db_at(30.0).expect("temper draws a curve");
        assert!(
            (shelf - 2.1).abs() <= 0.3,
            "the shelf lifted {shelf:.3} dB where the spec asks for 2.1 ±0.3"
        );
        let notch = device.curve_db_at(180.0).expect("temper draws a curve");
        assert!(
            (notch - -1.4).abs() <= 0.2,
            "the notch reached {notch:.3} dB where the spec asks for −1.4 ±0.2"
        );
    }

    #[test]
    fn the_curve_temper_draws_is_the_curve_temper_applies() {
        // ⛔ Gate 8, made structural: the panel, the analyser and this
        // measurement all go through `curve_db_at`, so a device whose drawing
        // disagreed with its sound could not exist. ⚠ Drive off — a
        // nonlinearity has no single magnitude response to compare against.
        let mut device = temper_device();
        device.set_param(temper::LOW_FREQ, 3.0);
        device.set_param(temper::LOW_BOOST, 8.0);
        device.set_param(temper::LOW_CUT, 4.0);
        device.set_param(temper::HIGH_BOOST, 5.0);
        device.set_param(temper::HIGH_CUT, 3.0);

        for probe in [40.0, 100.0, 250.0, 1_000.0, 6_000.0, 10_000.0] {
            let drawn = device.curve_db_at(probe).expect("temper draws a curve");
            let mut measured_device = temper_device();
            for index in 0..registry::find("temper")
                .expect("in the roster")
                .params
                .len()
            {
                measured_device.set_param(index, device.param(index));
            }
            let measured = measure_db_at(measured_device.as_mut(), probe, 48_000.0);
            assert!(
                (drawn - measured).abs() < 0.25,
                "at {probe} Hz the panel draws {drawn:.3} dB and the audio does {measured:.3} dB"
            );
        }
    }

    #[test]
    fn temper_declares_no_latency_until_its_drive_is_on() {
        // ⛔ **Two answers, and both have to be right.** The graph delays every
        // other track by what this reports, so a device that claimed its
        // oversampler's latency with the stage switched off would pull the
        // whole session back for nothing — and one that claimed zero with it
        // running would put this track early.
        let mut device = temper_device();
        assert_eq!(device.latency_samples(), 0);
        assert_eq!(
            measure_latency(device.as_mut(), 4_096),
            Some(0),
            "a Temper with no drive is not on time"
        );

        device.set_param(temper::DRIVE, 6.0);
        let declared = device.latency_samples() as usize;
        assert!(declared > 0, "the drive stage declared no latency");
        let measured = measure_latency(device.as_mut(), 4_096).expect("an impulse came out");
        assert!(
            measured.abs_diff(declared) <= 1,
            "declared {declared} and measured {measured}"
        );
    }

    #[test]
    fn mid_side_processing_leaves_the_sides_where_they_were() {
        // ⚠ The matrix has to round-trip: a device switched to mid/side with
        // every band flat must still be the signal it was handed. ⛔ The bug it
        // catches is a matrix applied once — a stereo image collapsed or
        // doubled the moment the selector moved.
        let left = crate::testing::sine(400.0, 0.4, 4_096, 48_000.0);
        let right = crate::testing::sine(1_700.0, 0.25, 4_096, 48_000.0);
        let mut device = temper_device();
        device.set_param(temper::MID_SIDE, 1.0);
        let (out_left, out_right) =
            crate::testing::render_stereo(device.as_mut(), &left, &right, 128);
        for (index, (got, want)) in out_left.iter().zip(&left).enumerate() {
            assert!(
                (got - want).abs() < 1e-9,
                "left {index} came back {got} rather than {want}"
            );
        }
        for (index, (got, want)) in out_right.iter().zip(&right).enumerate() {
            assert!(
                (got - want).abs() < 1e-9,
                "right {index} came back {got} rather than {want}"
            );
        }
    }

    #[test]
    fn tempers_two_channels_do_not_share_an_oversampler() {
        // ⛔ The same rule `drive.rs` states and gates: an oversampler holds
        // delay lines, and two channels through one puts each channel's
        // history into the other's output.
        let tone = crate::testing::sine(300.0, 0.6, 8_192, 48_000.0);
        let quiet = vec![0.0_f64; 8_192];
        let mut device = temper_device();
        device.set_param(temper::DRIVE, 9.0);
        let (left, right) = crate::testing::render_stereo(device.as_mut(), &tone, &quiet, 128);
        let leaked = right.iter().fold(0.0_f64, |acc, s| acc.max(s.abs()));
        let passed = left.iter().fold(0.0_f64, |acc, s| acc.max(s.abs()));
        assert!(passed > 0.3, "the tone did not come through: {passed}");
        assert!(leaked < 1e-9, "the channels share an oversampler: {leaked}");
    }
}
