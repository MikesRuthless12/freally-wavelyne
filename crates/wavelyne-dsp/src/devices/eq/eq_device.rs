use super::{band, core_settings, Core};
use crate::device::{Block, DeviceSpec, StockDevice};
use crate::devices::{Params, Smoothed};
use crate::level;
use wavelyne_studio::eq::{response_db, EqBand, EqKind, EqSettings, Response, OUTPUT_RANGE_DB};
use wavelyne_studio::util::GLIDE_TIME_CONSTANT_MS;

/// The kinds an `Wavelyne EQ` band offers, in its selector's order: low cut, low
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

/// How many bands `Wavelyne EQ` has. ⚠ See the module note.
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

/// `Wavelyne EQ` — surgical parametric EQ.
pub(crate) struct EqDevice {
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
pub(super) const W_AUTO_GAIN: usize = BANDS * PER_BAND;

/// Index of the output trim.
pub(super) const W_OUTPUT: usize = W_AUTO_GAIN + 1;

impl EqDevice {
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

impl StockDevice for EqDevice {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::measure_db_at;

    #[test]
    fn eq_at_its_defaults_is_flat() {
        // ⚠ A device a producer adds and does not touch must change nothing.
        let spec = registry::find("eq").expect("in the roster");
        let mut device = EqDevice::new(spec);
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
    fn an_eq_bell_lifts_by_what_its_panel_says() {
        // ⛔ GATE 8 as a device-level check: the curve the panel draws and the
        // audio the DSP makes are one number.
        let spec = registry::find("eq").expect("in the roster");
        let mut device = EqDevice::new(spec);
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
        let spec = registry::find("eq").expect("in the roster");
        let mut device = EqDevice::new(spec);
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

    /// ⛔⛔ 425.2 follow-up (DR5): **`Wavelyne EQ` past the core's ±24 dB is
    /// as loud as its controls say, and draws what it plays.** ▶ Since
    /// TASK-411 the Output Trim and the auto-gain's compensation go into the
    /// studio's EQ as one output, which it holds to ±24 dB
    /// (`EqSettings::clamped`): a trim of −24 with a +12 dB shelf compensated
    /// asked for about −35 and played −24 — some 11 dB louder than the
    /// controls say, the curve drawing the clamped −24. ⚠ Inside ±24 the
    /// output is the core's own, bit for bit.
    #[test]
    fn precision_eq_past_the_cores_travel_is_as_loud_as_its_controls_say() {
        let spec = registry::find("eq").expect("in the roster");
        let mut device = EqDevice::new(spec);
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
        let spec = registry::find("eq").expect("in the roster");
        // (Band 1's shape, its corner, a frequency in its pass band.)
        for (shape, corner, pass) in [(4.0, 100.0, 29.296_875), (0.0, 5_000.0, 15_000.0)] {
            let mut device = EqDevice::new(spec);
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
}
