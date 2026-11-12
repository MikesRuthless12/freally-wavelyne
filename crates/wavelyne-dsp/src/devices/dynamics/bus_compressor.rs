use super::{bus_compressor, gain_reduction_db, Sidechain};
use crate::device::{Block, DeviceSpec, StockDevice};
use crate::devices::{Params, Smoothed};
use crate::envelope::{AutoRelease, Detection, Follower};
use crate::level;

/// `Wavelyne Bus Compressor` — the bus glue compressor.
///
/// ⚠ **No dry path.** `Wavelyne Bus Compressor` has no look-ahead and declares no latency, so its
/// dry is the input itself. It used to run the input through a `DryPath` that
/// was never given a delay — an identity with a buffer.
pub(crate) struct BusCompressor {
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

// `Wavelyne Bus Compressor`'s control indices, in panel order.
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

/// `Wavelyne Bus Compressor`'s three ratios, in its selector's order.
const BUS_COMPRESSOR_RATIOS: [f64; 3] = [2.0, 4.0, 10.0];

/// `Wavelyne Bus Compressor`'s four fixed releases in seconds; the fifth position is Auto.
const BUS_COMPRESSOR_RELEASES: [f64; 4] = [0.1, 0.3, 0.6, 1.2];

impl BusCompressor {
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

impl StockDevice for BusCompressor {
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
            .jump(level::from_db(self.params.get(bus_compressor::MAKEUP)));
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
        let threshold = self.params.get(bus_compressor::THRESHOLD);
        let ratio = BUS_COMPRESSOR_RATIOS
            .get(self.params.index_at(bus_compressor::RATIO))
            .copied()
            .unwrap_or(4.0);
        let knee = self.params.get(bus_compressor::KNEE);
        let range = self.params.get(bus_compressor::RANGE);
        let mix = self.params.get(bus_compressor::MIX) / 100.0;
        let release_choice = self.params.index_at(bus_compressor::RELEASE);
        let automatic = release_choice >= BUS_COMPRESSOR_RELEASES.len();
        let release_s = BUS_COMPRESSOR_RELEASES
            .get(release_choice)
            .copied()
            .unwrap_or(0.3);

        self.follower.set_times(
            self.params.get(bus_compressor::ATTACK) / 1_000.0,
            release_s,
            self.sample_rate,
        );
        self.sidechain.set(
            self.params.get(bus_compressor::SIDECHAIN_HPF),
            None,
            self.sample_rate,
        );
        self.makeup
            .set(level::from_db(self.params.get(bus_compressor::MAKEUP)));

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
