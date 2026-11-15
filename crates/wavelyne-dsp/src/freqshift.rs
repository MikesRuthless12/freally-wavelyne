//! ⛔⛔ **The frequency shifter — written once, shared** (TASK-671, TASK-668).
//!
//! ▶ **Every partial moved by the same number of hertz**, which is what a frequency shifter is
//! and what a pitch shifter is not: a harmonic tone shifted by 100 Hz stops being harmonic, and
//! that inharmonic, metallic movement is the sound. Small shifts (under a few hertz) are a slow
//! phasing swirl; feed the output back through a delay and each echo climbs (or falls) by the
//! shift again.
//!
//! ## The model
//!
//! Single-sideband modulation (the Hilbert method, the 1960s analogue shifters' own): the input
//! becomes its analytic signal through [`crate::filter::Hilbert`] — the crate's one pair of IIR
//! all-pass chains 90° apart — and is multiplied by a complex oscillator at the shift. The real
//! part of the product is the input moved **up**; with the oscillator conjugated it is the input
//! moved **down**, and both come out of one [`Shifter::process`].
//!
//! ⚠ **The pair is 90° apart only inside its band** (about `0.005·fs` to `0.495·fs`, ±0.7° at
//! the extremes), so the unwanted sideband is suppressed by about 44 dB at the edges and far
//! more in the middle: `a_shift_lands_where_it_is_asked_and_its_mirror_stays_down` holds it.
//! Measured at 48 kHz, it sits at least 45 dB down from about 400 Hz up (49 dB at 440 Hz,
//! deeper above) and rises below it, where every IIR shifter of this kind leaks.
//!
//! ⚠ **The oscillator is a rotating unit phasor**, not a `sin` and a `cos` per sample: one
//! complex multiply a sample, renormalised every [`RENORMALISE`] samples so its length cannot
//! drift. A shift that moves (modulation) changes only the step, so the phase runs on without a
//! click.
//!
//! ## Who reads it
//!
//! Wavelyne Wavetable's effects rack (its frequency shifter unit, TASK-671), the synth's
//! frequency-shifting filter types (TASK-668, `devices::wavetable::filters::shift`) and the
//! frequency shifter on any track (TASK-843). ⛔ Never a second copy: a shifter written twice is
//! two answers to where 1 kHz shifted by 100 Hz lands.

use crate::filter::Hilbert;

/// How many samples the oscillator turns between renormalisations.
pub const RENORMALISE: u32 = 256;

/// ⛔ **Both sidebands of one sample.**
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sidebands {
    /// The input moved up by the shift.
    pub up: f64,
    /// The input moved down by the shift.
    pub down: f64,
}

impl Sidebands {
    /// ⛔⛔ **How much of each sideband a direction takes**, `(up, down)`: all up at `1`, all down
    /// at `-1`, half each at `0` (a ring modulator's two sidebands), crossfaded between. The one
    /// law for every steered shift — the rack's Direction and Spread, the filter types' Shift
    /// Up, Down and Both with its balance — and what a drawn response reads. ⚠ A non-finite
    /// direction is `0`.
    #[must_use]
    pub fn shares(direction: f64) -> (f64, f64) {
        let direction = if direction.is_finite() {
            direction.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let up = 0.5 * (1.0 + direction);
        (up, 1.0 - up)
    }

    /// ⛔ **The shift as one signed number**: `up` for a positive direction, `down` for a
    /// negative one, crossfaded between by [`Self::shares`]. `direction` is `-1 ..= 1`.
    #[must_use]
    pub fn steered(self, direction: f64) -> f64 {
        let (up, down) = Self::shares(direction);
        self.up * up + self.down * down
    }
}

/// ⛔⛔ **One channel's frequency shifter.**
///
/// ⚠ `Copy`, small, and allocation-free: a device holds one per channel and builds it anywhere.
#[derive(Clone, Copy, Debug)]
pub struct Shifter {
    /// The analytic signal.
    hilbert: Hilbert,
    /// The oscillator's phasor, `cos` and `sin`.
    phasor: (f64, f64),
    /// One sample's turn, `cos` and `sin`.
    step: (f64, f64),
    /// Samples since the phasor was last renormalised.
    count: u32,
    /// The shift, in hertz.
    hz: f64,
}

impl Default for Shifter {
    fn default() -> Self {
        Self::new()
    }
}

impl Shifter {
    /// ⛔ A shifter at no shift, its state empty and its phase at zero.
    #[must_use]
    pub fn new() -> Self {
        Self {
            hilbert: Hilbert::new(),
            phasor: (1.0, 0.0),
            step: (1.0, 0.0),
            count: 0,
            hz: 0.0,
        }
    }

    /// ⛔ **The shift**, in hertz, at `rate`. ⚠ A positive shift turns the phasor forwards: the
    /// [`Sidebands::up`] output is the input moved up by `hz`. The phase is kept. ⚠ Held within
    /// half the rate either way (TASK-668's filter types ask by a cutoff that can reach it).
    ///
    /// ⚠ Two transcendentals: a caller moving the shift every sample should move it every few
    /// dozen instead (the rack moves it once a block, the filter types once a segment).
    pub fn set_shift(&mut self, hz: f64, rate: f64) {
        let rate = if rate.is_finite() && rate > 0.0 {
            rate
        } else {
            48_000.0
        };
        let hz = if hz.is_finite() {
            hz.clamp(-0.5 * rate, 0.5 * rate)
        } else {
            0.0
        };
        self.hz = hz;
        let angle = core::f64::consts::TAU * hz / rate;
        self.step = (angle.cos(), angle.sin());
    }

    /// The shift it was last given, in hertz.
    #[must_use]
    pub const fn shift(&self) -> f64 {
        self.hz
    }

    /// ⛔ **The oscillator back to phase zero** — a retrigger at a note, so every note's shift
    /// starts the same way. The filter's state is kept: the signal has not stopped.
    pub fn retrigger(&mut self) {
        self.phasor = (1.0, 0.0);
        self.count = 0;
    }

    /// Empty the filter and the phase.
    pub fn reset(&mut self) {
        self.hilbert.reset();
        self.retrigger();
    }

    /// ⛔ **One sample in; both sidebands out.** The audio thread: no allocation.
    pub fn process(&mut self, input: f64) -> Sidebands {
        let input = if input.is_finite() { input } else { 0.0 };
        let (in_phase, quadrature) = self.hilbert.process(input);
        let (cos, sin) = self.phasor;
        // ⚠ The quadrature output LEADS the in-phase one by 90° (`filter::Hilbert`), so the
        // analytic signal is `in_phase − j·quadrature`; times `cos ± j·sin`, real part.
        let up = in_phase * cos + quadrature * sin;
        let down = in_phase * cos - quadrature * sin;
        let (step_cos, step_sin) = self.step;
        let turned = (
            cos * step_cos - sin * step_sin,
            cos * step_sin + sin * step_cos,
        );
        self.count += 1;
        self.phasor = if self.count >= RENORMALISE {
            self.count = 0;
            let length = turned.0.hypot(turned.1);
            if length > 0.0 && length.is_finite() {
                (turned.0 / length, turned.1 / length)
            } else {
                (1.0, 0.0)
            }
        } else {
            turned
        };
        Sidebands { up, down }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{magnitude_at, sine};
    use core::f64::consts::TAU;

    const RATE: f64 = 48_000.0;

    fn shifted(freq: f64, shift: f64) -> (Vec<f64>, Vec<f64>) {
        let input = sine(freq, 0.5, 48_000, RATE);
        let mut shifter = Shifter::new();
        shifter.set_shift(shift, RATE);
        let mut up = Vec::with_capacity(input.len());
        let mut down = Vec::with_capacity(input.len());
        for sample in input {
            let both = shifter.process(sample);
            up.push(both.up);
            down.push(both.down);
        }
        (up, down)
    }

    fn db(a: f64, b: f64) -> f64 {
        20.0 * (a / b).log10()
    }

    /// The amplitude of `freq` in `signal`, by a Hann-windowed single-bin DFT.
    fn amplitude_at(signal: &[f64], freq: f64, rate: f64) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let n = signal.len() as f64;
        let (mut re, mut im, mut weight) = (0.0, 0.0, 0.0);
        for (index, value) in signal.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let t = index as f64;
            let window = 0.5 - 0.5 * (TAU * t / n).cos();
            re += value * window * (TAU * freq * t / rate).cos();
            im += value * window * (TAU * freq * t / rate).sin();
            weight += window;
        }
        2.0 * f64::hypot(re, im) / weight
    }

    #[test]
    fn a_shift_lands_where_it_is_asked_and_its_mirror_stays_down() {
        // ⛔ Every partial moved by hertz, not by a ratio: 1 kHz up 100 Hz is 1,100, down is 900;
        // 5 kHz up 100 is 5,100. The sideband not asked for stays 40 dB under the one asked for,
        // and the input itself is gone. ⚠ Every frequency on a whole bin of the half-second
        // measured (2 Hz apart), so a rectangular window leaks nothing between them.
        for (freq, shift) in [(1_000.0, 100.0), (5_000.0, 100.0), (300.0, 38.0)] {
            let (up, down) = shifted(freq, shift);
            let settled = |signal: &[f64]| signal[24_000..].to_vec();
            let (up, down) = (settled(&up), settled(&down));
            let asked_up = magnitude_at(&up, freq + shift, RATE);
            let mirror_up = magnitude_at(&up, freq - shift, RATE);
            let source_up = magnitude_at(&up, freq, RATE);
            assert!((asked_up - 0.5).abs() < 0.01, "{freq} up: {asked_up}");
            assert!(db(mirror_up, asked_up) < -40.0, "{freq} up mirror");
            assert!(db(source_up, asked_up) < -40.0, "{freq} up source");
            let asked_down = magnitude_at(&down, freq - shift, RATE);
            let mirror_down = magnitude_at(&down, freq + shift, RATE);
            assert!((asked_down - 0.5).abs() < 0.01, "{freq} down: {asked_down}");
            assert!(db(mirror_down, asked_down) < -40.0, "{freq} down mirror");
        }
    }

    #[test]
    fn a_sine_moves_up_and_down_by_the_shift_and_its_image_stays_down() {
        // ⛔ TASK-668's measurement, a negative shift among them (the carrier turned the other
        // way): the wanted sideband at full level, the other at least 45 dB down (49 dB is the
        // worst here, 440 Hz from 500).
        for (tone, shift) in [(1_000.0, 100.0), (3_000.0, 450.0), (500.0, -60.0)] {
            let mut shifter = Shifter::new();
            shifter.set_shift(shift, RATE);
            let (mut up, mut down) = (Vec::new(), Vec::new());
            for n in 0..48_000 {
                let x = (TAU * tone * f64::from(n) / RATE).sin();
                let both = shifter.process(x);
                up.push(both.up);
                down.push(both.down);
            }
            let (up, down) = (&up[24_000..], &down[24_000..]);
            let wanted_up = amplitude_at(up, tone + shift, RATE);
            let image_up = amplitude_at(up, tone - shift, RATE);
            let wanted_down = amplitude_at(down, tone - shift, RATE);
            let image_down = amplitude_at(down, tone + shift, RATE);
            assert!(
                (wanted_up - 1.0).abs() < 0.01,
                "{tone} {shift}: {wanted_up}"
            );
            assert!(
                (wanted_down - 1.0).abs() < 0.01,
                "{tone} {shift}: {wanted_down}"
            );
            assert!(
                image_up < 0.005_6 && image_down < 0.005_6,
                "{image_up} {image_down}"
            );
        }
    }

    #[test]
    fn a_shift_past_half_the_rate_is_held_there() {
        let mut shifter = Shifter::new();
        shifter.set_shift(90_000.0, RATE);
        assert!((shifter.shift() - 24_000.0).abs() < 1e-9);
        shifter.set_shift(-90_000.0, RATE);
        assert!((shifter.shift() + 24_000.0).abs() < 1e-9);
        shifter.set_shift(f64::NAN, RATE);
        assert!(shifter.shift().abs() < f64::EPSILON);
    }

    #[test]
    fn the_phasor_keeps_its_length_and_a_retrigger_restarts_it() {
        let mut shifter = Shifter::new();
        shifter.set_shift(1_234.5, RATE);
        for _ in 0..1_000_000 {
            shifter.process(0.0);
        }
        let length = shifter.phasor.0.hypot(shifter.phasor.1);
        assert!((length - 1.0).abs() < 1e-12, "{length}");
        shifter.retrigger();
        assert_eq!(shifter.phasor, (1.0, 0.0));
        // A non-finite input is silence, never a poisoned filter.
        let out = shifter.process(f64::NAN);
        assert!(out.up.is_finite() && out.down.is_finite());
        assert!(shifter.process(0.0).up.is_finite());
    }

    #[test]
    fn steering_crossfades_the_two_sidebands() {
        let both = Sidebands {
            up: 1.0,
            down: -1.0,
        };
        assert!((both.steered(1.0) - 1.0).abs() < 1e-15);
        assert!((both.steered(-1.0) + 1.0).abs() < 1e-15);
        assert!(both.steered(0.0).abs() < 1e-15);
        // ⛔ The one law: whole shares at the ends, halves in the middle, past the ends held
        // there, and a non-finite direction the middle (never a poisoned output).
        assert_eq!(Sidebands::shares(1.0), (1.0, 0.0));
        assert_eq!(Sidebands::shares(-1.0), (0.0, 1.0));
        assert_eq!(Sidebands::shares(0.0), (0.5, 0.5));
        assert_eq!(Sidebands::shares(7.0), (1.0, 0.0));
        assert_eq!(Sidebands::shares(f64::NAN), (0.5, 0.5));
        assert!(both.steered(f64::NAN).abs() < 1e-15);
    }
}
