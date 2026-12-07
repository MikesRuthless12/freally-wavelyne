//! ⛔ **The tape machine's noise-reduction compander** (TASK-641) — an encoder
//! before the tape and a decoder after it, five types of our own, chosen apart
//! so a mismatched pair is the creative tool the references offer (an encoder
//! alone is an airy treble lift; a decoder alone a dull, pumping one).
//!
//! ▶ **How a compander hides hiss.** The encoder lifts the quiet parts before
//! the tape; the decoder takes them back down after it — and takes the tape's
//! hiss down with them. Loud parts pass both untouched, so nothing is heard but
//! the noise going away.
//!
//! ## The types, described by what they do
//!
//! - **Four Band** — four bands (below 80 Hz, 80 Hz–3 kHz, above 3 kHz, above
//!   9 kHz), each a side path that adds up to 10 dB (15 dB in the top band) to
//!   a quiet band and nothing to a loud one.
//! - **Treble Bands** — the same, with only its two treble bands.
//! - **Sliding Band** — one treble side path whose corner slides up as the
//!   treble gets louder (a blend of two fixed high-passes, by level).
//! - **Wide Studio** / **Wide Home** — broadband 2:1 in, 1:2 out, around a
//!   treble emphasis; studio and home media differ in their emphasis and how
//!   fast the level detector moves.
//!
//! ⛔ **The band types decode exactly.** The decoder is the encoder's feedback
//! form, solved per sample: its side paths listen to its OWN output, which is
//! what the encoder heard, so `decode(encode(x)) = x` to rounding. The wide
//! types are complementary as their hardware is — through a level detector,
//! close but not exact.

use super::tape_machine::{Shelf, ShelfState};
use crate::filter::{flush_denormal, Band, Svf};

/// ⛔ **A noise-reduction type**, in the Encoder selector's order after Off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum NoiseReduction {
    /// No compander.
    #[default]
    Off,
    /// Four bands.
    FourBand,
    /// The four-band type's two treble bands only.
    TrebleBands,
    /// One sliding treble band.
    SlidingBand,
    /// Broadband 2:1, studio emphasis.
    WideStudio,
    /// Broadband 2:1, home-media emphasis.
    WideHome,
}

impl NoiseReduction {
    /// Every type, in the Encoder selector's order.
    pub(crate) const ALL: [Self; 6] = [
        Self::Off,
        Self::FourBand,
        Self::TrebleBands,
        Self::SlidingBand,
        Self::WideStudio,
        Self::WideHome,
    ];
}

/// ⛔ **Where a band side path's lift halves**: a band at −40 dBFS gets half
/// its most, one far above gets nothing.
const BAND_THRESHOLD: f64 = 0.01;

/// The band side paths' detector times, in seconds.
const BAND_ATTACK_S: f64 = 0.002;
/// See [`BAND_ATTACK_S`].
const BAND_RELEASE_S: f64 = 0.060;

/// How loud the treble gets before the sliding band has slid half way.
const SLIDE_THRESHOLD: f64 = 0.05;

/// ⛔ **The wide types' reference level**: an RMS of −20 dBFS passes at unity.
const WIDE_REFERENCE: f64 = 0.1;

/// The most the wide types lift or cut, as an amplitude (±30 dB).
const WIDE_LIMIT: f64 = 31.622_776_601_683_793;

/// The four bands: `(shape, frequency, Q, most lift in dB)`.
const FOUR_BANDS: [(Shape4, f64, f64, f64); 4] = [
    (Shape4::Low, 80.0, core::f64::consts::FRAC_1_SQRT_2, 10.0),
    (Shape4::Band, 490.0, 0.168, 10.0),
    (
        Shape4::High,
        3_000.0,
        core::f64::consts::FRAC_1_SQRT_2,
        10.0,
    ),
    (
        Shape4::High,
        9_000.0,
        core::f64::consts::FRAC_1_SQRT_2,
        15.0,
    ),
];

/// The sliding band's two corners, in hertz.
const SLIDE_CORNERS: [f64; 2] = [1_500.0, 6_000.0];

/// The sliding band's most lift, in decibels.
const SLIDE_LIFT_DB: f64 = 10.0;

/// The shapes the band types are made of.
#[derive(Clone, Copy, Debug)]
enum Shape4 {
    /// Below.
    Low,
    /// Between, unity at the centre.
    Band,
    /// Above.
    High,
}

/// ⛔ **One side of a compander** — an encoder or a decoder, one channel.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Compander {
    /// Which type it is running.
    kind: NoiseReduction,
    /// The rate its filters are designed for.
    sample_rate: f64,
    /// The band filters (four bands; or the sliding band's two corners).
    bands: [Svf; 4],
    /// Each band filter's gain from its input to its output this instant —
    /// what the decoder's per-sample solve needs.
    unit: [f64; 4],
    /// Each band's most side-path gain.
    most: [f64; 4],
    /// Each band's level detector.
    envelopes: [f64; 4],
    /// Each band's side-path gain, as of the last sample.
    gains: [f64; 4],
    /// Which bands are in.
    active: [bool; 4],
    /// The detector's attack and release, per sample.
    attack: f64,
    /// See [`Self::attack`].
    release: f64,
    /// The wide types' emphasis, its inverse and the detector's weighting.
    emphasis: Shelf,
    /// See [`Self::emphasis`].
    de_emphasis: Shelf,
    /// See [`Self::emphasis`].
    weighting: Shelf,
    /// Their memories.
    emphasis_state: ShelfState,
    /// See [`Self::emphasis_state`].
    de_emphasis_state: ShelfState,
    /// See [`Self::emphasis_state`].
    weighting_state: ShelfState,
    /// The wide types' mean square.
    power: f64,
    /// Its pole.
    power_pole: f64,
}

impl Compander {
    /// An encoder or decoder at `sample_rate`, off.
    pub(crate) fn new(sample_rate: f64) -> Self {
        let mut compander = Self {
            kind: NoiseReduction::Off,
            sample_rate,
            bands: [Svf::default(); 4],
            unit: [0.0; 4],
            most: [0.0; 4],
            envelopes: [0.0; 4],
            gains: [0.0; 4],
            active: [false; 4],
            attack: 1.0 - crate::filter::time_coefficient(BAND_ATTACK_S, sample_rate),
            release: 1.0 - crate::filter::time_coefficient(BAND_RELEASE_S, sample_rate),
            emphasis: Shelf::default(),
            de_emphasis: Shelf::default(),
            weighting: Shelf::default(),
            emphasis_state: ShelfState::default(),
            de_emphasis_state: ShelfState::default(),
            weighting_state: ShelfState::default(),
            power: 0.0,
            power_pole: 0.0,
        };
        compander.design(NoiseReduction::Off);
        compander
    }

    /// ⛔ **Run `kind` from now on.** ⚠ Allocates nothing; a new type starts
    /// from an empty state, since the last one's envelopes mean nothing to it.
    pub(crate) fn set_kind(&mut self, kind: NoiseReduction) {
        if kind != self.kind {
            self.design(kind);
            self.reset();
        }
    }

    /// Design every filter for `kind`.
    fn design(&mut self, kind: NoiseReduction) {
        let rate = self.sample_rate;
        self.kind = kind;
        self.active = [false; 4];
        let lift = |db: f64| 10.0_f64.powf(db / 20.0) - 1.0;
        match kind {
            NoiseReduction::Off => {}
            NoiseReduction::FourBand | NoiseReduction::TrebleBands => {
                for (index, (shape, freq, q, most_db)) in FOUR_BANDS.iter().enumerate() {
                    let band = match shape {
                        Shape4::Low => Band::low_pass(*freq, *q).coefficients(rate),
                        Shape4::Band => Band::band_pass(*freq, *q)
                            .coefficients(rate)
                            .normalised_band_pass(*q),
                        Shape4::High => Band::high_pass(*freq, *q).coefficients(rate),
                    };
                    self.bands[index].set_coefficients(band);
                    self.most[index] = lift(*most_db);
                    self.active[index] = kind == NoiseReduction::FourBand || index >= 2;
                }
            }
            NoiseReduction::SlidingBand => {
                for (index, freq) in SLIDE_CORNERS.iter().enumerate() {
                    let band =
                        Band::high_pass(*freq, core::f64::consts::FRAC_1_SQRT_2).coefficients(rate);
                    self.bands[index].set_coefficients(band);
                }
                self.most[0] = lift(SLIDE_LIFT_DB);
                self.active[0] = true;
            }
            NoiseReduction::WideStudio | NoiseReduction::WideHome => {
                let (from, to, weight_from, weight_to, seconds) =
                    if kind == NoiseReduction::WideStudio {
                        (1_600.0, 6_400.0, 1_600.0, 6_400.0, 0.020)
                    } else {
                        (2_500.0, 8_000.0, 1_000.0, 4_000.0, 0.040)
                    };
                self.emphasis = Shelf::treble(from, to, rate);
                self.de_emphasis = Shelf::treble(to, from, rate);
                self.weighting = Shelf::treble(weight_from, weight_to, rate);
                self.power_pole = crate::filter::time_coefficient(seconds, rate);
            }
        }
        for (unit, band) in self.unit.iter_mut().zip(&self.bands) {
            // ⚠ The SVF is linear in its input with its state fixed, so its
            // gain this instant is what a silent one answers to a unit step.
            let mut fresh = Svf::default();
            fresh.set_coefficients(band.coefficients());
            *unit = fresh.process(1.0);
        }
    }

    /// Empty it.
    pub(crate) fn reset(&mut self) {
        for band in &mut self.bands {
            band.reset();
        }
        self.envelopes = [0.0; 4];
        self.gains = self.most;
        self.emphasis_state.reset();
        self.de_emphasis_state.reset();
        self.weighting_state.reset();
        self.power = 0.0;
    }

    /// A band side path's gain at `envelope`: its most at silence, nothing
    /// when loud.
    fn side_gain(most: f64, envelope: f64) -> f64 {
        most / (1.0 + envelope / BAND_THRESHOLD)
    }

    /// Follow `level` with band `index`'s detector, and update its gain.
    fn listen(&mut self, index: usize, level: f64) {
        let envelope = &mut self.envelopes[index];
        let coefficient = if level > *envelope {
            self.attack
        } else {
            self.release
        };
        *envelope = flush_denormal(coefficient.mul_add(level - *envelope, *envelope));
        self.gains[index] = Self::side_gain(self.most[index], *envelope);
    }

    /// The sliding band's blend between its corners, by its envelope.
    fn slide(&self) -> f64 {
        self.envelopes[0] / (self.envelopes[0] + SLIDE_THRESHOLD)
    }

    /// The wide types' gain at the mean square they hold, as an encoder
    /// (`power` −¼: 2:1 in level) or a decoder (`power` +½: 1:2).
    fn wide_gain(&self, decode: bool) -> f64 {
        let ratio = self.power / (WIDE_REFERENCE * WIDE_REFERENCE);
        if decode {
            ratio.sqrt().clamp(1.0 / WIDE_LIMIT, WIDE_LIMIT)
        } else if ratio <= 0.0 {
            WIDE_LIMIT
        } else {
            ratio.powf(-0.25).clamp(1.0 / WIDE_LIMIT, WIDE_LIMIT)
        }
    }

    /// Take the wide types' detector one sample on.
    fn measure(&mut self, signal: f64) {
        let weighted = self.weighting_state.process(&self.weighting, signal);
        self.power = flush_denormal(
            self.power_pole
                .mul_add(self.power - weighted * weighted, weighted * weighted),
        );
    }

    /// ⛔ **One sample encoded**, blended `mix` (`0.0 ..= 1.0`) against what came in.
    pub(crate) fn encode(&mut self, input: f64, mix: f64) -> f64 {
        let encoded = match self.kind {
            NoiseReduction::Off => return input,
            NoiseReduction::FourBand | NoiseReduction::TrebleBands => {
                let mut out = input;
                for index in 0..4 {
                    if self.active[index] {
                        let band = self.bands[index].process(input);
                        out = self.gains[index].mul_add(band, out);
                        self.listen(index, band.abs());
                    }
                }
                out
            }
            NoiseReduction::SlidingBand => {
                let slide = self.slide();
                let low = self.bands[0].process(input);
                let high = self.bands[1].process(input);
                let band = slide.mul_add(high - low, low);
                let out = self.gains[0].mul_add(band, input);
                self.listen(0, band.abs());
                out
            }
            NoiseReduction::WideStudio | NoiseReduction::WideHome => {
                let gain = self.wide_gain(false);
                let emphasised = self.emphasis_state.process(&self.emphasis, input);
                self.measure(emphasised);
                emphasised * gain
            }
        };
        mix.mul_add(encoded - input, input)
    }

    /// ⛔ **One sample decoded**, blended `mix` against what came in.
    ///
    /// ⛔ The band types solve `y = x − Σ gᵦ·bandᵦ(y)` for `y` this sample: each
    /// band filter's output is `unitᵦ·y + restᵦ`, where `restᵦ` is what its
    /// state alone would answer — so `y = (x − Σ gᵦ·restᵦ) / (1 + Σ gᵦ·unitᵦ)`.
    pub(crate) fn decode(&mut self, input: f64, mix: f64) -> f64 {
        let decoded = match self.kind {
            NoiseReduction::Off => return input,
            NoiseReduction::FourBand | NoiseReduction::TrebleBands => {
                let (mut rest, mut unit) = (0.0, 0.0);
                for index in 0..4 {
                    if self.active[index] {
                        let mut probe = self.bands[index];
                        rest = self.gains[index].mul_add(probe.process(0.0), rest);
                        unit = self.gains[index].mul_add(self.unit[index], unit);
                    }
                }
                let out = (input - rest) / (1.0 + unit);
                for index in 0..4 {
                    if self.active[index] {
                        let band = self.bands[index].process(out);
                        self.listen(index, band.abs());
                    }
                }
                out
            }
            NoiseReduction::SlidingBand => {
                let slide = self.slide();
                let (mut low_probe, mut high_probe) = (self.bands[0], self.bands[1]);
                let (low_rest, high_rest) = (low_probe.process(0.0), high_probe.process(0.0));
                let rest = slide.mul_add(high_rest - low_rest, low_rest);
                let unit = slide.mul_add(self.unit[1] - self.unit[0], self.unit[0]);
                let out = self.gains[0].mul_add(-rest, input) / self.gains[0].mul_add(unit, 1.0);
                let low = self.bands[0].process(out);
                let high = self.bands[1].process(out);
                self.listen(0, slide.mul_add(high - low, low).abs());
                out
            }
            NoiseReduction::WideStudio | NoiseReduction::WideHome => {
                let gain = self.wide_gain(true);
                self.measure(input);
                self.de_emphasis_state
                    .process(&self.de_emphasis, input * gain)
            }
        };
        mix.mul_add(decoded - input, input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{magnitude_at, sine, GATE_RATE};

    /// A test signal that is loud, then quiet, with treble in it.
    fn programme(frames: usize) -> Vec<f64> {
        (0..frames)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let t = n as f64 / GATE_RATE;
                let level = if n < frames / 2 { 0.5 } else { 0.003 };
                level
                    * (0.6 * (core::f64::consts::TAU * 220.0 * t).sin()
                        + 0.4 * (core::f64::consts::TAU * 5_300.0 * t).sin())
            })
            .collect()
    }

    #[test]
    fn a_band_type_decodes_exactly_what_it_encoded() {
        // ⛔⛔ **The decoder is the encoder's exact inverse**, quiet and loud —
        // which is the whole promise: a matched pair is transparent.
        for kind in [
            NoiseReduction::FourBand,
            NoiseReduction::TrebleBands,
            NoiseReduction::SlidingBand,
        ] {
            let mut encoder = Compander::new(GATE_RATE);
            let mut decoder = Compander::new(GATE_RATE);
            encoder.set_kind(kind);
            decoder.set_kind(kind);
            let mut worst = 0.0_f64;
            for sample in programme(48_000) {
                let back = decoder.decode(encoder.encode(sample, 1.0), 1.0);
                worst = worst.max((back - sample).abs());
            }
            assert!(worst < 1e-9, "{kind:?} came back {worst:e} out");
        }
    }

    #[test]
    fn a_wide_type_decodes_close_to_what_it_encoded() {
        // ⚠ Through a level detector, as its hardware does: close, not exact.
        for kind in [NoiseReduction::WideStudio, NoiseReduction::WideHome] {
            let mut encoder = Compander::new(GATE_RATE);
            let mut decoder = Compander::new(GATE_RATE);
            encoder.set_kind(kind);
            decoder.set_kind(kind);
            let input = sine(1_000.0, 0.05, 48_000, GATE_RATE);
            let output: Vec<f64> = input
                .iter()
                .map(|x| decoder.decode(encoder.encode(*x, 1.0), 1.0))
                .collect();
            let level = magnitude_at(&output[24_000..], 1_000.0, GATE_RATE) / 0.05;
            assert!(
                (20.0 * level.log10()).abs() < 0.5,
                "{kind:?} came back {:.2} dB out",
                20.0 * level.log10()
            );
        }
    }

    #[test]
    fn the_encoder_lifts_the_quiet_and_leaves_the_loud() {
        // ⛔ What hides the hiss: a quiet treble tone comes out of a Four Band
        // encoder several decibels up, a loud one barely moved — 2:1 in level
        // for a wide type, around its −20 dBFS reference.
        let through = |kind: NoiseReduction, level: f64, freq: f64| {
            let mut encoder = Compander::new(GATE_RATE);
            encoder.set_kind(kind);
            let input = sine(freq, level, 48_000, GATE_RATE);
            let output: Vec<f64> = input.iter().map(|x| encoder.encode(*x, 1.0)).collect();
            20.0 * (magnitude_at(&output[24_000..], freq, GATE_RATE) / level).log10()
        };
        let quiet = through(NoiseReduction::FourBand, 0.001, 5_000.0);
        let loud = through(NoiseReduction::FourBand, 0.7, 5_000.0);
        assert!(quiet > 6.0, "a quiet treble tone came up {quiet:.2} dB");
        assert!(loud < 1.0, "a loud one came up {loud:.2} dB");
        // 2:1 around the reference: 40 dB below it comes up 20.
        let low = through(NoiseReduction::WideStudio, 0.001 * 2.0_f64.sqrt(), 200.0);
        assert!(
            (low - 20.0).abs() < 2.0,
            "the wide type lifted −60 dB by {low:.2}"
        );
        // ⚠ Silence stays silence.
        let mut encoder = Compander::new(GATE_RATE);
        encoder.set_kind(NoiseReduction::WideHome);
        for _ in 0..1_000 {
            assert_eq!(encoder.encode(0.0, 1.0), 0.0);
        }
    }

    #[test]
    fn off_and_no_mix_pass_what_they_are_given() {
        let mut compander = Compander::new(GATE_RATE);
        assert_eq!(compander.encode(0.3, 1.0), 0.3);
        assert_eq!(compander.decode(0.3, 1.0), 0.3);
        compander.set_kind(NoiseReduction::FourBand);
        assert_eq!(compander.kind, NoiseReduction::FourBand);
        assert!((compander.encode(0.3, 0.0) - 0.3).abs() < 1e-15);
    }
}
