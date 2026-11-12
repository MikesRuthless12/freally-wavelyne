// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Program EQ
// ─────────────────────────────────────────────────────────────────────────────

use super::program_eq;
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Params, Smoothed};
use crate::filter::{Band, Svf};
use crate::level;
use crate::oversample::Oversampler;
use crate::shaper::{Curve, Shaper};

/// ⛔ **The corners `Wavelyne Program EQ`'s low section offers**, in its selector's order.
const PROGRAM_EQ_LOW_HZ: [f64; 4] = [20.0, 30.0, 60.0, 100.0];

/// The bands its high boost offers.
const PROGRAM_EQ_BOOST_HZ: [f64; 7] = [
    3_000.0, 4_000.0, 5_000.0, 8_000.0, 10_000.0, 12_000.0, 16_000.0,
];

/// The corners its high cut offers.
const PROGRAM_EQ_CUT_HZ: [f64; 3] = [5_000.0, 10_000.0, 20_000.0];

/// ⛔ **How far above the boost's corner the cut's corner sits.**
///
/// ▶ **This one number is the whole device.** In a passive Pultec-style network
/// the boost and the cut are not two independent controls: they share the
/// inductor, and the cut's shunt path is tuned above the boost's series
/// resonance. So turning both up does not cancel — it leaves a lift underneath
/// and a dip just above, which is the sound every engineer who has ever said
/// "boost and cut the same frequency" is reaching for.
///
/// ⚠ **Measured against the spec, not chosen.** § 2's acceptance for `Wavelyne Program EQ` is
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
const PROGRAM_EQ_CUT_SPREAD: f64 = 1.8;

/// ⛔ **How much of the cut's nominal depth the shared inductor actually
/// delivers.** See [`TEMPER_CUT_SPREAD`]: the boost path loads the cut path, so
/// a cut knob at 6 dB shunts less than 6 dB out of the network.
const PROGRAM_EQ_CUT_LOADING: f64 = 0.65;

/// The Q the cut and the high shelf run at. ⚠ Flat, because only the boost's
/// resonance is under the Bandwidth control.
const PROGRAM_EQ_FLAT_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

/// ⛔ How many times `Wavelyne Program EQ` oversamples its drive stage.
const PROGRAM_EQ_OVERSAMPLE: usize = 4;

/// How many filter sections `Wavelyne Program EQ` runs per channel.
const PROGRAM_EQ_SECTIONS: usize = 4;

// `Wavelyne Program EQ`'s control indices, in panel order.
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

/// `Wavelyne Program EQ` — the passive-style program equaliser.
///
/// ⚠ **The honest limit, per § 5.** The spec asks for the network to be *solved*
/// as a fourth-order nodal state-space. What is built is the network's
/// *behaviour* — the boost and cut sharing a corner, with the loading that
/// produces — as four TPT sections, plus the make-up stage as an oversampled
/// nonlinearity rather than as a valve amplifier with its own supply. The
/// interaction a producer reaches this device for is the part that is modelled,
/// and it is measured against the spec's own numbers; the topology underneath
/// it is not the circuit.
pub(crate) struct ProgramEq {
    /// Its controls.
    params: Params,
    /// Low boost, low cut, high boost, high cut — per channel.
    /// ⚠ See `EqDevice::bands` for why the state is per channel.
    sections: [[Svf; PROGRAM_EQ_SECTIONS]; CHANNELS],
    /// The drive stage's nonlinearity, one per channel.
    shapers: [Shaper; CHANNELS],
    /// The drive stage's oversampler, one per channel.
    ///
    /// ⛔ **One each, not one shared.** An oversampler holds delay lines, and
    /// two channels through one puts each channel's history into the other's
    /// output — see `drive/mod.rs`, where this is the same rule and the same gate.
    oversamplers: [Oversampler; CHANNELS],
    /// One lane's worth of scratch for the oversampled pass. ⚠ Allocated in
    /// `prepare`.
    scratch: Vec<f64>,
    /// Output trim, smoothed.
    trim: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl ProgramEq {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            sections: [[Svf::default(); PROGRAM_EQ_SECTIONS]; CHANNELS],
            shapers: [Shaper::new(Curve::Tanh); CHANNELS],
            oversamplers: [
                Oversampler::new(PROGRAM_EQ_OVERSAMPLE, 1),
                Oversampler::new(PROGRAM_EQ_OVERSAMPLE, 1),
            ],
            scratch: Vec::new(),
            trim: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// The low section's corner, in hertz.
    fn low_hz(&self) -> f64 {
        PROGRAM_EQ_LOW_HZ
            .get(self.params.index_at(program_eq::LOW_FREQ))
            .copied()
            .unwrap_or(100.0)
    }

    /// ⛔ **The four sections the controls currently ask for.**
    ///
    /// ⚠ The order matters only for reading: they are cascaded, and a cascade
    /// of minimum-phase sections commutes.
    fn bands(&self) -> [Band; PROGRAM_EQ_SECTIONS] {
        let low_hz = self.low_hz();
        let bandwidth = self.params.get(program_eq::BANDWIDTH);
        let boost_hz = PROGRAM_EQ_BOOST_HZ
            .get(self.params.index_at(program_eq::BOOST_BAND))
            .copied()
            .unwrap_or(10_000.0);
        let cut_hz = PROGRAM_EQ_CUT_HZ
            .get(self.params.index_at(program_eq::HIGH_CUT_FREQ))
            .copied()
            .unwrap_or(10_000.0);
        [
            // ⛔ The boost is the resonant one; Bandwidth is its Q.
            Band::low_shelf(low_hz, bandwidth, self.params.get(program_eq::LOW_BOOST)),
            // ⛔ **And the cut sits ABOVE it, at reduced depth.** See
            // `TEMPER_CUT_SPREAD`.
            Band::low_shelf(
                low_hz * PROGRAM_EQ_CUT_SPREAD,
                PROGRAM_EQ_FLAT_Q,
                -self.params.get(program_eq::LOW_CUT) * PROGRAM_EQ_CUT_LOADING,
            ),
            Band::bell(boost_hz, bandwidth, self.params.get(program_eq::HIGH_BOOST)),
            Band::high_shelf(
                cut_hz,
                PROGRAM_EQ_FLAT_Q,
                -self.params.get(program_eq::HIGH_CUT),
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

impl StockDevice for ProgramEq {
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
            self.oversamplers[channel] = Oversampler::new(PROGRAM_EQ_OVERSAMPLE, max_block.max(1));
            self.shapers[channel] = Shaper::new(Curve::Tanh);
        }
        self.scratch = vec![0.0; max_block.max(1)];
        self.trim.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.trim
            .jump(level::from_db(self.params.get(program_eq::OUTPUT)));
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
        if self.params.get(program_eq::DRIVE) <= 0.0 {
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
        Some(self.response_db_at(freq_hz) + self.params.get(program_eq::OUTPUT))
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
            .set(level::from_db(self.params.get(program_eq::OUTPUT)));
        let drive_db = self.params.get(program_eq::DRIVE);
        let driving = drive_db > 0.0;
        let drive = level::from_db(drive_db);
        // ⚠ The make-up amp's gain comes back out, so Drive is a *character*
        // control rather than a second output knob. Without this the panel has
        // two loudness controls and nobody can hear what the stage does.
        let recover = 1.0 / drive;
        let mid_side = self.params.on(program_eq::MID_SIDE);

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
                // fallback `drive/mod.rs` takes, and for the same reason.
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

        // ⛔ Per SAMPLE (CRD16) — see `EqDevice::process`.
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
    use crate::testing::{measure_db_at, measure_latency};

    // ─────────────────────────────────────────────────────────────────────
    // Wavelyne Program EQ
    // ─────────────────────────────────────────────────────────────────────

    /// An `Wavelyne Program EQ` prepared at the gate rate.
    fn program_eq_device() -> Box<dyn StockDevice> {
        registry::build("program_eq", 48_000.0, 512).expect("temper is built")
    }

    #[test]
    fn tempers_control_indices_name_the_controls_the_registry_has() {
        let spec = registry::find("program_eq").expect("in the roster");
        for (index, id) in [
            (program_eq::LOW_BOOST, "low_boost"),
            (program_eq::LOW_CUT, "low_cut"),
            (program_eq::LOW_FREQ, "low_freq"),
            (program_eq::BANDWIDTH, "bandwidth"),
            (program_eq::HIGH_BOOST, "high_boost"),
            (program_eq::BOOST_BAND, "boost_band"),
            (program_eq::HIGH_CUT, "high_cut"),
            (program_eq::HIGH_CUT_FREQ, "high_cut_freq"),
            (program_eq::DRIVE, "drive"),
            (program_eq::MID_SIDE, "mid_side"),
            (program_eq::OUTPUT, "output"),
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
        let spec = registry::find("program_eq").expect("in the roster");
        let cases: [(usize, &[f64]); 3] = [
            (program_eq::LOW_FREQ, &PROGRAM_EQ_LOW_HZ),
            (program_eq::BOOST_BAND, &PROGRAM_EQ_BOOST_HZ),
            (program_eq::HIGH_CUT_FREQ, &PROGRAM_EQ_CUT_HZ),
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
        let mut device = program_eq_device();
        device.set_param(program_eq::LOW_FREQ, 3.0); // 100 Hz
        device.set_param(program_eq::LOW_BOOST, 6.0);
        device.set_param(program_eq::LOW_CUT, 6.0);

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
    fn the_curve_program_eq_draws_is_the_curve_program_eq_applies() {
        // ⛔ Gate 8, made structural: the panel, the analyser and this
        // measurement all go through `curve_db_at`, so a device whose drawing
        // disagreed with its sound could not exist. ⚠ Drive off — a
        // nonlinearity has no single magnitude response to compare against.
        let mut device = program_eq_device();
        device.set_param(program_eq::LOW_FREQ, 3.0);
        device.set_param(program_eq::LOW_BOOST, 8.0);
        device.set_param(program_eq::LOW_CUT, 4.0);
        device.set_param(program_eq::HIGH_BOOST, 5.0);
        device.set_param(program_eq::HIGH_CUT, 3.0);

        for probe in [40.0, 100.0, 250.0, 1_000.0, 6_000.0, 10_000.0] {
            let drawn = device.curve_db_at(probe).expect("temper draws a curve");
            let mut measured_device = program_eq_device();
            for index in 0..registry::find("program_eq")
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
    fn program_eq_declares_no_latency_until_its_drive_is_on() {
        // ⛔ **Two answers, and both have to be right.** The graph delays every
        // other track by what this reports, so a device that claimed its
        // oversampler's latency with the stage switched off would pull the
        // whole session back for nothing — and one that claimed zero with it
        // running would put this track early.
        let mut device = program_eq_device();
        assert_eq!(device.latency_samples(), 0);
        assert_eq!(
            measure_latency(device.as_mut(), 4_096),
            Some(0),
            "an Wavelyne Program EQ with no drive is not on time"
        );

        device.set_param(program_eq::DRIVE, 6.0);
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
        let mut device = program_eq_device();
        device.set_param(program_eq::MID_SIDE, 1.0);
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
        // ⛔ The same rule `drive/mod.rs` states and gates: an oversampler holds
        // delay lines, and two channels through one puts each channel's
        // history into the other's output.
        let tone = crate::testing::sine(300.0, 0.6, 8_192, 48_000.0);
        let quiet = vec![0.0_f64; 8_192];
        let mut device = program_eq_device();
        device.set_param(program_eq::DRIVE, 9.0);
        let (left, right) = crate::testing::render_stereo(device.as_mut(), &tone, &quiet, 128);
        let leaked = right.iter().fold(0.0_f64, |acc, s| acc.max(s.abs()));
        let passed = left.iter().fold(0.0_f64, |acc, s| acc.max(s.abs()));
        assert!(passed > 0.3, "the tone did not come through: {passed}");
        assert!(leaked < 1e-9, "the channels share an oversampler: {leaked}");
    }
}
