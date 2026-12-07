//! ⛔ **Poles and Zeros** — one resonant pole pair and one zero pair, placed by the knobs.
//!
//! The poles sit at the cutoff's angle on the unit disc, as close to its edge as the resonance
//! says (a bandwidth of 1.5 times the cutoff at none, 2 % of it at full); the zeros sit on the
//! edge itself (a true notch),
//! at the cutoff moved by the shape (`ShapeRole::Zero`: three octaves down at −100 %, three up
//! at +100 %, on the poles at zero — a notch inside a peak). The section is normalised to unity
//! at whichever end of the band the zeros are farther from. A direct-form biquad (transposed),
//! its coefficients once a segment; its response is its own transfer function.
//!
//! ⚠ A layout of several poles and zeros drawn by hand is the face's (TASK-674) and the patch's
//! data; this is the knob-placed section that layout's sections will be.

use super::math::{self, Cx, Drive};
use super::{FilterModel, FilterSettings};

/// The section's coefficients: `b0 b1 b2` over `1 a1 a2`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
}

/// ⛔ The pole-zero section, for every voice of one unit.
#[derive(Clone, Debug, Default)]
pub struct PoleZero {
    /// Each voice's two channels' `[s1, s2]`.
    states: Vec<[[f64; 2]; 2]>,
}

impl PoleZero {
    /// The section at a cutoff.
    fn biquad(cutoff: f64, settings: &FilterSettings) -> Biquad {
        let rate = settings.rate.max(1.0);
        let nyquist = core::f64::consts::PI;
        let angle = |hz: f64| {
            let hz = if hz.is_finite() { hz } else { 1_000.0 };
            (core::f64::consts::TAU * hz / rate).clamp(1e-4, nyquist - 1e-4)
        };
        let shape = if settings.shape.is_finite() {
            settings.shape.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let r = settings.resonance.clamp(0.0, 1.0);
        let theta_p = angle(cutoff);
        let theta_z = angle(cutoff * (3.0 * shape).exp2());
        // The poles' bandwidth a share of the cutoff (a constant Q): 1.5× it at no resonance,
        // 2 % at full (a Q of 50); the radius `e^(−π·bandwidth/rate)`.
        let cutoff = if cutoff.is_finite() { cutoff } else { 1_000.0 };
        let bandwidth = cutoff.abs() * (1.5 * (1.0 - r) + 0.02);
        let radius = (-core::f64::consts::PI * bandwidth / rate)
            .exp()
            .clamp(0.0, 0.999_9);
        let b = [1.0, -2.0 * theta_z.cos(), 1.0];
        let a = [-2.0 * radius * theta_p.cos(), radius * radius];
        // Unity at DC if the zeros are nearer Nyquist, else at Nyquist.
        let gain = if theta_z > nyquist * 0.5 {
            (1.0 + a[0] + a[1]) / (b[0] + b[1] + b[2])
        } else {
            (1.0 - a[0] + a[1]) / (b[0] - b[1] + b[2])
        };
        let gain = if gain.is_finite() { gain } else { 1.0 };
        Biquad {
            b: b.map(|b| b * gain),
            a,
        }
    }

    /// ⛔ The response, as a complex number.
    #[must_use]
    pub fn response(&self, settings: &FilterSettings, freq: f64) -> Cx {
        let rate = settings.rate.max(1.0);
        let q = Self::biquad(settings.cutoff, settings);
        let omega = core::f64::consts::TAU * freq.clamp(0.0, 0.5 * rate) / rate;
        let (z1, z2) = (Cx::delay(omega), Cx::delay(2.0 * omega));
        let num = Cx::real(q.b[0]) + z1.scale(q.b[1]) + z2.scale(q.b[2]);
        let den = Cx::real(1.0) + z1.scale(q.a[0]) + z2.scale(q.a[1]);
        math::mixed(num / den, settings.mix)
    }
}

impl FilterModel for PoleZero {
    fn prepare(&mut self, _rate: f64, voices: usize) {
        self.states = vec![[[0.0; 2]; 2]; voices];
    }

    fn reset(&mut self) {
        self.states.fill([[0.0; 2]; 2]);
    }

    fn reset_voice(&mut self, voice: usize) {
        if let Some(state) = self.states.get_mut(voice) {
            *state = [[0.0; 2]; 2];
        }
    }

    fn process(
        &mut self,
        voice: usize,
        settings: &FilterSettings,
        left: &mut [f64],
        right: &mut [f64],
    ) {
        let Some(states) = self.states.get_mut(voice) else {
            return;
        };
        let drive = Drive::new(settings.drive, settings.clean);
        let mix = settings.mix.clamp(0.0, 1.0);
        for (channel, lane) in [left, right].into_iter().enumerate() {
            let q = Self::biquad(settings.cutoff_of(channel), settings);
            let s = &mut states[channel];
            for sample in lane.iter_mut() {
                let dry = math::finite(*sample);
                let x = drive.input(dry);
                let y = q.b[0] * x + s[0];
                s[0] = q.b[1] * x - q.a[0] * y + s[1];
                s[1] = q.b[2] * x - q.a[1] * y;
                *sample = (y * drive.pull - dry) * mix + dry;
            }
            *s = [math::clean(s[0]), math::clean(s[1])];
        }
    }

    fn response_db(&self, settings: &FilterSettings, freq: f64) -> f64 {
        self.response(settings, freq).db()
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_zeros_notch_where_the_shape_puts_them() {
        let model = PoleZero::default();
        let set = FilterSettings {
            cutoff: 500.0,
            resonance: 0.7,
            shape: 1.0 / 3.0,
            ..FilterSettings::default()
        };
        // The zeros an octave above the poles: a deep notch at 1 kHz, a peak near 500 Hz.
        assert!(model.response_db(&set, 1_000.0) < -60.0);
        assert!(model.response_db(&set, 500.0) > model.response_db(&set, 250.0));
    }
}
