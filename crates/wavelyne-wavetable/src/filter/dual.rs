//! ⛔ **Two responses at once** — twelve pairs of 12 dB responses in a row, four morphing
//! multimodes, and a one-knob sweep from low pass to high pass.
//!
//! - **The pairs** (`ShapeRole::Spread`): the first response at `cutoff·2^(2·shape)`, the second
//!   at `cutoff·2^(−2·shape)`, in series — so "Low High" opened apart is a band between its two
//!   edges, "Band Band" two peaks, "Notch Notch" two notches. At zero shape both sit on the
//!   cutoff.
//! - **The morphs** (`ShapeRole::Morph`): one state-variable filter whose output crossfades
//!   through three responses as the shape goes from −100 % to +100 % (low → band → high, low →
//!   peak → high, low → notch → high, and notch → flat → bell).
//! - **The sweep** (no shape): the cutoff's travel itself, low pass below the middle (opening as
//!   it rises), flat at the middle, high pass above it — a mixer's one-knob filter.
//! - **The low-pass gate** (no shape): a 12 dB low pass whose level closes with its cutoff
//!   ([`gate_level`]), so one envelope on the cutoff plucks tone and level together.

use super::math::{self, soft, stage_response, Cx, Drive, Stage};
use super::{FilterModel, FilterSettings};

/// One response of a state-variable stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Response {
    /// Low pass.
    Low,
    /// Band pass, unity at its peak.
    Band,
    /// Peak (`low − high`).
    Peak,
    /// Notch.
    Notch,
    /// High pass.
    High,
}

/// What a mode is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// Two responses in a row, the first at the upper cutoff.
    Pair(Response, Response),
    /// Low → band → high.
    MorphBand,
    /// Low → peak → high.
    MorphPeak,
    /// Low → notch → high.
    MorphNotch,
    /// Notch → flat → bell.
    MorphBell,
    /// Low pass below the middle of the cutoff's travel, high pass above.
    Sweep,
    /// A low pass whose level closes with its cutoff.
    Gate,
}

/// The modes, in the model's order.
const MODES: [Mode; 18] = [
    Mode::Pair(Response::Low, Response::Band),
    Mode::Pair(Response::Low, Response::High),
    Mode::Pair(Response::Low, Response::Notch),
    Mode::Pair(Response::Low, Response::Peak),
    Mode::Pair(Response::Band, Response::Band),
    Mode::Pair(Response::Band, Response::High),
    Mode::Pair(Response::Band, Response::Notch),
    Mode::Pair(Response::High, Response::Notch),
    Mode::Pair(Response::High, Response::Peak),
    Mode::Pair(Response::Notch, Response::Notch),
    Mode::Pair(Response::Peak, Response::Peak),
    Mode::Pair(Response::Peak, Response::Notch),
    Mode::MorphBand,
    Mode::MorphPeak,
    Mode::MorphNotch,
    Mode::MorphBell,
    Mode::Sweep,
    Mode::Gate,
];

/// ⛔ The low-pass gate's level at a cutoff: the cutoff's travel (20 Hz to 20 kHz) doubled and
/// held at one — silent at the bottom, full from the middle up, so an envelope on the cutoff
/// plays the level and the tone together, as a vactrol gate does.
#[must_use]
pub fn gate_level(cutoff: f64) -> f64 {
    let travel = ((cutoff.max(20.0) / 20.0).ln() / 1_000.0_f64.ln()).clamp(0.0, 1.0);
    (2.0 * travel).min(1.0)
}

/// The weights of `low`, `band` (normalised), `high` and the input for a mode at a shape (and,
/// for the sweep, its side).
fn weights(mode: Mode, shape: f64) -> [f64; 4] {
    let p = (shape.clamp(-1.0, 1.0) + 1.0) * 0.5;
    let (a, b) = if p <= 0.5 {
        (1.0 - 2.0 * p, 2.0 * p)
    } else {
        (0.0, 2.0 - 2.0 * p)
    };
    let c = (2.0 * p - 1.0).max(0.0);
    match mode {
        // low·a + band·b + high·c
        Mode::MorphBand => [a, b, c, 0.0],
        // peak = low − high
        Mode::MorphPeak => [a + b, 0.0, c - b, 0.0],
        // notch = low + high
        Mode::MorphNotch => [a + b, 0.0, c + b, 0.0],
        // x + (2p − 1)·band
        Mode::MorphBell => [0.0, 2.0 * p - 1.0, 0.0, 1.0],
        _ => [1.0, 0.0, 0.0, 0.0],
    }
}

/// ⛔ A mode's damping at a resonance. ⚠ A peak is `2/k` high a stage, so a mode with one is
/// held: +12 dB a peak in a pair, +24 dB for the morph's.
fn damping(mode: Mode, resonance: f64) -> f64 {
    let k = math::damping(resonance);
    match mode {
        Mode::Pair(Response::Peak, _) | Mode::Pair(_, Response::Peak) => k.max(0.5),
        Mode::MorphPeak => k.max(0.125),
        _ => k,
    }
}

/// One response of one stage's outputs, `band` un-normalised.
#[inline]
fn pick(response: Response, x: f64, band: f64, low: f64, k: f64) -> f64 {
    match response {
        Response::Low => low,
        Response::Band => k * band,
        Response::Peak => 2.0 * low + k * band - x,
        Response::Notch => x - k * band,
        Response::High => x - k * band - low,
    }
}

/// The same, as a response at `s = j·w`.
fn pick_response(response: Response, w: f64, k: f64) -> Cx {
    let (low, band, high) = stage_response(w, k);
    match response {
        Response::Low => low,
        Response::Band => band.scale(k),
        Response::Peak => low - high,
        Response::Notch => low + high,
        Response::High => high,
    }
}

/// Where the cutoff's travel puts the sweep: `(high, cutoff)`.
fn sweep(cutoff: f64) -> (bool, f64) {
    let travel = ((cutoff.max(20.0) / 20.0).ln() / 1_000.0_f64.ln()).clamp(0.0, 1.0);
    if travel < 0.5 {
        (false, 20.0 * 1_000.0_f64.powf(2.0 * travel))
    } else {
        (true, 20.0 * 1_000.0_f64.powf(2.0 * travel - 1.0))
    }
}

/// ⛔ The pairs, morphs and sweep, for every voice of one unit.
#[derive(Clone, Debug, Default)]
pub struct Dual {
    /// Two stages' `[ic1, ic2]` a channel, per voice.
    states: Vec<[[[f64; 2]; 2]; 2]>,
}

impl Dual {
    /// The mode at an index; past the end, the first.
    fn mode(index: usize) -> Mode {
        MODES.get(index).copied().unwrap_or(MODES[0])
    }

    /// The two cutoffs of a pair at a shape: the first's, the second's.
    fn spread(cutoff: f64, shape: f64) -> (f64, f64) {
        let octaves = 2.0 * shape.clamp(-1.0, 1.0);
        (cutoff * octaves.exp2(), cutoff * (-octaves).exp2())
    }

    /// ⛔ The response, as a complex number.
    #[must_use]
    pub fn response(&self, settings: &FilterSettings, freq: f64) -> Cx {
        let mode = Self::mode(settings.mode);
        let k = damping(mode, settings.resonance);
        let at = |cutoff: f64| {
            let g = math::warp(cutoff, settings.rate);
            math::analog(freq, settings.rate, g)
        };
        let h = match mode {
            Mode::Pair(first, second) => {
                let (upper, lower) = Self::spread(settings.cutoff, settings.shape);
                pick_response(first, at(upper), k) * pick_response(second, at(lower), k)
            }
            Mode::Sweep => {
                let (high, cutoff) = sweep(settings.cutoff);
                let k = math::damping(settings.resonance * 0.8);
                let (low, _, hp) = stage_response(at(cutoff), k);
                if high {
                    hp
                } else {
                    low
                }
            }
            Mode::Gate => stage_response(at(settings.cutoff), k)
                .0
                .scale(gate_level(settings.cutoff)),
            _ => {
                let [wl, wb, wh, wx] = weights(mode, settings.shape);
                let (low, band, high) = stage_response(at(settings.cutoff), k);
                low.scale(wl) + band.scale(wb * k) + high.scale(wh) + Cx::real(wx)
            }
        };
        math::mixed(h, settings.mix)
    }
}

impl FilterModel for Dual {
    fn prepare(&mut self, _rate: f64, voices: usize) {
        self.states = vec![[[[0.0; 2]; 2]; 2]; voices];
    }

    fn reset(&mut self) {
        self.states.fill([[[0.0; 2]; 2]; 2]);
    }

    fn reset_voice(&mut self, voice: usize) {
        if let Some(state) = self.states.get_mut(voice) {
            *state = [[[0.0; 2]; 2]; 2];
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
        let mode = Self::mode(settings.mode);
        let k = damping(mode, settings.resonance);
        let drive = Drive::new(settings.drive, settings.clean);
        let mix = settings.mix.clamp(0.0, 1.0);
        let limit = (4.0 * settings.shape).max(0.0);
        for (channel, lane) in [left, right].into_iter().enumerate() {
            let cutoff = settings.cutoff_of(channel);
            let state = &mut states[channel];
            match mode {
                Mode::Pair(first, second) => {
                    let (upper, lower) = Self::spread(cutoff, settings.shape);
                    let a = Stage::new(math::warp(upper, settings.rate), k);
                    let b = Stage::new(math::warp(lower, settings.rate), k);
                    for sample in lane.iter_mut() {
                        let dry = math::finite(*sample);
                        let x = drive.input(dry);
                        let (band, low) = a.tick(&mut state[0], x);
                        let y = pick(first, x, band, low, k);
                        let (band, low) = b.tick(&mut state[1], y);
                        let wet = pick(second, y, band, low, k);
                        *sample = (wet * drive.pull - dry) * mix + dry;
                    }
                }
                Mode::Gate => {
                    let level = gate_level(cutoff);
                    let stage = Stage::new(math::warp(cutoff, settings.rate), k);
                    for sample in lane.iter_mut() {
                        let dry = math::finite(*sample);
                        let x = drive.input(dry);
                        let (_, low) = stage.tick(&mut state[0], x);
                        *sample = (level * low * drive.pull - dry) * mix + dry;
                    }
                }
                Mode::Sweep => {
                    let (high, cutoff) = sweep(cutoff);
                    let k = math::damping(settings.resonance * 0.8);
                    let stage = Stage::new(math::warp(cutoff, settings.rate), k);
                    for sample in lane.iter_mut() {
                        let dry = math::finite(*sample);
                        let x = drive.input(dry);
                        let (band, low) = stage.tick(&mut state[0], x);
                        let wet = if high { x - k * band - low } else { low };
                        *sample = (wet * drive.pull - dry) * mix + dry;
                    }
                }
                _ => {
                    let [wl, wb, wh, wx] = weights(mode, settings.shape);
                    let stage = Stage::new(math::warp(cutoff, settings.rate), k);
                    for sample in lane.iter_mut() {
                        let dry = math::finite(*sample);
                        let x = drive.input(dry);
                        let (band, low) = stage.tick(&mut state[0], x);
                        let high = x - k * band - low;
                        let wet = wl * low + wb * k * band + wh * high + wx * x;
                        if limit > 0.0 {
                            state[0][0] = soft(limit * state[0][0]) / limit;
                        }
                        *sample = (wet * drive.pull - dry) * mix + dry;
                    }
                }
            }
            for stage in state.iter_mut() {
                *stage = [math::clean(stage[0]), math::clean(stage[1])];
            }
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

    fn at(mode: usize, shape: f64, cutoff: f64, freq: f64) -> f64 {
        Dual::default().response_db(
            &FilterSettings {
                mode,
                cutoff,
                shape,
                ..FilterSettings::default()
            },
            freq,
        )
    }

    #[test]
    fn a_morph_passes_through_its_three_responses() {
        // Low → band → high.
        assert!(at(12, -1.0, 1_000.0, 50.0).abs() < 0.05);
        assert!(at(12, 0.0, 1_000.0, 1_000.0).abs() < 1e-6);
        assert!(at(12, 1.0, 1_000.0, 15_000.0).abs() < 0.1);
        // Notch → flat → bell.
        assert!(at(15, -1.0, 1_000.0, 1_000.0) < -100.0);
        for freq in [100.0, 1_000.0, 9_000.0] {
            assert!(at(15, 0.0, 1_000.0, freq).abs() < 1e-9);
        }
        assert!((at(15, 1.0, 1_000.0, 1_000.0) - 6.02).abs() < 0.01);
    }

    #[test]
    fn a_pair_opened_apart_passes_the_band_between_its_edges() {
        // Low at four times the cutoff, high at a quarter: flat in the middle, falling outside.
        let middle = at(1, 1.0, 1_000.0, 1_000.0);
        assert!(middle.abs() < 0.5, "{middle}");
        assert!(at(1, 1.0, 1_000.0, 60.0) < -12.0);
        assert!(at(1, 1.0, 1_000.0, 18_000.0) < -9.0);
    }

    #[test]
    fn the_sweep_is_low_pass_below_the_middle_and_high_pass_above() {
        let middle = 20.0 * 1_000.0_f64.sqrt();
        assert!(at(16, 0.0, middle * 0.5, 15_000.0) < -6.0);
        assert!(at(16, 0.0, middle * 2.0, 40.0) < -6.0);
        assert!(at(16, 0.0, middle * 2.0, 15_000.0).abs() < 0.5);
    }
}
