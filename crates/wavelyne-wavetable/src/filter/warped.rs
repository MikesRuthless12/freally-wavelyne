//! ⛔ **The level-warped low passes** — a 12 dB state-variable low pass whose cutoff
//! (**Warp Cutoff Low**) or resonance (**Warp Resonance Low**) moves with the signal's own level,
//! sample by sample: louder opens it (or sharpens it), so its tone follows the playing.
//!
//! **Shape** (`ShapeRole::Warp`): how far the level moves it — none at −100 %, up to three
//! octaves of cutoff (or nearly all the damping) at +100 %. The coefficients are solved every
//! sample (one division, no transcendental): the level is the louder of the input and the low
//! pass's own last output, through a soft clip. ⚠ Level-dependent, so [`Warped::response`] is
//! the quiet response.

use super::math::{self, soft, stage_response, Cx, Drive};
use super::{FilterModel, FilterSettings};

/// ⛔ The level-warped low passes, for every voice of one unit.
#[derive(Clone, Debug, Default)]
pub struct Warped {
    /// Each voice's two channels' `[ic1, ic2, last]`.
    states: Vec<[[f64; 3]; 2]>,
}

/// How far the level reaches at a shape.
fn reach(shape: f64) -> f64 {
    let shape = if shape.is_finite() {
        shape.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    (shape + 1.0) * 0.5
}

impl Warped {
    /// ⛔ The quiet response.
    #[must_use]
    pub fn response(&self, settings: &FilterSettings, freq: f64) -> Cx {
        let g = math::warp(settings.cutoff, settings.rate);
        let w = math::analog(freq, settings.rate, g);
        math::mixed(
            stage_response(w, math::damping(settings.resonance)).0,
            settings.mix,
        )
    }
}

impl FilterModel for Warped {
    fn prepare(&mut self, _rate: f64, voices: usize) {
        self.states = vec![[[0.0; 3]; 2]; voices];
    }

    fn reset(&mut self) {
        self.states.fill([[0.0; 3]; 2]);
    }

    fn reset_voice(&mut self, voice: usize) {
        if let Some(state) = self.states.get_mut(voice) {
            *state = [[0.0; 3]; 2];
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
        let warps_cutoff = settings.mode == 0;
        let drive = Drive::new(settings.drive, settings.clean);
        let mix = settings.mix.clamp(0.0, 1.0);
        let reach = reach(settings.shape);
        let k0 = math::damping(settings.resonance);
        let top = math::warp(0.49 * settings.rate, settings.rate);
        for (channel, lane) in [left, right].into_iter().enumerate() {
            let g0 = math::warp(settings.cutoff_of(channel), settings.rate);
            // Three octaves at full reach: g·(1 + 7·level), held under Nyquist.
            let spread = 7.0 * reach;
            let state = &mut states[channel];
            for sample in lane.iter_mut() {
                let dry = math::finite(*sample);
                let x = drive.input(dry);
                // The level: the input's, and the output's ring, whichever is louder.
                let level = soft(x.abs().max(state[2].abs()));
                let (g, k) = if warps_cutoff {
                    ((g0 * (1.0 + spread * level)).min(top), k0)
                } else {
                    (g0, (k0 * (1.0 - 0.95 * reach * level)).max(0.02))
                };
                let a1 = 1.0 / (1.0 + g * (g + k));
                let a2 = g * a1;
                let a3 = g * a2;
                let v3 = x - state[1];
                let v1 = a1 * state[0] + a2 * v3;
                let v2 = a2 * state[0] + a3 * v3 + state[1];
                state[0] = 2.0 * v1 - state[0];
                state[1] = 2.0 * v2 - state[1];
                state[2] = v2;
                *sample = (v2 * drive.pull - dry) * mix + dry;
            }
            *state = state.map(math::clean);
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
    use crate::testing::amplitude_at;
    use core::f64::consts::TAU;

    /// The share of a 4 kHz sine that gets through, at a level.
    fn through(mode: usize, level: f64) -> f64 {
        let mut model = Warped::default();
        model.prepare(48_000.0, 1);
        let set = FilterSettings {
            mode,
            cutoff: 500.0,
            resonance: 0.3,
            shape: 1.0,
            ..FilterSettings::default()
        };
        let mut left: Vec<f64> = (0..24_000)
            .map(|n| level * (TAU * 4_000.0 * f64::from(n) / 48_000.0).sin())
            .collect();
        let mut right = left.clone();
        for (l, r) in left.chunks_mut(32).zip(right.chunks_mut(32)) {
            model.process(0, &set, l, r);
        }
        amplitude_at(&left[12_000..], 4_000.0, 48_000.0) / level
    }

    #[test]
    fn louder_opens_the_cutoff_warp() {
        // Quiet: a 500 Hz low pass at 4 kHz is about −36 dB. Loud: it has opened.
        let quiet = through(0, 0.001);
        let loud = through(0, 4.0);
        assert!(quiet < 0.03, "{quiet}");
        assert!(loud > 2.0 * quiet, "{loud} {quiet}");
    }
}
