//! ⛔⛔ **The frequency shifter — one, for the whole product** (TASK-668's frequency-shifting
//! filter types in Wavelyne Wavetable; TASK-671's rack shifter is the same one).
//!
//! ▶ **What it does.** Every component of the input moves by the same number of hertz — not by
//! the same ratio, as a pitch shifter moves them — so harmonics stop being harmonic: a few hertz
//! is a slow phasing swirl, a few hundred a metallic, bell-like clang. It is single-sideband
//! modulation (Bode's frequency shifter, the 1960s): the input's analytic pair, a quadrature
//! carrier, and the two products summed one way for up and the other for down.
//!
//! ⚠ **Built on [`crate::filter::Hilbert`]**, the product's one 90° network — never a second.
//! Its pair is designed 90° apart from about 0.005 of the rate to 0.495 of it; measured, the
//! unwanted sideband sits at least 45 dB down from about 400 Hz up at 48 kHz (49 dB at 440 Hz,
//! deeper above) and rises below it, where every IIR shifter of this kind leaks.
//!
//! ⛔ The audio thread: the carrier is a phasor turned by a multiply each sample and held on the
//! unit circle by a first-order correction, so no transcendental runs per sample and its phase
//! never drifts.

use crate::filter::Hilbert;

/// ⛔ **One channel's frequency shifter.**
#[derive(Clone, Copy, Debug)]
pub struct FrequencyShifter {
    /// The input's analytic pair.
    hilbert: Hilbert,
    /// The carrier, `(cos, sin)`.
    carrier: (f64, f64),
    /// The carrier's turn a sample, `(cos ω, sin ω)`.
    turn: (f64, f64),
}

impl Default for FrequencyShifter {
    fn default() -> Self {
        Self::new()
    }
}

impl FrequencyShifter {
    /// A shifter at no shift, its state empty.
    #[must_use]
    pub fn new() -> Self {
        Self {
            hilbert: Hilbert::new(),
            carrier: (1.0, 0.0),
            turn: (1.0, 0.0),
        }
    }

    /// Empty it; the carrier back to its start.
    pub fn reset(&mut self) {
        self.hilbert = Hilbert::new();
        self.carrier = (1.0, 0.0);
    }

    /// ⛔ The shift, in hertz (negative turns the carrier the other way). Two transcendentals:
    /// once a block, never a sample.
    pub fn set_shift(&mut self, hz: f64, sample_rate: f64) {
        let rate = if sample_rate.is_finite() && sample_rate > 0.0 {
            sample_rate
        } else {
            48_000.0
        };
        let hz = if hz.is_finite() {
            hz.clamp(-0.5 * rate, 0.5 * rate)
        } else {
            0.0
        };
        let omega = core::f64::consts::TAU * hz / rate;
        self.turn = (omega.cos(), omega.sin());
    }

    /// ⛔ **One sample in; the input shifted up and shifted down.**
    #[inline]
    pub fn process(&mut self, input: f64) -> (f64, f64) {
        let (in_phase, quadrature) = self.hilbert.process(input);
        let (c, s) = self.carrier;
        let (tc, ts) = self.turn;
        let (c, s) = (c * tc - s * ts, s * tc + c * ts);
        // ⚠ Held to the unit circle: `1.5 − ½|z|²` is one Newton step toward `1/|z|`.
        let norm = 1.5 - 0.5 * (c * c + s * s);
        self.carrier = (c * norm, s * norm);
        let (c, s) = self.carrier;
        // The quadrature output leads by 90°: I·cos + Q·sin is the sum, I·cos − Q·sin the
        // difference.
        (in_phase * c + quadrature * s, in_phase * c - quadrature * s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::f64::consts::TAU;

    /// The amplitude of `freq` in `signal`, by a Hann-windowed single-bin DFT.
    fn amplitude_at(signal: &[f64], freq: f64, rate: f64) -> f64 {
        let n = signal.len() as f64;
        let (mut re, mut im, mut weight) = (0.0, 0.0, 0.0);
        for (index, value) in signal.iter().enumerate() {
            let t = index as f64;
            let window = 0.5 - 0.5 * (TAU * t / n).cos();
            re += value * window * (TAU * freq * t / rate).cos();
            im += value * window * (TAU * freq * t / rate).sin();
            weight += window;
        }
        2.0 * re.hypot(im) / weight
    }

    #[test]
    fn a_sine_moves_up_and_down_by_the_shift_and_its_image_stays_down() {
        let rate = 48_000.0;
        for (tone, shift) in [(1_000.0, 100.0), (3_000.0, 450.0), (500.0, -60.0)] {
            let mut shifter = FrequencyShifter::new();
            shifter.set_shift(shift, rate);
            let (mut up, mut down) = (Vec::new(), Vec::new());
            for n in 0..48_000 {
                let x = (TAU * tone * f64::from(n) / rate).sin();
                let (u, d) = shifter.process(x);
                up.push(u);
                down.push(d);
            }
            let (up, down) = (&up[24_000..], &down[24_000..]);
            let wanted_up = amplitude_at(up, tone + shift, rate);
            let image_up = amplitude_at(up, tone - shift, rate);
            let wanted_down = amplitude_at(down, tone - shift, rate);
            let image_down = amplitude_at(down, tone + shift, rate);
            assert!(
                (wanted_up - 1.0).abs() < 0.01,
                "{tone} {shift}: {wanted_up}"
            );
            assert!(
                (wanted_down - 1.0).abs() < 0.01,
                "{tone} {shift}: {wanted_down}"
            );
            // The other sideband at least 45 dB down (49 dB is the worst here, 440 Hz from 500).
            assert!(
                image_up < 0.005_6 && image_down < 0.005_6,
                "{image_up} {image_down}"
            );
        }
    }

    #[test]
    fn the_carrier_never_drifts_off_the_unit_circle() {
        let mut shifter = FrequencyShifter::new();
        shifter.set_shift(1_234.5, 44_100.0);
        for _ in 0..10_000_000 {
            shifter.process(0.0);
        }
        let (c, s) = shifter.carrier;
        assert!((c * c + s * s - 1.0).abs() < 1e-12);
    }
}
