//! ⛔ **The combs and the flangers** — one tuned delay a channel, its cutoff the pitch it rings
//! at, its resonance the feedback.
//!
//! - **Comb Plus** and **Comb Minus**: every harmonic of the cutoff, or (fed back inverted) only
//!   the odd ones.
//! - **Low, High and Band Damp**: a low pass, a high pass, or both inside the loop
//!   (`ShapeRole::Damping`: where they sit against the pitch).
//! - **Flanger Low, High, Band**: the delayed signal added to the dry (notches between the
//!   peaks), with the same filters in its loop.
//! - **Comb Bank** (`ShapeRole::Spread`): four taps of one line, from all on the pitch to 1, 1½, 2
//!   and 2½ times it.
//! - **Comb Soft, Hard, Fold, Crush** (`ShapeRole::Saturation`): a saturator inside the loop.
//! - **Comb Resonant** (`ShapeRole::Damping`): a damped loop — its low pass two octaves over the
//!   pitch at zero shape — that sustains on its fundamental from about 95 % resonance: a plucked
//!   string's loop, tuned.
//!
//! ⛔ **In tune.** The loop's delay is shortened by the damping filters' own phase delay at the
//! pitch, so a comb rings on its cutoff whatever its damping; the fractional delay is read by a
//! four-point Lagrange interpolator. ⚠ The lines are `f32` (a fifth of a second at 192 kHz, two a
//! voice) and are cleared only where a voice has used them.

use super::math::{self, lagrange, Curve, Cx, Drive, OnePole};
use super::{FilterModel, FilterSettings};

/// The lowest pitch a comb is tuned to.
pub const LOWEST_HZ: f64 = 20.0;

/// What a mode is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// Every harmonic.
    Plus,
    /// Odd harmonics.
    Minus,
    /// A low pass in the loop.
    LowDamp,
    /// A high pass in the loop.
    HighDamp,
    /// Both.
    BandDamp,
    /// A flanger, low pass in its loop.
    FlangerLow,
    /// A flanger, high pass in its loop.
    FlangerHigh,
    /// A flanger, both.
    FlangerBand,
    /// Four taps.
    Bank,
    /// A soft clip in the loop.
    Soft,
    /// A hard clip in the loop.
    Hard,
    /// A fold in the loop.
    Fold,
    /// A crush in the loop.
    Crush,
    /// A damped, saturated loop that sustains.
    Resonant,
}

/// The modes, in the model's order.
const KINDS: [Kind; 14] = [
    Kind::Plus,
    Kind::Minus,
    Kind::LowDamp,
    Kind::HighDamp,
    Kind::BandDamp,
    Kind::FlangerLow,
    Kind::FlangerHigh,
    Kind::FlangerBand,
    Kind::Bank,
    Kind::Soft,
    Kind::Hard,
    Kind::Fold,
    Kind::Crush,
    Kind::Resonant,
];

impl Kind {
    /// The loop's low pass and high pass, if any.
    const fn filters(self) -> (bool, bool) {
        match self {
            Self::LowDamp | Self::FlangerLow => (true, false),
            Self::HighDamp | Self::FlangerHigh => (false, true),
            // ⚠ The resonant comb's loop gain passes one: a high pass keeps its DC from latching.
            Self::BandDamp | Self::FlangerBand | Self::Resonant => (true, true),
            _ => (false, false),
        }
    }

    /// Whether the dry is added to the delayed signal (a flanger).
    const fn flanges(self) -> bool {
        matches!(
            self,
            Self::FlangerLow | Self::FlangerHigh | Self::FlangerBand
        )
    }

    /// The saturator in the loop, if any.
    const fn curve(self) -> Option<Curve> {
        match self {
            Self::Soft | Self::Resonant => Some(Curve::Soft),
            Self::Hard => Some(Curve::Hard),
            Self::Fold => Some(Curve::Fold),
            Self::Crush => Some(Curve::Steps),
            _ => None,
        }
    }
}

/// One channel's settings for one segment.
#[derive(Clone, Copy, Debug)]
struct Tuned {
    /// The taps' delays, in samples (one unless a bank).
    delays: [f64; 4],
    /// How many taps.
    taps: usize,
    /// The feedback.
    g: f64,
    /// The loop's low pass.
    low: Option<(OnePole, f64)>,
    /// The loop's high pass.
    high: Option<(OnePole, f64)>,
    /// The output's level.
    norm: f64,
    /// The saturator's hardness and steps.
    h: f64,
    /// Steps, for the crush.
    steps: f64,
}

/// One voice's small state: the loop filters' integrators, a channel each.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Small {
    /// The low pass's state.
    low: [f64; 2],
    /// The high pass's state.
    high: [f64; 2],
}

/// ⛔ The combs, for every voice of one unit.
#[derive(Clone, Debug, Default)]
pub struct Comb {
    /// Every voice's two lines, end to end.
    lines: Vec<f32>,
    /// One line's length, a power of two.
    length: usize,
    /// Where each voice writes next.
    positions: Vec<usize>,
    /// Each voice's filters.
    small: Vec<Small>,
    /// Whether a voice has written since it was last cleared.
    dirty: Vec<bool>,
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

/// The loop's filters' phase at `freq`, in radians (`low`, `high` cutoffs, if any).
fn loop_phase(freq: f64, rate: f64, low: Option<f64>, high: Option<f64>) -> f64 {
    let mut phase = 0.0;
    if let Some(cutoff) = low {
        let w = math::analog(freq, rate, math::warp(cutoff, rate));
        phase -= w.atan();
    }
    if let Some(cutoff) = high {
        let w = math::analog(freq, rate, math::warp(cutoff, rate));
        phase += (1.0 / w.max(1e-12)).atan();
    }
    phase
}

impl Comb {
    /// ⛔ A channel's loop at a pitch.
    fn tune(&self, kind: Kind, pitch: f64, settings: &FilterSettings) -> Tuned {
        let rate = settings.rate.max(1.0);
        let pitch = if pitch.is_finite() {
            pitch.clamp(LOWEST_HZ, 0.45 * rate)
        } else {
            1_000.0
        };
        let r = settings.resonance.clamp(0.0, 1.0);
        let shape = bipolar(settings.shape);
        let g = match kind {
            Kind::Minus => -(0.3 + 0.69 * r),
            Kind::FlangerLow | Kind::FlangerHigh | Kind::FlangerBand => 0.95 * r,
            Kind::Resonant => 0.6 + 0.48 * r,
            _ => 0.3 + 0.69 * r,
        };
        let (has_low, has_high) = kind.filters();
        let low_at = has_low.then(|| {
            let octaves = if kind == Kind::Resonant {
                2.0 + 3.0 * shape
            } else {
                3.0 + 3.0 * shape
            };
            (pitch * octaves.exp2()).min(0.45 * rate)
        });
        let high_at = has_high.then(|| {
            if kind == Kind::Resonant {
                // Three octaves under the pitch: DC out, the fundamental untouched.
                pitch * 0.125
            } else {
                pitch * (-1.0 - 2.0 * shape).exp2()
            }
        });
        // The nominal loop, then shortened by the filters' phase delay at the pitch.
        let period = if kind == Kind::Minus {
            rate / (2.0 * pitch)
        } else {
            rate / pitch
        };
        let omega = core::f64::consts::TAU * pitch / rate;
        let delay = period + loop_phase(pitch, rate, low_at, high_at) / omega;
        let longest = self.length.saturating_sub(8).max(4) as f64;
        let delay = delay.clamp(2.0, longest);
        let mut delays = [delay; 4];
        let taps = if kind == Kind::Bank {
            let spread = (shape + 1.0) * 0.5;
            for (i, tap) in delays.iter_mut().enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let ratio = 1.0 + spread * 0.5 * i as f64;
                *tap = (delay / ratio).clamp(2.0, longest);
            }
            4
        } else {
            1
        };
        let norm = if kind.flanges() {
            1.0
        } else {
            let floor = if kind == Kind::Resonant { 0.25 } else { 0.0 };
            (1.0 - g.abs()).max(floor)
        };
        let h = match kind {
            Kind::Resonant => 0.5,
            _ => (3.0 * shape).exp2(),
        };
        Tuned {
            delays,
            taps,
            g,
            low: low_at.map(|at| (OnePole::new(math::warp(at, rate)), at)),
            high: high_at.map(|at| (OnePole::new(math::warp(at, rate)), at)),
            norm,
            h,
            steps: (5.0 - 3.0 * shape).exp2(),
        }
    }

    /// ⛔ The small-signal response, as a complex number.
    #[must_use]
    pub fn response(&self, settings: &FilterSettings, freq: f64) -> Cx {
        let kind = kind(settings.mode);
        // ⚠ Drawn for a line long enough at this rate, whatever this instance was prepared for.
        let sized = Self {
            length: line_length(settings.rate),
            ..Self::default()
        };
        let tuned = sized.tune(kind, settings.cutoff, settings);
        let rate = settings.rate.max(1.0);
        let omega = core::f64::consts::TAU * freq.clamp(0.0, 0.5 * rate) / rate;
        let read = |delay: f64| {
            let whole = crate::warp::floor(delay);
            let weights = lagrange(delay - whole);
            let mut sum = Cx::default();
            for (i, weight) in weights.iter().enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let at = whole - 1.0 + i as f64;
                sum = sum + Cx::delay(omega * at).scale(*weight);
            }
            sum
        };
        let mut taps = Cx::default();
        for delay in tuned.delays.iter().take(tuned.taps) {
            taps = taps + read(*delay);
        }
        #[allow(clippy::cast_precision_loss)]
        let taps = taps.scale(1.0 / tuned.taps as f64);
        let mut filter = Cx::real(1.0);
        if let Some((_, at)) = tuned.low {
            filter =
                filter * math::one_pole_response(math::analog(freq, rate, math::warp(at, rate)));
        }
        if let Some((_, at)) = tuned.high {
            let low = math::one_pole_response(math::analog(freq, rate, math::warp(at, rate)));
            filter = filter * (Cx::real(1.0) - low);
        }
        let w = (Cx::real(1.0) - (filter * taps).scale(tuned.g)).recip();
        let h = if kind.flanges() {
            (Cx::real(1.0) + taps * w).scale(0.5)
        } else {
            w.scale(tuned.norm)
        };
        math::mixed(h, settings.mix)
    }
}

/// A line long enough for the lowest pitch at `rate`, a power of two.
fn line_length(rate: f64) -> usize {
    let rate = if rate.is_finite() && rate > 1.0 {
        rate
    } else {
        48_000.0
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let samples = (rate / LOWEST_HZ).ceil() as usize + 16;
    samples.next_power_of_two()
}

impl FilterModel for Comb {
    fn prepare(&mut self, rate: f64, voices: usize) {
        self.length = line_length(rate);
        self.lines = vec![0.0; voices * 2 * self.length];
        self.positions = vec![0; voices];
        self.small = vec![Small::default(); voices];
        self.dirty = vec![false; voices];
    }

    fn reset(&mut self) {
        for voice in 0..self.dirty.len() {
            self.reset_voice(voice);
        }
    }

    fn reset_voice(&mut self, voice: usize) {
        if let Some(small) = self.small.get_mut(voice) {
            *small = Small::default();
        }
        if self.dirty.get(voice).copied().unwrap_or(false) {
            let start = voice * 2 * self.length;
            if let Some(lines) = self.lines.get_mut(start..start + 2 * self.length) {
                lines.fill(0.0);
            }
            self.dirty[voice] = false;
        }
    }

    fn process(
        &mut self,
        voice: usize,
        settings: &FilterSettings,
        left: &mut [f64],
        right: &mut [f64],
    ) {
        if voice >= self.positions.len() || self.length == 0 {
            return;
        }
        let kind = kind(settings.mode);
        let drive = Drive::new(settings.drive, settings.clean);
        let mix = settings.mix.clamp(0.0, 1.0);
        let mask = self.length - 1;
        let start = self.positions[voice];
        let curve = kind.curve();
        let frames = left.len().min(right.len());
        for (channel, lane) in [left, right].into_iter().enumerate() {
            let tuned = self.tune(kind, settings.cutoff_of(channel), settings);
            let base = (voice * 2 + channel) * self.length;
            let Some(line) = self.lines.get_mut(base..base + self.length) else {
                continue;
            };
            let small = &mut self.small[voice];
            // The taps' whole parts and weights, once a segment.
            let mut wholes = [0_usize; 4];
            let mut weights = [[0.0; 4]; 4];
            for tap in 0..tuned.taps {
                let whole = crate::warp::floor(tuned.delays[tap]);
                weights[tap] = lagrange(tuned.delays[tap] - whole);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                {
                    wholes[tap] = whole as usize;
                }
            }
            #[allow(clippy::cast_precision_loss)]
            let share = 1.0 / tuned.taps as f64;
            for (i, sample) in lane.iter_mut().enumerate() {
                let now = start + i;
                let dry = math::finite(*sample);
                let x = drive.input(dry);
                let mut delayed = 0.0;
                for tap in 0..tuned.taps {
                    let back = now.wrapping_sub(wholes[tap] - 1);
                    let w = &weights[tap];
                    delayed += w[0] * f64::from(line[back & mask])
                        + w[1] * f64::from(line[back.wrapping_sub(1) & mask])
                        + w[2] * f64::from(line[back.wrapping_sub(2) & mask])
                        + w[3] * f64::from(line[back.wrapping_sub(3) & mask]);
                }
                if tuned.taps > 1 {
                    delayed *= share;
                }
                let mut fed = delayed;
                if let Some((low, _)) = tuned.low {
                    fed = low.low(&mut small.low[channel], fed);
                }
                if let Some((high, _)) = tuned.high {
                    fed -= high.low(&mut small.high[channel], fed);
                }
                let fed = match curve {
                    Some(curve) => curve.apply(tuned.g * fed, tuned.h, tuned.steps),
                    None => tuned.g * fed,
                };
                let written = x + fed;
                let written = if written.abs() < 1e-15 || !written.is_finite() {
                    0.0
                } else {
                    written
                };
                #[allow(clippy::cast_possible_truncation)]
                {
                    line[now & mask] = written as f32;
                }
                let wet = if kind.flanges() {
                    0.5 * (x + delayed)
                } else {
                    written * tuned.norm
                };
                *sample = (wet * drive.pull - dry) * mix + dry;
            }
            small.low[channel] = math::clean(small.low[channel]);
            small.high[channel] = math::clean(small.high[channel]);
        }
        self.positions[voice] = (start + frames) & mask;
        self.dirty[voice] = true;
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

    fn settings(mode: usize, cutoff: f64, resonance: f64, shape: f64) -> FilterSettings {
        FilterSettings {
            mode,
            cutoff,
            resonance,
            shape,
            ..FilterSettings::default()
        }
    }

    #[test]
    fn a_comb_peaks_on_its_harmonics_and_the_minus_on_the_odd_ones() {
        let comb = Comb::default();
        let plus = settings(0, 200.0, 0.8, 0.0);
        for harmonic in 1..6 {
            let peak = comb.response_db(&plus, 200.0 * f64::from(harmonic));
            let between = comb.response_db(&plus, 200.0 * (f64::from(harmonic) + 0.5));
            assert!(
                peak.abs() < 0.2 && between < -10.0,
                "{harmonic}: {peak} {between}"
            );
        }
        let minus = settings(1, 200.0, 0.8, 0.0);
        assert!(comb.response_db(&minus, 200.0).abs() < 0.2);
        assert!(comb.response_db(&minus, 400.0) < -10.0);
        assert!(comb.response_db(&minus, 600.0).abs() < 0.2);
    }

    #[test]
    fn a_damped_comb_still_rings_on_its_pitch() {
        // ⚠ Damped moderately: damped all the way to the pitch (−100 %) its peaks lean flat by
        // the low pass's own slope, though its loop's phase still closes on the pitch.
        let comb = Comb::default();
        for (mode, shape) in [(2, 0.0), (3, 0.0), (4, 0.5), (13, 0.0)] {
            let set = settings(mode, 220.0, 0.9, shape);
            // The loop's own peak sits on the pitch: higher there than a few cents either side.
            let on = comb.response_db(&set, 220.0);
            let sharp = comb.response_db(&set, 220.0 * 1.003);
            let flat = comb.response_db(&set, 220.0 / 1.003);
            assert!(on > sharp && on > flat, "mode {mode}: {flat} {on} {sharp}");
        }
    }
}
