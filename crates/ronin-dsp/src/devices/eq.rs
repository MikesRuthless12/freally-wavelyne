//! `Whetstone` and `Hilt` — the two equalisers.
//!
//! ⚠ **The honest limit, per `build-audio-midi-prompts.md` § 5.** The spec's
//! `Whetstone` row asks for **twelve** bands, cascaded cuts to 96 dB/oct and a
//! 32768-tap linear-phase path beside the minimum-phase one. What is built is
//! **four** fully parametric bands on the minimum-phase path. The band count
//! and the phase mode are the two things a producer would notice, so they are
//! written here and in the CHANGELOG rather than left for one to find: the
//! panel shows four bands and no phase switch, so nothing on screen claims
//! otherwise, and [`crate::filter::Cascade`] is already the steep-cut mechanism
//! the twelfth band will use.

use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Params, Smoothed};
use crate::filter::{Band, Shape, Svf};
use crate::level;

/// The six shapes a `Whetstone` band offers, in its selector's order.
const SHAPES: [Shape; 6] = [
    Shape::HighPass,
    Shape::LowShelf,
    Shape::Bell,
    Shape::HighShelf,
    Shape::LowPass,
    Shape::Notch,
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
/// [`crate::filter::Coefficients::magnitude_db_at`] the panel draws — and takes
/// its mean.
const AUTO_GAIN_PROBES: usize = 31;

/// `Whetstone` — surgical parametric EQ.
pub(crate) struct Whetstone {
    /// Its controls.
    params: Params,
    /// ⛔ **One filter per band, PER CHANNEL.**
    ///
    /// ⚠ A filter is state, and two channels through one filter is not an
    /// equaliser — it is a mono sum with the second channel's history in it.
    /// The coefficients are shared because they are the *design*; the
    /// integrators are not because they are the *signal*.
    bands: [[Svf; BANDS]; CHANNELS],
    /// Output trim, smoothed so a drag does not step.
    trim: Smoothed,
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
            bands: [[Svf::default(); BANDS]; CHANNELS],
            trim: Smoothed::new(0.0, 4.0),
            sample_rate: 48_000.0,
        }
    }

    /// The band description control `index` currently asks for.
    fn band(&self, index: usize) -> Band {
        let base = index * PER_BAND;
        let shape = SHAPES
            .get(self.params.index_at(base))
            .copied()
            .unwrap_or(Shape::Bell);
        Band {
            shape,
            freq_hz: self.params.get(base + 1),
            q: self.params.get(base + 3),
            gain_db: self.params.get(base + 2),
        }
    }

    /// ⛔ **The curve the panel draws**, at one frequency, in decibels.
    ///
    /// Reached through [`StockDevice::curve_db_at`] so the panel, the analyser
    /// overlay and the gate all ask one function. See [`crate::filter`]'s
    /// header.
    fn response_db_at(&self, freq_hz: f64) -> f64 {
        let mut total = 0.0;
        for index in 0..BANDS {
            total += self
                .band(index)
                .coefficients(self.sample_rate)
                .magnitude_db_at(freq_hz, self.sample_rate);
        }
        total
    }

    /// The compensation auto-gain applies, in decibels.
    fn auto_gain_db(&self) -> f64 {
        if !self.params.on(W_AUTO_GAIN) {
            return 0.0;
        }
        let mut sum = 0.0;
        for step in 0..AUTO_GAIN_PROBES {
            #[allow(clippy::cast_precision_loss)]
            let travel = step as f64 / (AUTO_GAIN_PROBES - 1) as f64;
            let freq = 20.0 * 1_000.0_f64.powf(travel);
            sum += self.response_db_at(freq);
        }
        #[allow(clippy::cast_precision_loss)]
        let mean = sum / AUTO_GAIN_PROBES as f64;
        -mean
    }
}

impl StockDevice for Whetstone {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        for index in 0..BANDS {
            let band = self.band(index);
            for channel in 0..CHANNELS {
                self.bands[channel][index] = Svf::new(band, sample_rate);
            }
        }
        self.trim.jump(level::from_db(self.params.get(W_OUTPUT)));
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
        for channel in &mut self.bands {
            for band in channel {
                band.reset();
            }
        }
    }

    fn curve_db_at(&self, freq_hz: f64) -> Option<f64> {
        Some(self.response_db_at(freq_hz) + self.params.get(W_OUTPUT) + self.auto_gain_db())
    }

    fn process(&mut self, block: &mut Block<'_>) {
        // ⛔ Coefficients once per block, not once per sample — and once per
        // block for BOTH channels, because the design is shared even though
        // the state is not. Four `tan` and four `powf` per block is nothing;
        // per sample per channel it is the device.
        for index in 0..BANDS {
            let band = self.band(index);
            for channel in 0..CHANNELS {
                self.bands[channel][index].set(band, self.sample_rate);
            }
        }
        // ⚠ Computed before the borrow, not inside it: `auto_gain_db` walks
        // the bands, which needs `&self` while `trim` needs `&mut self`.
        let compensation = self.auto_gain_db();
        self.trim
            .set(level::from_db(self.params.get(W_OUTPUT) + compensation));
        // ⚠ Advanced ONCE per block, not once per channel: two advances would
        // move the smoothing at twice the rate the token says.
        let trim = self.trim.advance();

        for (lane, bands) in block.lanes.iter_mut().zip(self.bands.iter_mut()) {
            for sample in lane.iter_mut() {
                let mut signal = *sample;
                for band in bands.iter_mut() {
                    signal = band.process(signal);
                }
                *sample = signal * trim;
            }
        }
    }
}

/// `Hilt` — the fast four-band channel strip.
pub(crate) struct Hilt {
    /// Its controls.
    params: Params,
    /// High pass, low shelf, low mid, high mid, high shelf — per channel.
    /// ⚠ See `Whetstone::bands` for why the state is per channel and the
    /// coefficients are not.
    stages: [[Svf; 5]; CHANNELS],
    /// Output, smoothed.
    output: Smoothed,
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
            stages: [[Svf::default(); 5]; CHANNELS],
            output: Smoothed::new(1.0, 4.0),
            sample_rate: 48_000.0,
        }
    }

    /// The five bands the controls currently ask for.
    fn bands(&self) -> [Band; 5] {
        let q = self.params.get(hilt::MID_Q);
        [
            // ⚠ 18 dB/oct is three poles; two second-order sections would be
            // 24. One section at a raised Q is the honest 12 dB/oct this build
            // has, and the panel says "High Pass" rather than a slope.
            Band::high_pass(
                self.params.get(hilt::HIGH_PASS),
                core::f64::consts::FRAC_1_SQRT_2,
            ),
            Band::low_shelf(
                self.params.get(hilt::LOW_FREQ),
                core::f64::consts::FRAC_1_SQRT_2,
                self.params.get(hilt::LOW_GAIN),
            ),
            Band::bell(
                self.params.get(hilt::LOW_MID_FREQ),
                q,
                self.params.get(hilt::LOW_MID_GAIN),
            ),
            Band::bell(
                self.params.get(hilt::HIGH_MID_FREQ),
                q,
                self.params.get(hilt::HIGH_MID_GAIN),
            ),
            Band::high_shelf(
                self.params.get(hilt::HIGH_FREQ),
                core::f64::consts::FRAC_1_SQRT_2,
                self.params.get(hilt::HIGH_GAIN),
            ),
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

impl StockDevice for Hilt {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        // ⚠ The bands are read before the stages are borrowed: `bands` needs
        // `&self` and `stages.iter_mut` holds `&mut self`.
        let bands = self.bands();
        for channel in &mut self.stages {
            for (stage, band) in channel.iter_mut().zip(bands) {
                *stage = Svf::new(band, sample_rate);
            }
        }
        self.output
            .jump(level::from_db(self.params.get(hilt::OUTPUT)));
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
        for channel in &mut self.stages {
            for stage in channel {
                stage.reset();
            }
        }
    }

    fn curve_db_at(&self, freq_hz: f64) -> Option<f64> {
        Some(self.response_db_at(freq_hz) + self.params.get(hilt::OUTPUT))
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let bands = self.bands();
        for channel in &mut self.stages {
            for (stage, band) in channel.iter_mut().zip(bands) {
                stage.set(band, self.sample_rate);
            }
        }
        self.output
            .set(level::from_db(self.params.get(hilt::OUTPUT)));
        let output = self.output.advance();

        for (lane, stages) in block.lanes.iter_mut().zip(self.stages.iter_mut()) {
            for sample in lane.iter_mut() {
                let mut signal = *sample;
                for stage in stages.iter_mut() {
                    signal = stage.process(signal);
                }
                *sample = signal * output;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{measure_db_at, silence_in_silence_out};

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

        let compensation = device.auto_gain_db();
        assert!(compensation < 0.0, "a net boost was not compensated");
        assert!(
            compensation.abs() > 0.2,
            "compensation of {compensation:.3} dB is the naive answer"
        );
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
    fn neither_equaliser_makes_a_sound_out_of_silence() {
        for type_id in ["whetstone", "hilt"] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }
}
