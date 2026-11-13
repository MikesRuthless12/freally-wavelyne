//! ⛔ **A clean 12 dB state-variable filter** — the one model the core seeds, so the synth is
//! playable before TASK-668's set arrives.
//!
//! The trapezoidal (zero-delay-feedback) state-variable filter from Zavalishin's published
//! derivation (*The Art of VA Filter Design*, 2012): low, high, band and notch from one pair of
//! integrators, stable at any cutoff below Nyquist and any resonance, its coefficients set once
//! per control tick. ⚠ Drive is a soft clip ahead of it, off at zero (and in clean mode).
//!
//! TASK-668 kept it as it was at its defaults, and gave it the unit's stereo offset (a cutoff a
//! channel) and the shape (`ShapeRole::Saturation`: above zero, the band state held by a soft
//! limit, so the resonance saturates; at zero and below, exactly the seeded filter).

use super::{FilterModel, FilterSettings};

/// The modes: low pass, high pass, band pass (unity at its peak), notch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// 12 dB low pass.
    Low,
    /// 12 dB high pass.
    High,
    /// Band pass, unity at the centre.
    Band,
    /// Notch.
    Notch,
}

impl Mode {
    /// The mode at an index; past the end is low pass.
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::High,
            2 => Self::Band,
            3 => Self::Notch,
            _ => Self::Low,
        }
    }
}

/// The damping `k` at a resonance `0 ..= 1`: √2 (no peak) down to 0.03 (a peak of about 30 dB).
#[must_use]
pub fn damping(resonance: f64) -> f64 {
    let resonance = resonance.clamp(0.0, 1.0);
    core::f64::consts::SQRT_2.mul_add(1.0 - resonance, 0.03 * resonance)
}

/// The prewarped gain `g` for a cutoff, held under Nyquist.
fn gain(cutoff: f64, rate: f64) -> f64 {
    let rate = rate.max(1.0);
    let cutoff = if cutoff.is_finite() {
        cutoff.clamp(5.0, 0.49 * rate)
    } else {
        1_000.0
    };
    (core::f64::consts::PI * cutoff / rate).tan()
}

/// One voice's two channels' integrator states.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct State {
    /// `[ic1, ic2]` per channel.
    channels: [[f64; 2]; 2],
}

/// ⛔ The state-variable filter, for every voice of one unit.
#[derive(Clone, Debug, Default)]
pub struct Svf {
    /// One state per voice.
    states: Vec<State>,
}

impl FilterModel for Svf {
    fn prepare(&mut self, _rate: f64, voices: usize) {
        self.states = vec![State::default(); voices];
    }

    fn reset(&mut self) {
        self.states.fill(State::default());
    }

    fn reset_voice(&mut self, voice: usize) {
        if let Some(state) = self.states.get_mut(voice) {
            *state = State::default();
        }
    }

    fn process(
        &mut self,
        voice: usize,
        settings: &FilterSettings,
        left: &mut [f64],
        right: &mut [f64],
    ) {
        let Some(state) = self.states.get_mut(voice) else {
            return;
        };
        let k = damping(settings.resonance);
        let mode = Mode::from_index(settings.mode);
        let drive = settings.drive.clamp(0.0, 1.0);
        let push = 9.0f64.mul_add(drive, 1.0);
        let mix = settings.mix.clamp(0.0, 1.0);
        // ⚠ Shape above zero: the band state held by a soft limit (the resonance saturates);
        // at zero and below, exactly the seeded filter.
        let limit = if settings.shape.is_finite() {
            (4.0 * settings.shape).max(0.0)
        } else {
            0.0
        };
        for (channel, lane) in [left, right].into_iter().enumerate() {
            let g = gain(settings.cutoff_of(channel), settings.rate);
            let a1 = 1.0 / g.mul_add(g + k, 1.0);
            let a2 = g * a1;
            let a3 = g * a2;
            let [mut ic1, mut ic2] = state.channels[channel];
            for sample in lane.iter_mut() {
                // ⚠ A non-finite input is silence, an absurd one held at ±10⁶ (TASK-668); the
                // same bits as the seed for everything else.
                let dry = super::math::finite(*sample);
                let x = if drive > 0.0 && !settings.clean {
                    (push * dry).tanh() / push
                } else {
                    dry
                };
                let v3 = x - ic2;
                let v1 = a1 * ic1 + a2 * v3;
                let v2 = a2 * ic1 + a3 * v3 + ic2;
                ic1 = 2.0 * v1 - ic1;
                ic2 = 2.0 * v2 - ic2;
                if limit > 0.0 {
                    ic1 = super::math::soft(limit * ic1) / limit;
                }
                let wet = match mode {
                    Mode::Low => v2,
                    Mode::High => x - k * v1 - v2,
                    Mode::Band => k * v1,
                    Mode::Notch => x - k * v1,
                };
                *sample = (wet - dry) * mix + dry;
            }
            // ⚠ A non-finite input never poisons the integrators, and nothing decays into
            // subnormals.
            let clean = |value: f64| {
                if value.is_finite() && value.abs() > 1e-20 {
                    value
                } else {
                    0.0
                }
            };
            state.channels[channel] = [clean(ic1), clean(ic2)];
        }
    }

    fn response_db(&self, settings: &FilterSettings, freq: f64) -> f64 {
        let g = gain(settings.cutoff, settings.rate);
        let k = damping(settings.resonance);
        let w = (core::f64::consts::PI * freq.clamp(0.0, 0.5 * settings.rate.max(1.0))
            / settings.rate.max(1.0))
        .tan()
            / g;
        // `s = jw`: the denominator `1 − w² + j·k·w`.
        let (dr, di) = (1.0 - w * w, k * w);
        let denominator = dr.mul_add(dr, di * di);
        // Each mode's numerator over the same denominator, as a complex number.
        let (nr, ni) = match Mode::from_index(settings.mode) {
            Mode::Low => (1.0, 0.0),
            Mode::High => (-w * w, 0.0),
            Mode::Band => (0.0, k * w),
            Mode::Notch => (1.0 - w * w, 0.0),
        };
        let hr = nr.mul_add(dr, ni * di) / denominator;
        let hi = ni.mul_add(dr, -nr * di) / denominator;
        let mix = settings.mix.clamp(0.0, 1.0);
        let (mr, mi) = (1.0 - mix + mix * hr, mix * hi);
        20.0 * mr.hypot(mi).max(1e-12).log10()
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::f64::consts::TAU;

    fn settings(mode: usize, cutoff: f64, resonance: f64) -> FilterSettings {
        FilterSettings {
            mode,
            cutoff,
            resonance,
            ..FilterSettings::default()
        }
    }

    /// The measured level of a sine at `freq` through the filter, in dB.
    fn measured(settings: &FilterSettings, freq: f64) -> f64 {
        let mut svf = Svf::default();
        svf.prepare(settings.rate, 1);
        let frames = 48_000;
        let mut left: Vec<f64> = (0..frames)
            .map(|n| (TAU * freq * f64::from(n) / settings.rate).sin())
            .collect();
        let mut right = left.clone();
        for (l, r) in left.chunks_mut(32).zip(right.chunks_mut(32)) {
            svf.process(0, settings, l, r);
        }
        // ⚠ The level by RMS: a peak read off a few samples a cycle reads low.
        let tail = &left[frames as usize / 2..];
        let power = tail.iter().map(|x| x * x).sum::<f64>() / tail.len() as f64;
        20.0 * (2.0 * power).sqrt().log10()
    }

    #[test]
    fn every_mode_measures_as_its_response_says() {
        for mode in 0..4 {
            for resonance in [0.0, 0.5, 0.9] {
                let set = settings(mode, 1_000.0, resonance);
                let svf = Svf::default();
                for freq in [100.0, 700.0, 1_000.0, 1_500.0, 6_000.0] {
                    let want = svf.response_db(&set, freq);
                    if want < -60.0 {
                        continue;
                    }
                    let got = measured(&set, freq);
                    assert!(
                        (got - want).abs() < 0.1,
                        "mode {mode} res {resonance} at {freq}: {got} against {want}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_low_pass_is_unity_below_and_twelve_db_an_octave_above() {
        let svf = Svf::default();
        let set = settings(0, 1_000.0, 0.0);
        assert!(svf.response_db(&set, 20.0).abs() < 0.01);
        let one = svf.response_db(&set, 4_000.0);
        let two = svf.response_db(&set, 8_000.0);
        assert!((one - two - 12.0).abs() < 1.5, "{one} {two}");
        // Unity band pass at its centre.
        assert!(svf.response_db(&settings(2, 1_000.0, 0.7), 1_000.0).abs() < 0.01);
    }

    #[test]
    fn a_non_finite_input_never_poisons_it() {
        let mut svf = Svf::default();
        svf.prepare(48_000.0, 1);
        let set = settings(0, 1_000.0, 0.95);
        let mut left = [f64::NAN; 8];
        let mut right = [f64::INFINITY; 8];
        svf.process(0, &set, &mut left, &mut right);
        let mut left = [0.5; 8];
        let mut right = [0.5; 8];
        svf.process(0, &set, &mut left, &mut right);
        assert!(left.iter().chain(&right).all(|x| x.is_finite()));
    }
}
