//! ⛔ **The compressor's side-chain EQ** — TASK-622: up to six bands steering what the detector
//! hears, each with a shape, a frequency, a gain and a Q, and each on both channels, the mid or
//! the side.
//!
//! ⚠ **Built on the crate's one filter core** ([`crate::filter::Svf`] and its response
//! function), never a second biquad. The cuts are 24 dB/oct Butterworth pairs; the tilt is a
//! low shelf and a high shelf at one frequency, half the gain each way. ⚠ The EQ's full slope
//! set (6–96 dB/oct and brickwall) lives in Wavelyne EQ's band code, which a later merge can
//! share here; the side-chain needs the shapes more than the slopes.
//!
//! The detector's own high-pass ([`super::Sidechain`]) stays where it was, ahead of these.

use crate::device::CHANNELS;
use crate::filter::{butterworth_q, Band, Coefficients, Shape, Svf};

/// How many bands.
pub(super) const KEY_BANDS: usize = 6;

/// ⛔ The shapes, in each Band Shape selector's order. Index 0 is a band switched off. Pinned to
/// the registry's by a test; [`sections`] is what they mean.
#[cfg(test)]
pub(super) const KEY_SHAPES: [&str; 10] = [
    "Off",
    "Low Cut",
    "Low Shelf",
    "Bell",
    "Notch",
    "Band Pass",
    "High Shelf",
    "High Cut",
    "Tilt",
    "All Pass",
];

/// ⛔ Where a band acts, in each Band Placement selector's order.
pub(super) const KEY_PLACEMENTS: [&str; 3] = ["Stereo", "Mid", "Side"];

/// One band's settings, as its controls hold them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct KeyBandSettings {
    /// Index into [`KEY_SHAPES`].
    pub(super) shape: usize,
    /// Hertz.
    pub(super) freq_hz: f64,
    /// Decibels (the shelves, the bell and the tilt).
    pub(super) gain_db: f64,
    /// Width.
    pub(super) q: f64,
    /// Index into [`KEY_PLACEMENTS`].
    pub(super) placement: usize,
}

/// ⛔ **The second-order sections one band's shape is**, at most two.
fn sections(settings: KeyBandSettings, sample_rate: f64) -> [Option<Coefficients>; 2] {
    let band = |shape: Shape, q: f64, gain_db: f64| {
        Some(
            Band {
                shape,
                freq_hz: settings.freq_hz,
                q,
                gain_db,
            }
            .coefficients(sample_rate),
        )
    };
    let q = settings.q;
    let gain = settings.gain_db;
    match settings.shape {
        1 => [
            band(Shape::HighPass, butterworth_q(0, 2), 0.0),
            band(Shape::HighPass, butterworth_q(1, 2), 0.0),
        ],
        2 => [band(Shape::LowShelf, q, gain), None],
        3 => [band(Shape::Bell, q, gain), None],
        4 => [band(Shape::Notch, q, 0.0), None],
        5 => [band(Shape::BandPass, q, 0.0), None],
        6 => [band(Shape::HighShelf, q, gain), None],
        7 => [
            band(Shape::LowPass, butterworth_q(0, 2), 0.0),
            band(Shape::LowPass, butterworth_q(1, 2), 0.0),
        ],
        8 => [
            band(Shape::LowShelf, 0.5, -0.5 * gain),
            band(Shape::HighShelf, 0.5, 0.5 * gain),
        ],
        9 => [band(Shape::AllPass, q, 0.0), None],
        _ => [None, None],
    }
}

/// One band: its sections, per channel (or per mid and side).
#[derive(Clone, Copy, Debug, Default)]
struct KeyBand {
    /// Whether it does anything.
    active: bool,
    /// Whether its second section is used.
    two: bool,
    /// 0 both channels, 1 mid, 2 side.
    placement: usize,
    /// `[channel][section]`.
    filters: [[Svf; 2]; CHANNELS],
    /// What it was last set to, so a block with nothing moved recomputes nothing.
    settings: Option<KeyBandSettings>,
}

/// ⛔ **Six bands on the detector's signal.**
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct KeyEq {
    /// The bands.
    bands: [KeyBand; KEY_BANDS],
    /// Whether any band is on.
    active: bool,
    /// The rate the bands were set at.
    rate: f64,
}

impl KeyEq {
    /// ⛔ Point every band where its controls are. ⚠ Coefficients only when a band moved, so
    /// the `tan` and `powf` happen once per change rather than once per block.
    pub(super) fn set(&mut self, settings: &[KeyBandSettings; KEY_BANDS], sample_rate: f64) {
        let rate_moved = (self.rate - sample_rate).abs() > f64::EPSILON;
        self.rate = sample_rate;
        for (band, wanted) in self.bands.iter_mut().zip(settings) {
            if !rate_moved && band.settings == Some(*wanted) {
                continue;
            }
            band.settings = Some(*wanted);
            let built = sections(*wanted, sample_rate);
            band.active = built[0].is_some();
            band.two = built[1].is_some();
            band.placement = wanted.placement.min(KEY_PLACEMENTS.len() - 1);
            for channel in &mut band.filters {
                for (filter, coefficients) in channel.iter_mut().zip(built) {
                    if let Some(coefficients) = coefficients {
                        filter.set_coefficients(coefficients);
                    }
                }
            }
        }
        self.active = self.bands.iter().any(|band| band.active);
    }

    /// Empty every band.
    pub(super) fn reset(&mut self) {
        for band in &mut self.bands {
            for channel in &mut band.filters {
                for filter in channel {
                    filter.reset();
                }
            }
        }
    }

    /// Whether any band is on.
    #[cfg(test)]
    pub(super) const fn active(&self) -> bool {
        self.active
    }

    /// ⛔ **One stereo sample of the detector's signal through every band.**
    pub(super) fn process(&mut self, inputs: [f64; CHANNELS]) -> [f64; CHANNELS] {
        if !self.active {
            return inputs;
        }
        let [mut left, mut right] = inputs;
        for band in self.bands.iter_mut().filter(|band| band.active) {
            let two = band.two;
            let placement = band.placement;
            let mut run = |channel: usize, x: f64| {
                let once = band.filters[channel][0].process(x);
                if two {
                    band.filters[channel][1].process(once)
                } else {
                    once
                }
            };
            match placement {
                1 | 2 => {
                    let mid = 0.5 * (left + right);
                    let side = 0.5 * (left - right);
                    let (mid, side) = if placement == 1 {
                        (run(0, mid), side)
                    } else {
                        (mid, run(1, side))
                    };
                    left = mid + side;
                    right = mid - side;
                }
                _ => {
                    left = run(0, left);
                    right = run(1, right);
                }
            }
        }
        [left, right]
    }

    /// ⛔ **The curve the bands draw at `freq_hz`** on a channel they all act on, in decibels —
    /// the same response function the audio runs, for the face and for the test that holds the
    /// two together.
    #[must_use]
    pub(super) fn response_db(&self, freq_hz: f64) -> f64 {
        let mut total = 0.0;
        for band in self.bands.iter().filter(|band| band.active) {
            let sections = if band.two { 2 } else { 1 };
            for filter in &band.filters[0][..sections] {
                total += filter.coefficients().magnitude_db_at(freq_hz, self.rate);
            }
        }
        total
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level;

    const RATE: f64 = 48_000.0;

    fn off() -> KeyBandSettings {
        KeyBandSettings {
            shape: 0,
            freq_hz: 1_000.0,
            gain_db: 0.0,
            q: core::f64::consts::FRAC_1_SQRT_2,
            placement: 0,
        }
    }

    fn measure(eq: &mut KeyEq, freq_hz: f64, left_only: bool) -> (f64, f64) {
        eq.reset();
        let frames = 48_000;
        let mut out = (Vec::new(), Vec::new());
        let mut input = Vec::new();
        for n in 0..frames {
            #[allow(clippy::cast_precision_loss)]
            let x = 0.5 * (core::f64::consts::TAU * freq_hz * n as f64 / RATE).sin();
            let [l, r] = eq.process([x, if left_only { 0.0 } else { x }]);
            out.0.push(l);
            out.1.push(r);
            input.push(x);
        }
        let reference = crate::testing::magnitude_at(&input[24_000..], freq_hz, RATE);
        (
            level::to_db(crate::testing::magnitude_at(&out.0[24_000..], freq_hz, RATE) / reference),
            level::to_db(crate::testing::magnitude_at(&out.1[24_000..], freq_hz, RATE) / reference),
        )
    }

    #[test]
    fn every_band_off_is_the_signal_to_the_bit() {
        let mut eq = KeyEq::default();
        eq.set(&[off(); KEY_BANDS], RATE);
        assert!(!eq.active());
        for x in [0.3, -0.9, 1e-30, 0.0] {
            let [l, r] = eq.process([x, -x]);
            assert_eq!((l.to_bits(), r.to_bits()), (x.to_bits(), (-x).to_bits()));
        }
    }

    #[test]
    fn each_shape_measures_as_the_curve_it_draws() {
        // ⛔ The face's curve and the detector's filter are one function: every shape, at
        // three frequencies, measured through the band against `response_db`.
        for shape in 1..KEY_SHAPES.len() {
            let mut settings = [off(); KEY_BANDS];
            settings[2] = KeyBandSettings {
                shape,
                freq_hz: 1_000.0,
                gain_db: 9.0,
                q: 1.0,
                placement: 0,
            };
            let mut eq = KeyEq::default();
            eq.set(&settings, RATE);
            for probe in [300.0, 1_000.0, 3_000.0] {
                let drawn = eq.response_db(probe);
                let (measured, _) = measure(&mut eq, probe, false);
                assert!(
                    (drawn - measured).abs() < 0.1,
                    "{} at {probe} Hz draws {drawn:.2} dB and measures {measured:.2} dB",
                    KEY_SHAPES[shape]
                );
            }
        }
    }

    #[test]
    fn a_mid_band_leaves_the_side_alone_and_a_side_band_the_mid() {
        // A bell cutting 12 dB on the MID: a signal on the left only is half mid, half side,
        // so a mid cut moves the left and puts some of it on the right; a mono signal is all
        // mid and is cut on both.
        let mut settings = [off(); KEY_BANDS];
        settings[0] = KeyBandSettings {
            shape: 3,
            freq_hz: 1_000.0,
            gain_db: -12.0,
            q: 1.0,
            placement: 1,
        };
        let mut eq = KeyEq::default();
        eq.set(&settings, RATE);
        let (left, right) = measure(&mut eq, 1_000.0, false);
        assert!((left + 12.0).abs() < 0.1 && (right + 12.0).abs() < 0.1);
        settings[0].placement = 2;
        eq.set(&settings, RATE);
        let (left, right) = measure(&mut eq, 1_000.0, false);
        assert!(
            left.abs() < 0.01 && right.abs() < 0.01,
            "a side band moved the mid"
        );
    }
}
