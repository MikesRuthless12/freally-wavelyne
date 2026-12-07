// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Radio
// ─────────────────────────────────────────────────────────────────────────────

use super::{radio, FLAT_Q};
use crate::delay::DelayLine;
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Params, Smoothed};
use crate::filter::{Band, OnePole, Svf};
use crate::{level, rng};

// `Wavelyne Radio`'s control indices, in panel order.
/// How wide the channel is.
pub(super) const BANDWIDTH: usize = 0;
/// How fast it fades.
pub(super) const FADE_RATE: usize = 1;
/// How deep.
pub(super) const FADE_DEPTH: usize = 2;
/// How far apart the two paths are.
pub(super) const PATH_DELAY: usize = 3;
/// How hard the compander works.
pub(super) const COMPANDER: usize = 4;
/// Where the heterodyne whistle sits.
pub(super) const CARRIER: usize = 5;
/// How loud the static is.
pub(super) const STATIC: usize = 6;
/// Below what it mutes.
pub(super) const SQUELCH: usize = 7;
/// Dry/wet.
pub(super) const MIX: usize = 8;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = MIX + 1;

/// ⛔ **The bottom of a shortwave channel**, in hertz. ⚠ § 2's number.
const RADIO_LOW_HZ: f64 = 300.0;

/// `Wavelyne Radio` — the shortwave link, modelled.
pub(crate) struct Radio {
    /// Its controls.
    params: Params,
    /// The channel's band, per channel.
    band: [[Svf; 2]; CHANNELS],
    /// The second propagation path.
    lines: Vec<DelayLine>,
    /// The fade's own phase.
    fade: f64,
    /// The compander's envelope.
    envelope: [OnePole; CHANNELS],
    /// The carrier whistle's phase.
    carrier: f64,
    /// ⛔ The static's seeded stream.
    dice: rng::Stream,
    /// Where the squelch currently is.
    squelch: f64,
    /// ⛔ How much has gone through lately — the same rule `Wavelyne Lo-Fi` states, and
    /// `silence_in_silence_out` is what makes it a rule rather than a taste.
    activity: f64,
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Radio {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            band: [[Svf::default(); 2]; CHANNELS],
            lines: Vec::new(),
            fade: 0.0,
            envelope: [OnePole::default(); CHANNELS],
            carrier: 0.0,
            dice: rng::stream(0, "fx/skywave"),
            squelch: 1.0,
            activity: 0.0,
            mix: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }
}

impl StockDevice for Radio {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reserve = (0.05 * sample_rate) as usize + 64;
        self.lines = (0..CHANNELS).map(|_| DelayLine::new(reserve)).collect();
        for channel in 0..CHANNELS {
            // ⚠ 3 ms attack — § 2's compander.
            self.envelope[channel] = OnePole::from_time(0.003, sample_rate);
        }
        self.mix.prepare(sample_rate);
        self.settle();
        self.reset();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(radio::MIX) / 100.0);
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
        for channel in &mut self.band {
            for filter in channel {
                filter.reset();
            }
        }
        for line in &mut self.lines {
            line.reset();
        }
        for envelope in &mut self.envelope {
            envelope.reset();
        }
        self.fade = 0.0;
        self.carrier = 0.0;
        self.squelch = 1.0;
        self.activity = 0.0;
        self.dice = rng::stream(0, "fx/skywave");
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.lines.len() < CHANNELS {
            return;
        }
        let bandwidth = self.params.get(radio::BANDWIDTH);
        let fade_rate = self.params.get(radio::FADE_RATE);
        let fade_depth = self.params.get(radio::FADE_DEPTH);
        let path_ms = self.params.get(radio::PATH_DELAY);
        let compander = self.params.get(radio::COMPANDER) / 100.0;
        let carrier_hz = self.params.get(radio::CARRIER);
        let static_db = self.params.get(radio::STATIC);
        let noise = if static_db <= -90.0 {
            0.0
        } else {
            level::from_db(static_db)
        };
        // ⚠ The squelch compared as a level, never in decibels: one `from_db` a block rather
        // than a `log10` a sample (the threshold is at least −90 dB, far over the old 1e-9 floor).
        let squelch_level = level::from_db(self.params.get(radio::SQUELCH));
        self.mix.set(self.params.get(radio::MIX) / 100.0);

        for channel in 0..CHANNELS {
            self.band[channel][0].set(Band::high_pass(RADIO_LOW_HZ, FLAT_Q), self.sample_rate);
            self.band[channel][1].set(
                Band::low_pass(bandwidth.max(RADIO_LOW_HZ * 1.5), FLAT_Q),
                self.sample_rate,
            );
        }

        let fade_step = fade_rate / self.sample_rate;
        let carrier_step = carrier_hz / self.sample_rate;
        let path = path_ms / 1_000.0 * self.sample_rate;

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let mix = self.mix.advance();
            self.fade = (self.fade + fade_step).fract();
            self.carrier = (self.carrier + carrier_step).fract();
            // ⛔ **Selective fading is two paths that come and go against each
            // other**, not a tremolo. The second path is delayed, so where they
            // cancel depends on frequency — which is why a fading shortwave
            // signal goes hollow rather than just quiet.
            let sweep = (core::f64::consts::TAU * self.fade).sin();
            let second = level::from_db(fade_depth * 0.5 * (1.0 - sweep));
            let loudest = left[index].abs().max(right[index].abs());
            self.activity = if loudest > self.activity {
                loudest
            } else {
                (self.activity - loudest).mul_add(0.9999, loudest)
            };
            // ⛔ A band that hissed on a silent track is one nobody keeps.
            let alive = self.activity > 1e-6;

            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let dry = lane[index];
                let cut = self.band[channel][0].process(dry);
                let mut signal = self.band[channel][1].process(cut);

                self.lines[channel].write(signal);
                let delayed = self.lines[channel].read(path.max(1.0));
                signal += delayed * second;

                // ⛔ **A 2:1 syllabic compander**, which is what a shortwave
                // link uses to fit speech into its dynamic range — and what
                // makes the noise floor breathe between words.
                if compander > 0.0 {
                    let sensed = self.envelope[channel].process(signal.abs()).max(1e-5);
                    let gain = sensed.powf(-0.5 * compander);
                    signal *= gain.clamp(0.25, 8.0);
                }

                if alive && noise > 0.0 {
                    signal += self.dice.bipolar() * noise;
                    // ⚠ Impulsive, not white: a shortwave band is mostly quiet
                    // with sharp crashes in it.
                    if self.dice.unit() < 0.0002 {
                        signal += self.dice.bipolar() * noise * 40.0;
                    }
                }
                if alive && carrier_hz > 0.0 {
                    signal += (core::f64::consts::TAU * self.carrier).sin() * noise * 6.0;
                }

                let wanted = if signal.abs() < squelch_level {
                    0.0
                } else {
                    1.0
                };
                self.squelch += (wanted - self.squelch) * 0.001;
                lane[index] = mix.mul_add(signal * self.squelch - dry, dry);
            }
        }
    }
}
