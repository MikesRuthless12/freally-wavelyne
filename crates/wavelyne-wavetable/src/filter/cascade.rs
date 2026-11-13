//! ⛔ **The slopes** — low and high pass at 6, 18, 24, 36 and 48 dB an octave, band pass and
//! notch at 24, peak at 12 and 24, and a band reject: Butterworth cascades of trapezoidal
//! state-variable stages (and one one-pole for an odd order), every stage solved per sample.
//!
//! ▶ **Butterworth, with the resonance on the sharpest stage.** An order-`n` low pass is `n/2`
//! state-variable stages at the cutoff, each damped as Butterworth's pole pairs are
//! (`k = 2·cos ψ`), plus a one-pole when `n` is odd; the resonance narrows only the stage whose
//! poles already sit nearest the axis, so the slope stays the slope and the peak sits on the
//! cutoff. ⚠ A 6 dB slope is one pole and cannot resonate: its resonance does nothing.
//!
//! **Shape** (`ShapeRole::Saturation`): above zero, the resonant stage's band state is held by a
//! soft limit, harder as it rises; at zero and below, clean.

use super::math::{self, soft, stage_response, Cx, Drive, OnePole, Stage};
use super::{FilterModel, FilterSettings};

/// The most state-variable stages a mode runs.
const STAGES: usize = 4;

/// What a mode is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// Low pass of `n` poles.
    Low(usize),
    /// High pass of `n` poles.
    High(usize),
    /// Two band passes in a row.
    Band24,
    /// Two notches in a row.
    Notch24,
    /// One peak (`low − high`).
    Peak12,
    /// Two peaks in a row.
    Peak24,
    /// A low pass and a high pass apart, summed.
    Reject,
}

/// The modes, in the model's order.
const MODES: [Mode; 15] = [
    Mode::Low(1),
    Mode::Low(3),
    Mode::Low(4),
    Mode::Low(6),
    Mode::Low(8),
    Mode::High(1),
    Mode::High(3),
    Mode::High(4),
    Mode::High(6),
    Mode::High(8),
    Mode::Band24,
    Mode::Notch24,
    Mode::Peak12,
    Mode::Peak24,
    Mode::Reject,
];

/// Butterworth's damping for each pole pair of an order-`n` filter, sharpest last.
fn butterworth(n: usize) -> ([f64; STAGES], usize) {
    let mut out = [core::f64::consts::SQRT_2; STAGES];
    let pairs = (n / 2).min(STAGES);
    #[allow(clippy::cast_precision_loss)]
    for (m, k) in out.iter_mut().enumerate().take(pairs) {
        // ψ from the negative real axis, smallest (gentlest) first.
        let psi = if n.is_multiple_of(2) {
            core::f64::consts::PI * (2 * m + 1) as f64 / (2 * n) as f64
        } else {
            core::f64::consts::PI * (m + 1) as f64 / n as f64
        };
        *k = 2.0 * psi.cos();
    }
    (out, pairs)
}

/// One voice's channel: the one-pole and the stages.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Lane {
    /// The one-pole's state.
    pole: f64,
    /// The stages' `[ic1, ic2]`.
    stages: [[f64; 2]; STAGES],
    /// The band reject's second branch.
    other: [f64; 2],
}

/// A mode's coefficients for one channel and segment.
#[derive(Clone, Copy, Debug, Default)]
struct Plan {
    /// The one-pole, if odd.
    pole: Option<OnePole>,
    /// The stages.
    stages: [Stage; STAGES],
    /// How many run.
    count: usize,
    /// The band reject's second branch (a high pass).
    other: Stage,
}

/// ⛔ The cascades, for every voice of one unit.
#[derive(Clone, Debug, Default)]
pub struct Cascade {
    /// One pair of lanes per voice.
    lanes: Vec<[Lane; 2]>,
}

/// The single peak's least damping: a peak of `2/k` = 16 (+24 dB).
const PEAK12_DAMPING: f64 = 0.125;
/// Each of the double peak's: `(2/k)²` = 16 (+24 dB).
const PEAK24_DAMPING: f64 = 0.5;

/// The resonant stage's damping, from Butterworth's `k` at no resonance to 0.03.
fn resonant(k: f64, resonance: f64) -> f64 {
    let r = resonance.clamp(0.0, 1.0);
    k * (1.0 - r) + 0.03 * r
}

/// The band reject's half-width, in octaves, at a shape.
fn reject_width(shape: f64) -> f64 {
    0.5 * (1.5 * shape.clamp(-1.0, 1.0)).exp2()
}

impl Cascade {
    /// The coefficients at a cutoff.
    fn plan(mode: Mode, cutoff: f64, settings: &FilterSettings) -> Plan {
        let g = math::warp(cutoff, settings.rate);
        let mut plan = Plan::default();
        match mode {
            Mode::Low(n) | Mode::High(n) => {
                let (ks, pairs) = butterworth(n);
                if !n.is_multiple_of(2) {
                    plan.pole = Some(OnePole::new(g));
                }
                for (at, k) in ks.iter().enumerate().take(pairs) {
                    let k = if at + 1 == pairs {
                        resonant(*k, settings.resonance)
                    } else {
                        *k
                    };
                    plan.stages[at] = Stage::new(g, k);
                }
                plan.count = pairs;
            }
            Mode::Band24 | Mode::Notch24 => {
                let k = math::damping(settings.resonance);
                plan.stages[0] = Stage::new(g, k);
                plan.stages[1] = Stage::new(g, k);
                plan.count = 2;
            }
            Mode::Peak24 => {
                // ⚠ A peak's height is `2/k` a stage: held to +24 dB in all at full resonance.
                let k = math::damping(settings.resonance).max(PEAK24_DAMPING);
                plan.stages[0] = Stage::new(g, k);
                plan.stages[1] = Stage::new(g, k);
                plan.count = 2;
            }
            Mode::Peak12 => {
                // Held to +24 dB at full resonance.
                let k = math::damping(settings.resonance).max(PEAK12_DAMPING);
                plan.stages[0] = Stage::new(g, k);
                plan.count = 1;
            }
            Mode::Reject => {
                let width = reject_width(settings.shape);
                let k = resonant(core::f64::consts::SQRT_2, settings.resonance);
                plan.stages[0] = Stage::new(math::warp(cutoff * (-width).exp2(), settings.rate), k);
                plan.other = Stage::new(math::warp(cutoff * width.exp2(), settings.rate), k);
                plan.count = 1;
            }
        }
        plan
    }

    /// The mode at an index; past the end, the first.
    fn mode(index: usize) -> Mode {
        MODES.get(index).copied().unwrap_or(MODES[0])
    }
}

impl FilterModel for Cascade {
    fn prepare(&mut self, _rate: f64, voices: usize) {
        self.lanes = vec![[Lane::default(); 2]; voices];
    }

    fn reset(&mut self) {
        self.lanes.fill([Lane::default(); 2]);
    }

    fn reset_voice(&mut self, voice: usize) {
        if let Some(lanes) = self.lanes.get_mut(voice) {
            *lanes = [Lane::default(); 2];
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
        let mode = Self::mode(settings.mode);
        let drive = Drive::new(settings.drive, settings.clean);
        let mix = settings.mix.clamp(0.0, 1.0);
        let limit = (4.0 * settings.shape).max(0.0);
        for (channel, lane) in [left, right].into_iter().enumerate() {
            let plan = Self::plan(mode, settings.cutoff_of(channel), settings);
            let state = &mut lanes[channel];
            let last = plan.count.saturating_sub(1);
            for sample in lane.iter_mut() {
                let dry = math::finite(*sample);
                let x = drive.input(dry);
                let wet = match mode {
                    Mode::Low(_) | Mode::High(_) => {
                        let high = matches!(mode, Mode::High(_));
                        let mut y = x;
                        if let Some(pole) = plan.pole {
                            let low = pole.low(&mut state.pole, y);
                            y = if high { y - low } else { low };
                        }
                        for at in 0..plan.count {
                            let stage = &plan.stages[at];
                            let (band, low) = stage.tick(&mut state.stages[at], y);
                            y = if high { y - stage.k * band - low } else { low };
                            if at == last && limit > 0.0 {
                                state.stages[at][0] = soft(limit * state.stages[at][0]) / limit;
                            }
                        }
                        y
                    }
                    Mode::Band24 | Mode::Notch24 | Mode::Peak24 => {
                        let mut y = x;
                        for at in 0..2 {
                            let stage = &plan.stages[at];
                            let (band, low) = stage.tick(&mut state.stages[at], y);
                            y = match mode {
                                Mode::Band24 => stage.k * band,
                                Mode::Notch24 => y - stage.k * band,
                                _ => 2.0 * low + stage.k * band - y,
                            };
                            if limit > 0.0 {
                                state.stages[at][0] = soft(limit * state.stages[at][0]) / limit;
                            }
                        }
                        y
                    }
                    Mode::Peak12 => {
                        let stage = &plan.stages[0];
                        let (band, low) = stage.tick(&mut state.stages[0], x);
                        if limit > 0.0 {
                            state.stages[0][0] = soft(limit * state.stages[0][0]) / limit;
                        }
                        2.0 * low + stage.k * band - x
                    }
                    Mode::Reject => {
                        let low = plan.stages[0].tick(&mut state.stages[0], x).1;
                        let (band, low_other) = plan.other.tick(&mut state.other, x);
                        let high = x - plan.other.k * band - low_other;
                        low + high
                    }
                };
                *sample = (wet * drive.pull - dry) * mix + dry;
            }
            state.pole = math::clean(state.pole);
            for stage in &mut state.stages {
                stage[0] = math::clean(stage[0]);
                stage[1] = math::clean(stage[1]);
            }
            state.other = [math::clean(state.other[0]), math::clean(state.other[1])];
        }
    }

    fn response_db(&self, settings: &FilterSettings, freq: f64) -> f64 {
        self.response(settings, freq).db()
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Cascade {
    /// ⛔ The response, as a complex number.
    #[must_use]
    pub fn response(&self, settings: &FilterSettings, freq: f64) -> Cx {
        let mode = Self::mode(settings.mode);
        let plan = Self::plan(mode, settings.cutoff, settings);
        let g = math::warp(settings.cutoff, settings.rate);
        let w = math::analog(freq, settings.rate, g);
        let one = Cx::real(1.0);
        let h = match mode {
            Mode::Low(_) | Mode::High(_) => {
                let high = matches!(mode, Mode::High(_));
                let mut h = one;
                if plan.pole.is_some() {
                    let low = math::one_pole_response(w);
                    h = if high { one - low } else { low };
                }
                for stage in plan.stages.iter().take(plan.count) {
                    let (low, _, hp) = stage_response(w, stage.k);
                    h = h * if high { hp } else { low };
                }
                h
            }
            Mode::Band24 | Mode::Notch24 | Mode::Peak24 => {
                let k = plan.stages[0].k;
                let (low, band, high) = stage_response(w, k);
                let one_stage = match mode {
                    Mode::Band24 => band.scale(k),
                    Mode::Notch24 => one - band.scale(k),
                    _ => low - high,
                };
                one_stage * one_stage
            }
            Mode::Peak12 => {
                let (low, _, high) = stage_response(w, plan.stages[0].k);
                low - high
            }
            Mode::Reject => {
                // ⚠ Each branch at its own prewarped cutoff.
                let width = reject_width(settings.shape);
                let branch = |cutoff: f64| {
                    let g = math::warp(cutoff, settings.rate);
                    math::analog(freq, settings.rate, g)
                };
                let low =
                    stage_response(branch(settings.cutoff * (-width).exp2()), plan.stages[0].k).0;
                let high = stage_response(branch(settings.cutoff * width.exp2()), plan.other.k).2;
                low + high
            }
        };
        math::mixed(h, settings.mix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(mode: usize, freq: f64) -> f64 {
        at_cutoff(mode, 1_000.0, freq)
    }

    fn at_cutoff(mode: usize, cutoff: f64, freq: f64) -> f64 {
        Cascade::default().response_db(
            &FilterSettings {
                mode,
                cutoff,
                ..FilterSettings::default()
            },
            freq,
        )
    }

    #[test]
    fn every_slope_falls_at_its_rate_and_is_three_db_down_at_the_cutoff() {
        for (mode, slope) in [(0, 6.0), (1, 18.0), (2, 24.0), (3, 36.0), (4, 48.0)] {
            // ⚠ Measured three octaves above a low cutoff: near Nyquist the trapezoidal map
            // steepens every slope, by design.
            let fall = at_cutoff(mode, 100.0, 800.0) - at_cutoff(mode, 100.0, 1_600.0);
            assert!((fall - slope).abs() < 1.0, "low {mode}: {fall}");
            assert!(
                (at(mode, 1_000.0) + 3.01).abs() < 0.05,
                "low {mode} at the cutoff"
            );
            assert!(at(mode, 10.0).abs() < 0.01);
        }
        for (mode, slope) in [(5, 6.0), (6, 18.0), (7, 24.0), (8, 36.0), (9, 48.0)] {
            let rise = at(mode, 125.0) - at(mode, 62.5);
            assert!((rise - slope).abs() < 1.0, "high {mode}: {rise}");
            assert!(
                (at(mode, 1_000.0) + 3.01).abs() < 0.05,
                "high {mode} at the cutoff"
            );
        }
        // Band and peak are unity at the cutoff; the notch is deep there.
        assert!(at(10, 1_000.0).abs() < 1e-6);
        assert!(at(11, 1_000.0) < -100.0);
        // A band reject is deep between its two edges and open far from them.
        assert!(at(14, 1_000.0) < -6.0, "{}", at(14, 1_000.0));
        assert!(at(14, 50.0).abs() < 0.1 && at(14, 15_000.0).abs() < 0.5);
    }

    #[test]
    fn butterworth_damps_its_pairs_as_published() {
        let (k, pairs) = butterworth(4);
        assert_eq!(pairs, 2);
        assert!((k[0] - 1.847_759).abs() < 1e-5 && (k[1] - 0.765_367).abs() < 1e-5);
        let (k, pairs) = butterworth(3);
        assert_eq!(pairs, 1);
        assert!((k[0] - 1.0).abs() < 1e-12);
    }
}
