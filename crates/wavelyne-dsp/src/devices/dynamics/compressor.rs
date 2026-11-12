use super::{compressor, gain_reduction_db, ms_to_samples, Sidechain, MAX_LOOKAHEAD_MS};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{DryPath, Params, Smoothed};
use crate::envelope::{AutoRelease, Detection, Follower};
use crate::level;

/// `Wavelyne Compressor` — the clean compressor, four modelled cells.
pub(crate) struct Compressor {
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

// `Wavelyne Compressor`'s control indices, in panel order.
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

impl Compressor {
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

impl StockDevice for Compressor {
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
            .jump(level::from_db(self.params.get(compressor::MAKEUP)));
    }

    fn latency_samples(&self) -> u32 {
        u32::try_from(ms_to_samples(
            self.params.get(compressor::LOOKAHEAD),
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
        let threshold = self.params.get(compressor::THRESHOLD);
        let ratio = self.params.get(compressor::RATIO);
        let knee = self.params.get(compressor::KNEE);
        let cell = self.params.index_at(compressor::CELL);
        let feedback = self.params.index_at(compressor::TOPOLOGY) == 1;
        let mix = self.params.get(compressor::MIX) / 100.0;

        // ⚠ **The cell is the release law**, and that is the whole difference
        // between the four. A "character" control that only changed the knee
        // would be a rename with a selector on it.
        let detection = match self.params.index_at(compressor::SENSE) {
            0 => Detection::Peak,
            1 => Detection::Rms,
            _ => Detection::Hybrid,
        };
        let attack_s = self.params.get(compressor::ATTACK) / 1_000.0;
        let release_s = self.params.get(compressor::RELEASE) / 1_000.0;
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

        let lookahead = ms_to_samples(self.params.get(compressor::LOOKAHEAD), self.sample_rate);
        for path in &mut self.delay {
            path.set_delay(lookahead);
        }
        self.sidechain.set(
            self.params.get(compressor::SIDECHAIN_HPF),
            None,
            self.sample_rate,
        );
        self.makeup
            .set(level::from_db(self.params.get(compressor::MAKEUP)));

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
                // ⚠ The delayed input is the dry as well — see `Compressor::delay`.
                let dry = self.delay[channel].tick(inputs[channel]);
                let wet = dry * gain * makeup;
                self.last_out[channel] = wet;
                lane[index] = mix.mul_add(wet - dry, dry);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{render, sine, GATE_RATE};

    #[test]
    fn a_compressor_reduces_and_says_by_how_much() {
        // ⛔ § 3.5: the trace is "the actual gain applied, sampled from the DSP,
        // not an approximation drawn from the settings."
        let spec = registry::find("compressor").expect("in the roster");
        let mut device = Compressor::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(compressor::THRESHOLD, -24.0);
        device.set_param(compressor::RATIO, 4.0);
        device.set_param(compressor::ATTACK, 1.0);
        device.set_param(compressor::KNEE, 0.0);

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
        let spec = registry::find("compressor").expect("in the roster");
        let recover = |cell: f64| {
            let mut device = Compressor::new(spec);
            device.prepare(GATE_RATE, 512);
            device.set_param(compressor::THRESHOLD, -30.0);
            device.set_param(compressor::RATIO, 8.0);
            device.set_param(compressor::CELL, cell);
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
}
