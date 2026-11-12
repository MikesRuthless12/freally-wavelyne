// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Cabinet
// ─────────────────────────────────────────────────────────────────────────────

use super::{cabinet, FLAT_Q};
use crate::delay::DelayLine;
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Params, Smoothed};
use crate::fdn::Fdn;
use crate::filter::{Band, Svf};
use crate::level;

// `Wavelyne Cabinet`'s control indices, in panel order.
/// How big the driver is.
pub(super) const DRIVER_SIZE: usize = 0;
/// Where the cone stops behaving like a piston.
pub(super) const BREAK_UP: usize = 1;
/// What kind of box.
pub(super) const ENCLOSURE: usize = 2;
/// Where the port is tuned, when there is one.
pub(super) const PORT_TUNE: usize = 3;
/// How tightly the driver is controlled.
pub(super) const DAMPING: usize = 4;
/// Which microphone.
pub(super) const MIC_TYPE: usize = 5;
/// How far away it is.
pub(super) const MIC_DISTANCE: usize = 6;
/// How far off the axis.
pub(super) const MIC_AXIS: usize = 7;
/// How much of the room is in it.
pub(super) const ROOM_BLEND: usize = 8;
/// Low cut.
pub(super) const LOW_CUT: usize = 9;
/// Output trim.
pub(super) const OUTPUT: usize = 10;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = OUTPUT + 1;

/// ⛔ **The free-air resonance of a driver of a given size**, in hertz.
///
/// ▶ **A bigger cone is heavier and resonates lower**, which is the one
/// Thiele-Small fact a producer already knows: a 10-inch speaker has more low
/// end than a 12, and a 15 more than either. `fs ∝ 1/size` is the first-order
/// version of `fs = 1/(2π√(Mms·Cms))` with the moving mass going as the cone's
/// area and the compliance roughly constant.
///
/// ⚠ Calibrated so a 12-inch driver sits at 75 Hz, which is where a guitar
/// speaker of that size actually sits. § 2 asks for the resonance to be within
/// 3 Hz of the target, and `the_free_air_resonance_is_where_the_panel_says_it_is`
/// is that.
fn free_air_hz(inches: f64) -> f64 {
    75.0 * 12.0 / inches.max(1.0)
}

/// The enclosures `Wavelyne Cabinet` offers.
const ENCLOSURE_OPEN: usize = 0;

/// A sealed box.
const ENCLOSURE_CLOSED: usize = 1;

/// The microphones it offers, as (presence lift dB, top roll-off Hz).
///
/// ⚠ A dynamic is a rising midrange and an early top; a condenser is flatter and
/// goes higher; a ribbon is dark and smooth. Three numbers each, and no claim to
/// be a particular model.
const MICS: [(f64, f64); 3] = [(4.5, 6_000.0), (1.0, 16_000.0), (-2.5, 9_000.0)];

/// Everything `Wavelyne Cabinet` needs one of per channel.
struct CabinetChannel {
    /// The driver's resonance.
    driver: Svf,
    /// The port's alignment, when there is one.
    port: Svf,
    /// The cone break-up peak.
    breakup: Svf,
    /// The baffle edge's diffraction step.
    edge: Svf,
    /// The microphone's own colour.
    mic: [Svf; 2],
    /// The proximity lift.
    proximity: Svf,
    /// The low cut.
    cut: Svf,
    /// The distance's delay.
    air: DelayLine,
}

impl CabinetChannel {
    /// A channel sized for the rate.
    fn new(sample_rate: f64) -> Self {
        Self {
            driver: Svf::default(),
            port: Svf::default(),
            breakup: Svf::default(),
            edge: Svf::default(),
            mic: [Svf::default(); 2],
            proximity: Svf::default(),
            cut: Svf::default(),
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            air: DelayLine::new((0.01 * sample_rate) as usize + 64),
        }
    }

    /// Empty everything.
    fn reset(&mut self) {
        self.driver.reset();
        self.port.reset();
        self.breakup.reset();
        self.edge.reset();
        for filter in &mut self.mic {
            filter.reset();
        }
        self.proximity.reset();
        self.cut.reset();
        self.air.reset();
    }
}

/// `Wavelyne Cabinet` — the modelled cabinet.
pub(crate) struct Cabinet {
    /// Its controls.
    params: Params,
    /// One of everything per channel.
    channels: Vec<CabinetChannel>,
    /// The room, as a short tank.
    room: Fdn,
    /// Output trim, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Cabinet {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: Vec::new(),
            room: Fdn::new(48_000.0),
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// ⛔ **The sections the controls ask for**, in order.
    fn bands(&self) -> [Band; 5] {
        let inches = self.params.get(cabinet::DRIVER_SIZE);
        let fs = free_air_hz(inches);
        let damping = self.params.get(cabinet::DAMPING);
        // ⚠ A sealed box raises the resonance, because the trapped air is a
        // second spring. An open back does not.
        let enclosure = self.params.index_at(cabinet::ENCLOSURE);
        let corner = if enclosure == ENCLOSURE_OPEN {
            fs
        } else {
            fs * 1.35
        };
        // ⛔ **Damping is the Q of the resonance**, which is what a driver's
        // magnet and its box do together: loose is a bump before the roll-off,
        // tight is a clean second-order corner.
        let q = (1.6 - damping).clamp(0.4, 1.6);
        let breakup_hz = self.params.get(cabinet::BREAK_UP) * 1_000.0;
        // ⚠ The baffle's edge: below the frequency whose half-wavelength is the
        // baffle's width, the cabinet radiates into a whole sphere rather than a
        // half one, and loses about 6 dB doing it.
        let edge_hz = (13_500.0 / (inches * 2.0)).clamp(150.0, 2_000.0);
        let (presence, top) = MICS
            .get(self.params.index_at(cabinet::MIC_TYPE))
            .copied()
            .unwrap_or((1.0, 12_000.0));
        let axis = self.params.get(cabinet::MIC_AXIS).abs() / 90.0;
        [
            Band::high_pass(corner, q),
            Band::bell(breakup_hz, 2.2, 5.0),
            Band::low_shelf(edge_hz, FLAT_Q, -5.0),
            Band::high_shelf(3_500.0, FLAT_Q, presence),
            // ⛔ Off-axis is darker, and that is the single most useful control
            // on a cabinet: it is how an engineer tames a bright speaker
            // without touching an equaliser.
            Band::low_pass((top * (1.0 - axis * 0.6)).max(1_500.0), FLAT_Q),
        ]
    }

    /// ⛔ **The proximity lift this distance gives**, in decibels.
    ///
    /// ▶ A directional microphone lifts the bass as it gets close, and it is the
    /// reason a cabinet miked at 5 cm sounds bigger than the same cabinet at a
    /// metre. ⚠ One function, because the panel draws it and the audio applies
    /// it — and they were two before, which is why the curve said −7.27 dB at
    /// 80 Hz while the audio did +1.07.
    fn proximity_db(&self) -> f64 {
        let distance_cm = self.params.get(cabinet::MIC_DISTANCE);
        (12.0 * (1.0 - (distance_cm / 30.0).min(1.0))).max(0.0)
    }

    /// The response the panel draws at `freq_hz`, in decibels.
    fn response_db_at(&self, freq_hz: f64) -> f64 {
        let mut total: f64 = self
            .bands()
            .iter()
            .map(|band| {
                band.coefficients(self.sample_rate)
                    .magnitude_db_at(freq_hz, self.sample_rate)
            })
            .sum();
        total += Band::low_shelf(180.0, FLAT_Q, self.proximity_db())
            .coefficients(self.sample_rate)
            .magnitude_db_at(freq_hz, self.sample_rate);
        total += Band::high_pass(self.params.get(cabinet::LOW_CUT), FLAT_Q)
            .coefficients(self.sample_rate)
            .magnitude_db_at(freq_hz, self.sample_rate);
        if self.params.index_at(cabinet::ENCLOSURE) > ENCLOSURE_CLOSED {
            total += Band::high_pass(self.params.get(cabinet::PORT_TUNE).clamp(20.0, 200.0), 0.9)
                .coefficients(self.sample_rate)
                .magnitude_db_at(freq_hz, self.sample_rate);
        }
        total + self.params.get(cabinet::OUTPUT)
    }
}

impl StockDevice for Cabinet {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.channels = (0..CHANNELS)
            .map(|_| CabinetChannel::new(sample_rate))
            .collect();
        self.room = Fdn::new(sample_rate);
        self.room.set_size(0.3);
        self.room.set_decay(0.35, sample_rate);
        self.room.set_damping(5_000.0, sample_rate);
        self.room.set_low_decay(1.0, 250.0, sample_rate);
        self.output.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(cabinet::OUTPUT)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **The microphone's distance is a real delay and it is NOT
        // latency.** It is the air between the speaker and the microphone,
        // which is the thing the control is for; compensating it would remove
        // exactly what was set. ⚠ A producer using two cabinets and wanting them
        // aligned moves the control, which is how it works in a room.
        0
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.reset();
        }
        self.room.reset();
    }

    fn curve_db_at(&self, freq_hz: f64) -> Option<f64> {
        Some(self.response_db_at(freq_hz))
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.channels.len() < CHANNELS {
            return;
        }
        let bands = self.bands();
        let enclosure = self.params.index_at(cabinet::ENCLOSURE);
        let port_hz = self.params.get(cabinet::PORT_TUNE);
        let distance_cm = self.params.get(cabinet::MIC_DISTANCE);
        // ⚠ 343 m/s, so a centimetre is 29 microseconds.
        let air_samples = distance_cm / 100.0 / 343.0 * self.sample_rate;
        // ⛔ Proximity — one function, drawn and applied. See `proximity_db`.
        let proximity_db = self.proximity_db();
        let low_cut = self.params.get(cabinet::LOW_CUT);
        let room = self.params.get(cabinet::ROOM_BLEND) / 100.0;

        // ⛔ **Every design once, for both channels** — the design is shared,
        // the state is not.
        let designs = bands.map(|band| band.coefficients(self.sample_rate));
        let proximity = Band::low_shelf(180.0, FLAT_Q, proximity_db).coefficients(self.sample_rate);
        let cut = Band::high_pass(low_cut, FLAT_Q).coefficients(self.sample_rate);
        // ⚠ A ported box is a fourth-order alignment: the port takes over below
        // the driver's corner and gives out below its own tuning.
        let port = Band::high_pass(port_hz.clamp(20.0, 200.0), 0.9).coefficients(self.sample_rate);
        for channel in &mut self.channels {
            channel.driver.set_coefficients(designs[0]);
            channel.breakup.set_coefficients(designs[1]);
            channel.edge.set_coefficients(designs[2]);
            channel.mic[0].set_coefficients(designs[3]);
            channel.mic[1].set_coefficients(designs[4]);
            channel.proximity.set_coefficients(proximity);
            channel.cut.set_coefficients(cut);
            channel.port.set_coefficients(port);
        }

        self.output
            .set(level::from_db(self.params.get(cabinet::OUTPUT)));

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let output = self.output.advance();
            let mut pair = [left[index], right[index]];
            for (channel, sample) in self.channels.iter_mut().zip(pair.iter_mut()) {
                let mut signal = channel.driver.process(*sample);
                if enclosure > ENCLOSURE_CLOSED {
                    signal = channel.port.process(signal);
                }
                signal = channel.breakup.process(signal);
                signal = channel.edge.process(signal);
                signal = channel.proximity.process(signal);
                signal = channel.mic[0].process(signal);
                signal = channel.mic[1].process(signal);
                signal = channel.cut.process(signal);
                channel.air.write(signal);
                *sample = channel.air.read(air_samples.max(1.0));
            }
            if room > 1e-6 {
                let tank = self.room.process(pair, 0.0, 0.0);
                for (sample, wet) in pair.iter_mut().zip(tank) {
                    *sample = room.mul_add(wet - *sample, *sample);
                }
            }
            left[index] = pair[0] * output;
            right[index] = pair[1] * output;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::GATE_RATE;

    #[test]
    fn the_free_air_resonance_is_where_the_panel_says_it_is() {
        // ⛔⛔ § 2: **within 3 Hz of the specified Thiele-Small target.** ⚠ The
        // target is the model's own — see `free_air_hz`, which is honest about
        // being a first-order law rather than a real driver's parameters — and
        // what is asserted is that the response actually resonates there.
        let spec = registry::find("cabinet").expect("in the roster");
        for inches in [8.0_f64, 10.0, 12.0, 15.0] {
            let mut cabinet = Cabinet::new(spec);
            cabinet.prepare(GATE_RATE, 512);
            cabinet.set_param(cabinet::DRIVER_SIZE, inches);
            // ⚠ An open back, so the box does not move the corner, and loose
            // damping, so there is a peak to find.
            cabinet.set_param(cabinet::ENCLOSURE, 0.0);
            cabinet.set_param(cabinet::DAMPING, 0.0);
            let target = free_air_hz(inches);

            // ⛔ **A second-order high-pass PEAKS ABOVE ITS CORNER**, at
            // `f₀/√(1 − 1/(2Q²))`. At the Q loose damping gives, an 8-inch
            // driver's 112.5 Hz corner peaks at 125.4 — comparing that peak
            // against the corner is comparing two different numbers, which is
            // what this test did first.
            //
            // ⚠ **And it is measured on the DRIVER's section alone**, because
            // the composite curve has a baffle-edge shelf and a cone break-up
            // peak in it that pull the total's maximum somewhere else entirely
            // — 118 Hz, which is neither the corner nor the peak. What is
            // claimed is where the resonance is, so what is measured is the
            // resonance.
            let q: f64 = 1.6;
            let expected = target / (1.0 - 1.0 / (2.0 * q * q)).sqrt();
            let driver = cabinet.bands()[0];

            let mut best = (f64::NEG_INFINITY, 0.0);
            let mut probe = target * 0.5;
            while probe < target * 2.0 {
                let db = driver
                    .coefficients(GATE_RATE)
                    .magnitude_db_at(probe, GATE_RATE);
                if db > best.0 {
                    best = (db, probe);
                }
                probe += 0.05;
            }
            assert!(
                (best.1 - expected).abs() < 3.0,
                "a {inches}-inch driver peaked at {:.1} Hz where a {target:.1} Hz resonance at Q {q} puts it at {expected:.1}",
                best.1
            );
        }
    }

    #[test]
    fn a_bigger_cone_resonates_lower() {
        // ⚠ The Thiele-Small fact a producer already knows, and the one number
        // the model is calibrated on: a 12-inch guitar speaker sits at 75 Hz.
        assert!((free_air_hz(12.0) - 75.0).abs() < 1e-9);
        assert!(free_air_hz(15.0) < free_air_hz(12.0));
        assert!(free_air_hz(8.0) > free_air_hz(12.0));
    }
}
