use super::{gate, ms_to_samples, Sidechain, MAX_LOOKAHEAD_MS};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{DryPath, Params};
use crate::envelope::{Detection, Follower};
use crate::level;

/// `Wavelyne Gate` — the expander and noise gate.
pub(crate) struct Gate {
    /// Its controls.
    params: Params,
    /// What it hears.
    sidechain: Sidechain,
    /// What it measures.
    follower: Follower,
    /// The main path, delayed by the look-ahead — per channel. ⚠ And the dry
    /// path, for the reason `Compressor::delay` gives.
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

// `Wavelyne Gate`'s control indices, in panel order.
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

impl Gate {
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

impl StockDevice for Gate {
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
            self.params.get(gate::LOOKAHEAD),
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
        let threshold = self.params.get(gate::THRESHOLD);
        let hysteresis = self.params.get(gate::HYSTERESIS);
        let ratio_down = self.params.get(gate::RATIO_DOWN);
        let ratio_up = self.params.get(gate::RATIO_UP);
        let floor = self.params.get(gate::FLOOR);
        let listen = self.params.on(gate::LISTEN);
        let mix = self.params.get(gate::MIX) / 100.0;
        let hold_samples = ms_to_samples(self.params.get(gate::HOLD), self.sample_rate);
        let attack_s = self.params.get(gate::ATTACK) / 1_000.0;
        let release_s = self.params.get(gate::RELEASE) / 1_000.0;

        self.follower
            .set_times(attack_s, attack_s, self.sample_rate);
        self.sidechain.set(
            self.params.get(gate::SIDECHAIN_HPF),
            Some(self.params.get(gate::SIDECHAIN_LPF)),
            self.sample_rate,
        );
        let lookahead = ms_to_samples(self.params.get(gate::LOOKAHEAD), self.sample_rate);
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
                // ⚠ The delayed input is the dry as well — see `Gate::delay`.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::dynamics::test_util::steady_gain_db;
    use crate::registry;
    use crate::testing::{render, sine, GATE_RATE};

    #[test]
    fn a_gate_with_hysteresis_does_not_chatter() {
        // ⛔ `Wavelyne Gate`'s realism gate: chatter-free at 0.5 dB hysteresis over a
        // −40 dBFS noise bed. Chatter is the one artefact a gate must not have.
        let spec = registry::find("gate").expect("in the roster");
        let mut device = Gate::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(gate::THRESHOLD, -40.0);
        device.set_param(gate::HYSTERESIS, 0.5);
        device.set_param(gate::FLOOR, -60.0);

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
    fn a_gate_opens_for_a_tone_above_its_threshold() {
        // ⛔ CRD9 for `Wavelyne Gate`: a steady tone six decibels over the threshold
        // is a signal, and a gate that heard it nine decibels quieter shut on
        // it.
        let spec = registry::find("gate").expect("in the roster");
        let mut device = Gate::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(gate::THRESHOLD, -36.0);
        device.set_param(gate::FLOOR, -60.0);
        device.set_param(gate::RATIO_UP, 1.0);
        let measured = steady_gain_db(&mut device, -30.0);
        assert!(
            measured.abs() < 0.5,
            "a tone 6 dB above the gate's threshold came through at {measured:.2} dB"
        );
    }

    #[test]
    fn listening_to_the_sidechain_hears_the_filtered_signal_not_its_rectified_octave() {
        // ⛔ CRD9: `Wavelyne Gate`'s Listen answered the RECTIFIED sidechain — a
        // 1 kHz tone came back as a buzz at 2 kHz, which is what `|x|` of a
        // sine is. Listen has to be the band the detector hears.
        let spec = registry::find("gate").expect("in the roster");
        let mut device = Gate::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(gate::LISTEN, 1.0);
        device.set_param(gate::SIDECHAIN_HPF, 20.0);
        device.set_param(gate::SIDECHAIN_LPF, 20_000.0);
        let input = sine(1_000.0, 0.5, 24_000, GATE_RATE);
        let output = render(&mut device, &input, 480);
        let fundamental = crate::testing::magnitude_at(&output[12_000..], 1_000.0, GATE_RATE);
        let octave = crate::testing::magnitude_at(&output[12_000..], 2_000.0, GATE_RATE);
        assert!(
            fundamental > 0.4 && octave < 0.01,
            "Listen answered {fundamental:.3} at 1 kHz and {octave:.3} at 2 kHz"
        );
    }
}
