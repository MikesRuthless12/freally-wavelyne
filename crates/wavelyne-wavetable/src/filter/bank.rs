//! ⛔ **The banks** — resonant band passes side by side: three vowel filters, a spread of five
//! peaks, a harmonic bank and an inharmonic one.
//!
//! - **Vowel Deep, Vowel Bright, Vowel Small** (`ShapeRole::Vowel`): three formants each,
//!   morphing a → e → i → o → u as the shape goes from −100 % to +100 %. The formant frequencies
//!   are the average adult male, adult female and child measurements Peterson and Barney
//!   published in 1952 (*Control methods used in a study of the vowels*, JASA 24), shifted
//!   together by the cutoff: at 2 kHz (the cutoff's default) they sit where measured; an octave
//!   up, an octave higher. The resonance narrows them.
//! - **Peaks Spread** (`ShapeRole::Spread`): five peaks, from all on the cutoff to an octave
//!   apart.
//! - **Harmonic Bank** (`ShapeRole::Tilt`): eight peaks on the cutoff's harmonics, falling as
//!   `1/n²` at −100 %, `1/n` at 0, level at +100 %.
//! - **Inharmonic Bank** (`ShapeRole::Spread`): eight peaks moving from the harmonics to a free
//!   bar's mode ratios (1, 2.756, 5.404, 8.933, … — Euler–Bernoulli), a struck metal's dissonance.
//!
//! Each peak is a trapezoidal state-variable band pass, unity at its centre; a peak at or past
//! 0.45 of the rate is left out. The response is the sum, exactly.

// ⚠ Each peak is the same index into its frequency, level and stage.
#![allow(clippy::needless_range_loop)]

use super::math::{self, stage_response, Cx, Drive, Stage};
use super::{FilterModel, FilterSettings};

/// The most peaks.
const PEAKS: usize = 8;

/// Where the vowels sit unshifted: the cutoff's default.
pub const VOWEL_PIVOT_HZ: f64 = 2_000.0;

/// The vowels a, e, i, o, u — `[F1, F2, F3]` in hertz — for a deep voice (adult male).
const DEEP: [[f64; 3]; 5] = [
    [730.0, 1_090.0, 2_440.0],
    [530.0, 1_840.0, 2_480.0],
    [270.0, 2_290.0, 3_010.0],
    [570.0, 840.0, 2_410.0],
    [300.0, 870.0, 2_240.0],
];

/// The same for a bright voice (adult female).
const BRIGHT: [[f64; 3]; 5] = [
    [850.0, 1_220.0, 2_810.0],
    [610.0, 2_330.0, 2_990.0],
    [310.0, 2_790.0, 3_310.0],
    [590.0, 920.0, 2_710.0],
    [370.0, 950.0, 2_670.0],
];

/// The same for a small voice (a child).
const SMALL: [[f64; 3]; 5] = [
    [1_030.0, 1_370.0, 3_170.0],
    [690.0, 2_610.0, 3_570.0],
    [370.0, 3_200.0, 3_730.0],
    [680.0, 1_060.0, 3_180.0],
    [430.0, 1_170.0, 3_260.0],
];

/// The formants' levels.
const FORMANT_LEVELS: [f64; 3] = [1.0, 0.7, 0.45];

/// A free bar's mode ratios.
const BAR: [f64; PEAKS] = [1.0, 2.756, 5.404, 8.933, 13.344, 18.638, 24.814, 31.877];

/// What a mode is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// A vowel table.
    Vowel(usize),
    /// Five peaks spread.
    Peaks,
    /// The harmonics.
    Harmonic,
    /// The harmonics moving to a bar's ratios.
    Inharmonic,
}

/// The modes, in the model's order.
const KINDS: [Kind; 6] = [
    Kind::Vowel(0),
    Kind::Vowel(1),
    Kind::Vowel(2),
    Kind::Peaks,
    Kind::Harmonic,
    Kind::Inharmonic,
];

/// One segment's peaks: each one's frequency and level.
#[derive(Clone, Copy, Debug, Default)]
struct Peaks {
    /// Frequencies, in hertz.
    at: [f64; PEAKS],
    /// Levels.
    level: [f64; PEAKS],
    /// How many.
    count: usize,
    /// Their damping.
    k: f64,
}

/// ⛔ The banks, for every voice of one unit.
#[derive(Clone, Debug, Default)]
pub struct Bank {
    /// Each voice's two channels' peaks' `[ic1, ic2]`.
    states: Vec<[[[f64; 2]; PEAKS]; 2]>,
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

/// ⛔ A vowel table's three formants at a shape (−1 = a, +1 = u), in hertz, unshifted.
#[must_use]
pub fn vowel(table: usize, shape: f64) -> [f64; 3] {
    let table = match table {
        1 => &BRIGHT,
        2 => &SMALL,
        _ => &DEEP,
    };
    let position = (bipolar(shape) + 1.0) * 2.0;
    let lower = crate::warp::floor(position).clamp(0.0, 3.0);
    let t = position - lower;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let lower = lower as usize;
    let (a, b) = (table[lower], table[(lower + 1).min(4)]);
    // Between two vowels, in ratio.
    [0, 1, 2].map(|i| a[i] * (b[i] / a[i]).powf(t))
}

impl Bank {
    /// The peaks at a cutoff.
    fn peaks(kind: Kind, cutoff: f64, settings: &FilterSettings) -> Peaks {
        let r = settings.resonance.clamp(0.0, 1.0);
        let shape = bipolar(settings.shape);
        let mut peaks = Peaks::default();
        match kind {
            Kind::Vowel(table) => {
                let shift = cutoff / VOWEL_PIVOT_HZ;
                let formants = vowel(table, shape);
                for i in 0..3 {
                    peaks.at[i] = formants[i] * shift;
                    peaks.level[i] = FORMANT_LEVELS[i];
                }
                peaks.count = 3;
                peaks.k = 0.3 * (1.0 - r) + 0.04 * r;
            }
            Kind::Peaks => {
                let octaves = (shape + 1.0) * 0.5;
                for i in 0..5 {
                    #[allow(clippy::cast_precision_loss)]
                    let step = i as f64 - 2.0;
                    peaks.at[i] = cutoff * (step * octaves).exp2();
                    peaks.level[i] = 0.2;
                }
                peaks.count = 5;
                peaks.k = 0.5 * (1.0 - r) + 0.03 * r;
            }
            Kind::Harmonic | Kind::Inharmonic => {
                let morph = (shape + 1.0) * 0.5;
                for i in 0..PEAKS {
                    #[allow(clippy::cast_precision_loss)]
                    let n = (i + 1) as f64;
                    let ratio = if kind == Kind::Inharmonic {
                        n + (BAR[i] - n) * morph
                    } else {
                        n
                    };
                    peaks.at[i] = cutoff * ratio;
                    peaks.level[i] = if kind == Kind::Harmonic {
                        n.powf(-(1.0 - shape))
                    } else {
                        1.0 / n
                    };
                }
                peaks.count = PEAKS;
                peaks.k = 0.2 * (1.0 - r) + 0.01 * r;
            }
        }
        // ⚠ A peak at or past 0.45 of the rate is left out.
        let top = 0.45 * settings.rate.max(1.0);
        for i in 0..peaks.count {
            if !(peaks.at[i].is_finite() && peaks.at[i] < top) {
                peaks.level[i] = 0.0;
                peaks.at[i] = top;
            }
        }
        peaks
    }

    /// ⛔ The response, as a complex number.
    #[must_use]
    pub fn response(&self, settings: &FilterSettings, freq: f64) -> Cx {
        let peaks = Self::peaks(kind(settings.mode), settings.cutoff, settings);
        let mut h = Cx::default();
        for i in 0..peaks.count {
            let w = math::analog(freq, settings.rate, math::warp(peaks.at[i], settings.rate));
            let band = stage_response(w, peaks.k).1.scale(peaks.k);
            h = h + band.scale(peaks.level[i]);
        }
        math::mixed(h, settings.mix)
    }
}

impl FilterModel for Bank {
    fn prepare(&mut self, _rate: f64, voices: usize) {
        self.states = vec![[[[0.0; 2]; PEAKS]; 2]; voices];
    }

    fn reset(&mut self) {
        self.states.fill([[[0.0; 2]; PEAKS]; 2]);
    }

    fn reset_voice(&mut self, voice: usize) {
        if let Some(state) = self.states.get_mut(voice) {
            *state = [[[0.0; 2]; PEAKS]; 2];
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
        let kind = kind(settings.mode);
        let drive = Drive::new(settings.drive, settings.clean);
        let mix = settings.mix.clamp(0.0, 1.0);
        for (channel, lane) in [left, right].into_iter().enumerate() {
            let peaks = Self::peaks(kind, settings.cutoff_of(channel), settings);
            let mut stages = [Stage::default(); PEAKS];
            for i in 0..peaks.count {
                stages[i] = Stage::new(math::warp(peaks.at[i], settings.rate), peaks.k);
            }
            let state = &mut states[channel];
            for sample in lane.iter_mut() {
                let dry = math::finite(*sample);
                let x = drive.input(dry);
                let mut wet = 0.0;
                for i in 0..peaks.count {
                    let (band, _) = stages[i].tick(&mut state[i], x);
                    wet += peaks.level[i] * peaks.k * band;
                }
                *sample = (wet * drive.pull - dry) * mix + dry;
            }
            for peak in state.iter_mut() {
                *peak = [math::clean(peak[0]), math::clean(peak[1])];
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

    #[test]
    fn a_vowel_peaks_on_its_formants_and_moves_with_the_cutoff() {
        let bank = Bank::default();
        // "a", deep voice, at the pivot: its first formant is a local peak at 730 Hz.
        let set = FilterSettings {
            mode: 0,
            cutoff: VOWEL_PIVOT_HZ,
            resonance: 0.5,
            shape: -1.0,
            ..FilterSettings::default()
        };
        let peak = bank.response_db(&set, 730.0);
        assert!(peak > bank.response_db(&set, 600.0) && peak > bank.response_db(&set, 900.0));
        // An octave up, the same formant an octave higher.
        let up = FilterSettings {
            cutoff: 2.0 * VOWEL_PIVOT_HZ,
            ..set
        };
        let peak = bank.response_db(&up, 1_460.0);
        assert!(peak > bank.response_db(&up, 1_200.0) && peak > bank.response_db(&up, 1_800.0));
        // The morph's ends are the table's vowels.
        assert_eq!(vowel(0, -1.0), DEEP[0]);
        assert!((vowel(0, 1.0)[1] - DEEP[4][1]).abs() < 1e-9);
    }

    #[test]
    fn the_harmonic_bank_peaks_on_the_harmonics() {
        let bank = Bank::default();
        let set = FilterSettings {
            mode: 4,
            cutoff: 220.0,
            resonance: 0.8,
            shape: 0.0,
            ..FilterSettings::default()
        };
        for n in 1..=8 {
            let on = bank.response_db(&set, 220.0 * f64::from(n));
            let off = bank.response_db(&set, 220.0 * (f64::from(n) + 0.5));
            assert!(on > off + 3.0, "{n}: {on} {off}");
        }
    }
}
