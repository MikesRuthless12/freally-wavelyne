//! ⛔ **The all-pass family** — phasers, the chirping all-pass spread, and the smear.
//!
//! - **Phaser Low, High, Band** (`ShapeRole::Spread`): four second-order all-passes spread around
//!   the cutoff (from all on it to an octave apart), added to the dry for their notches, fed back
//!   (the resonance) through a low pass, a high pass or both.
//! - **All-Pass Spread** (`ShapeRole::Stages`): one to thirty-two second-order all-passes all on
//!   the cutoff, as sharp as the resonance: the magnitude untouched, the frequencies around the
//!   cutoff delayed against the rest — the chirp of a struck spring or a laser.
//! - **All-Pass Smear** (`ShapeRole::Spread`): eight first-order all-passes spread around the
//!   cutoff, fed back by the resonance: transients smeared.
//!
//! Every loop's feedback is one sample late (the phaser's classic form), so each response is
//! exact: [`AllPass::response`] is the same structure's transfer function.

use super::math::{self, stage_response, Cx, Drive, OnePole, Stage};
use super::{FilterModel, FilterSettings};

/// The most second-order stages (the spread's).
const STAGES: usize = 32;
/// The phaser's stages.
const PHASER: usize = 4;
/// The smear's first-order stages.
const SMEAR: usize = 8;

/// What a mode is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// A phaser, a low pass in its loop.
    PhaserLow,
    /// A phaser, a high pass in its loop.
    PhaserHigh,
    /// A phaser, both.
    PhaserBand,
    /// The chirp.
    Spread,
    /// The smear.
    Smear,
}

/// The modes, in the model's order.
const KINDS: [Kind; 5] = [
    Kind::PhaserLow,
    Kind::PhaserHigh,
    Kind::PhaserBand,
    Kind::Spread,
    Kind::Smear,
];

/// One voice's channel.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Lane {
    /// The second-order stages' `[ic1, ic2]`.
    stages: [[f64; 2]; STAGES],
    /// The first-order stages' states.
    poles: [f64; SMEAR],
    /// The loop filters' states.
    filters: [f64; 2],
    /// The chain's last output, fed back.
    last: f64,
}

impl Default for Lane {
    fn default() -> Self {
        Self {
            stages: [[0.0; 2]; STAGES],
            poles: [0.0; SMEAR],
            filters: [0.0; 2],
            last: 0.0,
        }
    }
}

/// A channel's plan for one segment.
#[derive(Clone, Copy, Debug)]
struct Plan {
    /// The second-order stages.
    stages: [Stage; STAGES],
    /// The first-order stages.
    poles: [OnePole; SMEAR],
    /// How many stages run.
    count: usize,
    /// The feedback.
    g: f64,
    /// The loop's low pass and high pass.
    low: Option<OnePole>,
    /// The loop's high pass.
    high: Option<OnePole>,
}

/// ⛔ The all-pass family, for every voice of one unit.
#[derive(Clone, Debug, Default)]
pub struct AllPass {
    /// One pair of lanes per voice.
    lanes: Vec<[Lane; 2]>,
}

/// The mode at an index; past the end, the first.
fn kind(index: usize) -> Kind {
    KINDS.get(index).copied().unwrap_or(KINDS[0])
}

/// A shape held to `−1 ..= 1`.
fn bipolar(shape: f64) -> f64 {
    if shape.is_finite() {
        shape.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

/// Each stage's frequency, against the cutoff: `count` spread over `octaves` either side.
fn spread_ratio(index: usize, count: usize, octaves: f64) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let centre = (count as f64 - 1.0) * 0.5;
    #[allow(clippy::cast_precision_loss)]
    let at = (index as f64 - centre) / centre.max(1.0);
    (at * octaves).exp2()
}

/// The stages of the chirp at a shape.
fn spread_stages(shape: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let stages = (1.0 + (bipolar(shape) + 1.0) * 0.5 * 31.0).round() as usize;
    stages.clamp(1, STAGES)
}

impl AllPass {
    /// The plan at a cutoff.
    fn plan(kind: Kind, cutoff: f64, settings: &FilterSettings) -> Plan {
        let rate = settings.rate;
        let r = settings.resonance.clamp(0.0, 1.0);
        let shape = bipolar(settings.shape);
        let mut plan = Plan {
            stages: [Stage::default(); STAGES],
            poles: [OnePole::default(); SMEAR],
            count: 0,
            g: 0.0,
            low: None,
            high: None,
        };
        match kind {
            Kind::PhaserLow | Kind::PhaserHigh | Kind::PhaserBand => {
                let octaves = (shape + 1.0) * 0.5;
                for (i, stage) in plan.stages.iter_mut().enumerate().take(PHASER) {
                    let at = cutoff * spread_ratio(i, PHASER, octaves);
                    *stage = Stage::new(math::warp(at, rate), 1.0);
                }
                plan.count = PHASER;
                plan.g = 0.9 * r;
                if matches!(kind, Kind::PhaserLow | Kind::PhaserBand) {
                    plan.low = Some(OnePole::new(math::warp(cutoff * 4.0, rate)));
                }
                if matches!(kind, Kind::PhaserHigh | Kind::PhaserBand) {
                    plan.high = Some(OnePole::new(math::warp(cutoff * 0.25, rate)));
                }
            }
            Kind::Spread => {
                let k = 2.0 - 1.9 * r;
                let stage = Stage::new(math::warp(cutoff, rate), k);
                plan.count = spread_stages(shape);
                for slot in plan.stages.iter_mut().take(plan.count) {
                    *slot = stage;
                }
            }
            Kind::Smear => {
                let octaves = 2.0 * (shape + 1.0);
                for (i, pole) in plan.poles.iter_mut().enumerate() {
                    *pole =
                        OnePole::new(math::warp(cutoff * spread_ratio(i, SMEAR, octaves), rate));
                }
                plan.count = SMEAR;
                plan.g = 0.7 * r;
            }
        }
        plan
    }

    /// ⛔ The response, as a complex number.
    #[must_use]
    pub fn response(&self, settings: &FilterSettings, freq: f64) -> Cx {
        let kind = kind(settings.mode);
        let rate = settings.rate.max(1.0);
        let r = settings.resonance.clamp(0.0, 1.0);
        let shape = bipolar(settings.shape);
        let cutoff = settings.cutoff;
        let at = |hz: f64| math::analog(freq, rate, math::warp(hz, rate));
        let one = Cx::real(1.0);
        let z1 = Cx::delay(core::f64::consts::TAU * freq.clamp(0.0, 0.5 * rate) / rate);
        let h = match kind {
            Kind::PhaserLow | Kind::PhaserHigh | Kind::PhaserBand => {
                let octaves = (shape + 1.0) * 0.5;
                let mut chain = one;
                for i in 0..PHASER {
                    let (low, band, high) =
                        stage_response(at(cutoff * spread_ratio(i, PHASER, octaves)), 1.0);
                    chain = chain * (low - band + high);
                }
                let mut filter = one;
                if matches!(kind, Kind::PhaserLow | Kind::PhaserBand) {
                    filter = filter * math::one_pole_response(at(cutoff * 4.0));
                }
                if matches!(kind, Kind::PhaserHigh | Kind::PhaserBand) {
                    filter = filter * (one - math::one_pole_response(at(cutoff * 0.25)));
                }
                // C = AP·(X + g·F·z⁻¹·C)
                let g = 0.9 * r;
                let c = chain / (one - (filter * z1 * chain).scale(g));
                (one + c).scale(0.5)
            }
            Kind::Spread => {
                let k = 2.0 - 1.9 * r;
                let (low, band, high) = stage_response(at(cutoff), k);
                let one_stage = low - band.scale(k) + high;
                let mut chain = one;
                for _ in 0..spread_stages(shape) {
                    chain = chain * one_stage;
                }
                chain
            }
            Kind::Smear => {
                let octaves = 2.0 * (shape + 1.0);
                let mut chain = one;
                for i in 0..SMEAR {
                    let low = math::one_pole_response(at(cutoff * spread_ratio(i, SMEAR, octaves)));
                    chain = chain * (low.scale(2.0) - one);
                }
                let g = 0.7 * r;
                chain / (one - (z1 * chain).scale(g))
            }
        };
        math::mixed(h, settings.mix)
    }
}

impl FilterModel for AllPass {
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
        let kind = kind(settings.mode);
        let drive = Drive::new(settings.drive, settings.clean);
        let mix = settings.mix.clamp(0.0, 1.0);
        for (channel, lane) in [left, right].into_iter().enumerate() {
            let plan = Self::plan(kind, settings.cutoff_of(channel), settings);
            let state = &mut lanes[channel];
            for sample in lane.iter_mut() {
                let dry = math::finite(*sample);
                let x = drive.input(dry);
                let wet = match kind {
                    Kind::PhaserLow | Kind::PhaserHigh | Kind::PhaserBand => {
                        let mut fed = state.last;
                        if let Some(low) = plan.low {
                            fed = low.low(&mut state.filters[0], fed);
                        }
                        if let Some(high) = plan.high {
                            fed -= high.low(&mut state.filters[1], fed);
                        }
                        let mut y = x + plan.g * fed;
                        for at in 0..plan.count {
                            let stage = &plan.stages[at];
                            let (band, _) = stage.tick(&mut state.stages[at], y);
                            y -= 2.0 * stage.k * band;
                        }
                        state.last = y;
                        0.5 * (x + y)
                    }
                    Kind::Spread => {
                        let mut y = x;
                        for at in 0..plan.count {
                            let stage = &plan.stages[at];
                            let (band, _) = stage.tick(&mut state.stages[at], y);
                            y -= 2.0 * stage.k * band;
                        }
                        y
                    }
                    Kind::Smear => {
                        let mut y = x + plan.g * state.last;
                        for (pole, s) in plan.poles.iter().zip(state.poles.iter_mut()) {
                            let low = pole.low(s, y);
                            y = 2.0 * low - y;
                        }
                        state.last = y;
                        y
                    }
                };
                *sample = (wet * drive.pull - dry) * mix + dry;
            }
            for stage in &mut state.stages {
                *stage = [math::clean(stage[0]), math::clean(stage[1])];
            }
            for pole in &mut state.poles {
                *pole = math::clean(*pole);
            }
            state.filters = [math::clean(state.filters[0]), math::clean(state.filters[1])];
            state.last = math::clean(state.last);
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
    fn the_spread_and_the_smear_pass_every_frequency_at_unity() {
        let model = AllPass::default();
        for (mode, resonance) in [(3, 0.0), (3, 0.9), (4, 0.0)] {
            for freq in [30.0, 300.0, 1_000.0, 3_000.0, 18_000.0] {
                let set = FilterSettings {
                    mode,
                    resonance,
                    ..FilterSettings::default()
                };
                assert!(model.response_db(&set, freq).abs() < 1e-9, "{mode} {freq}");
            }
        }
    }

    #[test]
    fn the_spread_delays_its_cutoff_more_than_far_from_it() {
        // ⛔ The chirp: group delay (−dφ/dω) peaks at the cutoff.
        let model = AllPass::default();
        let set = FilterSettings {
            mode: 3,
            cutoff: 1_000.0,
            resonance: 0.8,
            shape: 1.0,
            ..FilterSettings::default()
        };
        let delay = |freq: f64| {
            let step = 1.0;
            let a = model.response(&set, freq - step).arg();
            let b = model.response(&set, freq + step).arg();
            let mut d = b - a;
            while d > core::f64::consts::PI {
                d -= core::f64::consts::TAU;
            }
            while d < -core::f64::consts::PI {
                d += core::f64::consts::TAU;
            }
            -d / (core::f64::consts::TAU * 2.0 * step) * 48_000.0
        };
        assert!(
            delay(1_000.0) > 10.0 * delay(8_000.0),
            "{} {}",
            delay(1_000.0),
            delay(8_000.0)
        );
    }
}
