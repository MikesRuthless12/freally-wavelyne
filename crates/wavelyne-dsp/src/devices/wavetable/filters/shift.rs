//! ⛔ **The frequency-shifting filter types** — Shift Up, Shift Down and Shift Both, on
//! [`crate::freqshift::FrequencyShifter`].
//!
//! The cutoff is the shift: `cutoff − 20 Hz`, so the knob's bottom is no shift at all and every
//! position above it moves the whole spectrum by that many hertz (with key tracking, by an amount
//! that follows the note). The resonance feeds the shifted output back in (up to 90 %), so each
//! pass moves it again — the endless climbing or falling swirl. **Shift Both** sums the two
//! sidebands, its balance the shape (`ShapeRole::Balance`: all up at +100 %, all down at −100 %,
//! even at 0 — a ring modulator's two sidebands). Drive and mix as every type.
//!
//! ⚠ Not linear (no frequency stays where it was), so its response is a nominal line: flat for
//! one sideband, −6 dB for two at even balance.

use wavelyne_wavetable::filter::math::{self, Cx, Drive};
use wavelyne_wavetable::filter::{FilterModel, FilterSettings};

use crate::freqshift::FrequencyShifter;

/// Where the shift starts on the cutoff's travel.
pub const ZERO_HZ: f64 = 20.0;

/// One voice's channel.
#[derive(Clone, Copy, Debug, Default)]
struct Lane {
    /// The shifter.
    shifter: FrequencyShifter,
    /// The last output, fed back.
    last: f64,
}

/// ⛔ The frequency-shifting types, for every voice of one unit.
#[derive(Clone, Debug, Default)]
pub struct ShiftFilter {
    /// One pair of lanes per voice.
    lanes: Vec<[Lane; 2]>,
}

/// The up and down shares at a mode and shape.
fn shares(mode: usize, shape: f64) -> (f64, f64) {
    let shape = if shape.is_finite() {
        shape.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    match mode {
        1 => (0.0, 1.0),
        2 => {
            let up = (shape + 1.0) * 0.5;
            (up, 1.0 - up)
        }
        _ => (1.0, 0.0),
    }
}

/// The shift a cutoff asks for, in hertz.
#[must_use]
pub fn shift_of(cutoff: f64) -> f64 {
    if cutoff.is_finite() {
        (cutoff - ZERO_HZ).max(0.0)
    } else {
        0.0
    }
}

impl FilterModel for ShiftFilter {
    fn prepare(&mut self, _rate: f64, voices: usize) {
        let lane = Lane {
            shifter: FrequencyShifter::new(),
            last: 0.0,
        };
        self.lanes = vec![[lane; 2]; voices];
    }

    fn reset(&mut self) {
        for voice in 0..self.lanes.len() {
            self.reset_voice(voice);
        }
    }

    fn reset_voice(&mut self, voice: usize) {
        if let Some(lanes) = self.lanes.get_mut(voice) {
            for lane in lanes {
                lane.shifter.reset();
                lane.last = 0.0;
            }
        }
    }

    fn process(
        &mut self,
        voice: usize,
        settings: &FilterSettings,
        left: &mut [f64],
        right: &mut [f64],
    ) {
        let Some(lanes) = self.lanes.get_mut(voice) else {
            return;
        };
        let (up, down) = shares(settings.mode, settings.shape);
        let feedback = 0.9 * settings.resonance.clamp(0.0, 1.0);
        let drive = Drive::new(settings.drive, settings.clean);
        let mix = settings.mix.clamp(0.0, 1.0);
        for (channel, samples) in [left, right].into_iter().enumerate() {
            let lane = &mut lanes[channel];
            lane.shifter
                .set_shift(shift_of(settings.cutoff_of(channel)), settings.rate);
            for sample in samples.iter_mut() {
                let dry = math::finite(*sample);
                let x = drive.input(dry);
                let (shifted_up, shifted_down) = lane.shifter.process(x + feedback * lane.last);
                let wet = up * shifted_up + down * shifted_down;
                lane.last = wet;
                *sample = (wet * drive.pull - dry) * mix + dry;
            }
            lane.last = math::clean(lane.last);
        }
    }

    fn response_db(&self, settings: &FilterSettings, _freq: f64) -> f64 {
        let (up, down) = shares(settings.mode, settings.shape);
        // Each sideband at its share of the level.
        let level = up.hypot(down);
        math::mixed(Cx::real(level), settings.mix).db()
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::f64::consts::TAU;
    use wavelyne_wavetable::filter::{type_at, TYPE_NAMES};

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

    fn run(name: &str, cutoff: f64, resonance: f64, shape: f64) -> Vec<f64> {
        let index = TYPE_NAMES.iter().position(|n| *n == name).expect("a type");
        let kind = type_at(index);
        let mut model = ShiftFilter::default();
        model.prepare(48_000.0, 1);
        let settings = FilterSettings {
            mode: kind.mode,
            cutoff,
            resonance,
            shape,
            ..FilterSettings::default()
        };
        let mut left: Vec<f64> = (0..48_000)
            .map(|n| 0.5 * (TAU * 1_000.0 * f64::from(n) / 48_000.0).sin())
            .collect();
        let mut right = left.clone();
        for (l, r) in left.chunks_mut(32).zip(right.chunks_mut(32)) {
            model.process(0, &settings, l, r);
        }
        left.split_off(24_000)
    }

    #[test]
    fn the_cutoff_moves_every_component_by_its_hertz() {
        // A 1 kHz sine, the cutoff at 320 Hz: a 300 Hz shift.
        let up = run("Shift Up", 320.0, 0.0, 0.0);
        assert!((amplitude_at(&up, 1_300.0, 48_000.0) - 0.5).abs() < 0.01);
        assert!(amplitude_at(&up, 700.0, 48_000.0) < 0.002);
        let down = run("Shift Down", 320.0, 0.0, 0.0);
        assert!((amplitude_at(&down, 700.0, 48_000.0) - 0.5).abs() < 0.01);
        assert!(amplitude_at(&down, 1_300.0, 48_000.0) < 0.002);
        // Both, evenly: each sideband at half.
        let both = run("Shift Both", 320.0, 0.0, 0.0);
        assert!((amplitude_at(&both, 1_300.0, 48_000.0) - 0.25).abs() < 0.01);
        assert!((amplitude_at(&both, 700.0, 48_000.0) - 0.25).abs() < 0.01);
        // At the knob's bottom, nothing moves.
        let none = run("Shift Up", ZERO_HZ, 0.0, 0.0);
        assert!((amplitude_at(&none, 1_000.0, 48_000.0) - 0.5).abs() < 0.01);
    }

    #[test]
    fn fed_back_it_climbs_and_stays_bounded() {
        // The resonance shifts the shifted again: 1.3 kHz, 1.6 kHz, …
        let up = run("Shift Up", 320.0, 1.0, 0.0);
        assert!(amplitude_at(&up, 1_600.0, 48_000.0) > 0.1);
        assert!(up.iter().all(|x| x.is_finite() && x.abs() < 10.0));
    }
}
