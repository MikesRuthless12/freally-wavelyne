use super::{band, channel_strip, core_settings, Core};
use crate::device::{Block, DeviceSpec, StockDevice};
use crate::devices::Params;
use wavelyne_studio::eq::{response_db, EqKind, EqSettings};

/// `Wavelyne Channel Strip` — the fast four-band channel strip.
pub(crate) struct ChannelStrip {
    /// Its controls.
    params: Params,
    /// ⛔ The studio's EQ — see the module note: high pass, low shelf, low
    /// mid, high mid, high shelf.
    core: Core,
    /// The rate it was prepared at.
    sample_rate: f64,
}

// `Wavelyne Channel Strip`'s control indices, in panel order.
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

impl ChannelStrip {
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
        let q = self.params.get(channel_strip::MID_Q);
        let flat = core::f64::consts::FRAC_1_SQRT_2;
        core_settings(
            &[
                // ⚠ 18 dB/oct is three poles; two second-order sections would
                // be 24. One section at the Butterworth Q is the honest
                // 12 dB/oct this build has, and the panel says "High Pass"
                // rather than a slope.
                band(
                    EqKind::HighPass12,
                    self.params.get(channel_strip::HIGH_PASS),
                    0.0,
                    flat,
                ),
                band(
                    EqKind::LowShelf,
                    self.params.get(channel_strip::LOW_FREQ),
                    self.params.get(channel_strip::LOW_GAIN),
                    flat,
                ),
                band(
                    EqKind::Bell,
                    self.params.get(channel_strip::LOW_MID_FREQ),
                    self.params.get(channel_strip::LOW_MID_GAIN),
                    q,
                ),
                band(
                    EqKind::Bell,
                    self.params.get(channel_strip::HIGH_MID_FREQ),
                    self.params.get(channel_strip::HIGH_MID_GAIN),
                    q,
                ),
                band(
                    EqKind::HighShelf,
                    self.params.get(channel_strip::HIGH_FREQ),
                    self.params.get(channel_strip::HIGH_GAIN),
                    flat,
                ),
            ],
            self.params.get(channel_strip::OUTPUT),
        )
    }
}

impl StockDevice for ChannelStrip {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::measure_db_at;

    #[test]
    fn channel_strip_at_its_defaults_is_flat_above_its_high_pass() {
        let spec = registry::find("channel_strip").expect("in the roster");
        let mut device = ChannelStrip::new(spec);
        device.prepare(48_000.0, 512);
        for probe in [200.0, 1_000.0, 8_000.0] {
            let measured = measure_db_at(&mut device, probe, 48_000.0);
            assert!(measured.abs() < 0.1, "at {probe} Hz: {measured:.3} dB");
        }
    }

    #[test]
    fn channel_strip_shelves_and_bells_land_where_the_panel_draws_them() {
        let spec = registry::find("channel_strip").expect("in the roster");
        let mut device = ChannelStrip::new(spec);
        device.prepare(48_000.0, 512);
        device.set_param(channel_strip::LOW_GAIN, 6.0);
        device.set_param(channel_strip::HIGH_MID_GAIN, -8.0);
        device.set_param(channel_strip::HIGH_MID_FREQ, 3_000.0);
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
        let spec = registry::find("channel_strip").expect("in the roster");
        let mut device = ChannelStrip::new(spec);
        device.prepare(48_000.0, 512);
        device.set_param(channel_strip::LOW_GAIN, 12.0);
        let tone = crate::testing::sine(200.0, 0.5, 8_192, 48_000.0);
        let quiet = vec![0.0_f64; 8_192];
        let (left, right) = crate::testing::render_stereo(&mut device, &tone, &quiet, 128);
        let leaked = right.iter().fold(0.0_f64, |acc, s| acc.max(s.abs()));
        let passed = left.iter().fold(0.0_f64, |acc, s| acc.max(s.abs()));
        assert!(passed > 0.4, "the tone did not come through: {passed}");
        assert!(leaked < 1e-12, "the channels share state: {leaked}");
    }
}
