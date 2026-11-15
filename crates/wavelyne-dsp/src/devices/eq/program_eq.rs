// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Program EQ
// ─────────────────────────────────────────────────────────────────────────────
//
// ⛔⛔ **M12's TASK-628** — raised to the passive tube program EQs (the boost-and-cut-at-once
// low end and their mid-range companion), the transistor broadcast module's curves and a
// three-band tone EQ's curve families, an air shelf and a tilt. Every curve is described by
// behaviour; no hardware or product is named here or on its panel.
//
// The signal, per channel (`the_sections_run_in_the_order_written_down`):
//
// 1. **the filters** — a high-pass (18 dB/oct, or 12 dB/oct with a bump an octave above) and a
//    low-pass (12 or 6 dB/oct), each off at its end stop;
// 2. **the program section** (the original four controls): the low boost and the low cut on one
//    selected corner, the high boost with its Bandwidth, the high cut;
// 3. **the mid program section**: a low-mid peak, a dip, a high-mid peak, each on its stepped
//    frequencies, fixed widths;
// 4. **the tone section**: low, mid and high on one of six curve families (the broadcast
//    module's, proportional, asymmetric, gentle, inverse, surgical), an optional all-pass on the
//    low band, the hardware's steps or continuous gain;
// 5. **the air shelf** and **the tilt**;
// 6. ⛔ **EQ In** takes 1–5 out and leaves what follows in, as the hardware's in switch does;
// 7. **the make-up stage** — Drive into one of ten colours, oversampled, its gain taken back out;
//    the tube colour with the network's lift at rest and the output transformer's loss;
// 8. **hum and the supply's noise floor**, while there is signal;
// 9. auto gain and the output.

use super::{program_eq, proportional_q};
use crate::complex::Complex;
use crate::device::{identity_seed, Block, DeviceSpec, StockDevice, CHANNELS, READINGS};
use crate::devices::{Params, Smoothed};
use crate::filter::{flush_denormal, Band, Coefficients, DcBlocker, Svf};
use crate::level;
use crate::oversample::Oversampler;
use crate::rng::{self, Stream};
use crate::shaper::{Curve, Shaper};

/// ⛔ **The corners `Wavelyne Program EQ`'s low section offers**, in its selector's order.
const PROGRAM_EQ_LOW_HZ: [f64; 4] = [20.0, 30.0, 60.0, 100.0];

/// The bands its high boost offers.
const PROGRAM_EQ_BOOST_HZ: [f64; 7] = [
    3_000.0, 4_000.0, 5_000.0, 8_000.0, 10_000.0, 12_000.0, 16_000.0,
];

/// The corners its high cut offers.
const PROGRAM_EQ_CUT_HZ: [f64; 3] = [5_000.0, 10_000.0, 20_000.0];

/// The mid program section's low peak frequencies.
const LOW_PEAK_HZ: [f64; 5] = [200.0, 300.0, 500.0, 700.0, 1_000.0];
/// Its dip's frequencies.
const DIP_HZ: [f64; 11] = [
    200.0, 300.0, 500.0, 700.0, 1_000.0, 1_500.0, 2_000.0, 3_000.0, 4_000.0, 5_000.0, 7_000.0,
];
/// Its high peak's frequencies.
const HIGH_PEAK_HZ: [f64; 5] = [1_500.0, 2_000.0, 3_000.0, 4_000.0, 5_000.0];
/// The tone section's six mid centres.
const TONE_MID_HZ: [f64; 6] = [700.0, 1_000.0, 1_500.0, 2_300.0, 3_500.0, 5_600.0];
/// The air shelf's corners.
const AIR_HZ: [f64; 3] = [10_000.0, 20_000.0, 40_000.0];

/// ⛔ **How far above the boost's corner the cut's corner sits.**
///
/// ▶ In a passive program network the boost and the cut are not two independent controls: the
/// cut's path sits on the same corner selection as the boost's, tuned above it. So turning both
/// up does not cancel — it leaves a lift underneath and a dip just above, which is the sound
/// every engineer who has ever said "boost and cut the same frequency" is reaching for.
///
/// ⚠ **Measured against the spec, not chosen.** § 2's acceptance for `Wavelyne Program EQ` is
/// 6 dB of boost against 6 dB of cut giving **+2.1 dB ±0.3** in the shelf and **−1.4 dB ±0.2 at
/// 180 Hz** with the corner at 100 Hz (`the_low_boost_and_cut_interact_the_way_a_passive_network_does`):
/// they give **+2.04 dB** and **−1.37 dB**. 1.8 puts the cut's corner at 180 Hz when the boost is
/// at 100 — which is where the spec says the notch is, because a shelf's greatest slope is at
/// its own corner.
const PROGRAM_EQ_CUT_SPREAD: f64 = 1.8;

/// ⛔⛔ **How much the boost leg loads the cut path** — TASK-628's circuit model.
///
/// ▶ The cut path shunts the boost's leg, so the more the boost conducts the less of its nominal
/// depth the cut can take out: a resistive divider between the cut's path and the boost leg,
/// `ℓ(B) = 1 / (1 + κ·(10^(B/20) − 1))` — the boost leg's conductance rising with the boost as
/// its gain does. ⛔ **With no boost the cut is the knob's own depth**; at 6 dB of boost ℓ is
/// 0.65, the figure that meets § 2's acceptance (it used to be a constant 0.65, so a cut on its
/// own reached two thirds of what its knob said). `κ` is solved from that one point.
const PROGRAM_EQ_LOADING_KAPPA: f64 = 0.54104;

/// The Q the cut and the high shelf run at. ⚠ Flat, because only the boost's resonance is under
/// the Bandwidth control.
const PROGRAM_EQ_FLAT_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

/// ⛔ How many times `Wavelyne Program EQ` oversamples its make-up stage.
const PROGRAM_EQ_OVERSAMPLE: usize = 4;

/// The mid program section's peaks' width (Q) and its dip's.
const MID_PEAK_Q: f64 = 1.2;
/// The dip is a little narrower than the peaks, as the passive mid network's is.
const MID_DIP_Q: f64 = 1.4;

/// ⛔ **The lift the tube colour's network has at rest**, dB at its 10 kHz corner, by the low
/// corner selected — the network's own top lift, moving with the low selection.
const REST_LIFT_DB: [f64; 4] = [0.4, 0.6, 0.8, 1.0];
/// Where the rest lift's shelf sits.
const REST_LIFT_HZ: f64 = 10_000.0;
/// ⛔ **The output transformer's loss**: a gentle shelf (16 kHz, Q 0.5, −0.6 dB) that is about
/// −0.5 dB at 20 kHz and a tenth of a decibel at 10 kHz — a loss above about 10 kHz
/// (`the_tube_colours_network_lifts_the_top_and_its_transformer_rolls_it_off`).
const TRANSFORMER_LOSS: (f64, f64, f64) = (16_000.0, 0.5, -0.6);

/// The tone section's mid band's base Q, before its family and width move it.
const TONE_MID_Q: f64 = 0.9;

/// Hum's level, linear peak (−90 dBFS), and the supply's noise floor (−102 dBFS RMS).
const HUM_LEVEL: f64 = 3.16e-5;
/// The supply's noise floor, linear.
const NOISE_LEVEL: f64 = 7.9e-6;
/// Below this the track is silent and neither hum nor hiss is heard.
const ALIVE: f64 = 1e-6;

/// ⛔ How far the seeded variation moves each section (D5: offsets on the device's own
/// settings): gain ±0.15 dB, frequency ±1.5 %, Q ±3 %.
const VARIATION_GAIN_DB: f64 = 0.15;
/// Frequency, as a fraction.
const VARIATION_FREQ: f64 = 0.015;
/// Q, as a fraction.
const VARIATION_Q: f64 = 0.03;

// ─── The sections, in the order the signal meets them ───────────────────────

/// The high-pass's first section.
const S_HIGH_PASS: usize = 0;
/// Its second: the first-order third of 18 dB/oct, or the bump an octave above.
const S_HIGH_PASS_2: usize = 1;
/// The low-pass.
const S_LOW_PASS: usize = 2;
/// The program section's low boost.
const S_LOW_BOOST: usize = 3;
/// Its low cut.
const S_LOW_CUT: usize = 4;
/// Its high boost.
const S_HIGH_BOOST: usize = 5;
/// Its high cut.
const S_HIGH_CUT: usize = 6;
/// The mid program section's low peak.
const S_LOW_PEAK: usize = 7;
/// Its dip.
const S_DIP: usize = 8;
/// Its high peak.
const S_HIGH_PEAK: usize = 9;
/// The tone section's low band.
const S_TONE_LOW: usize = 10;
/// Its optional all-pass, tuned to the low band.
const S_TONE_PHASE: usize = 11;
/// Its mid band.
const S_TONE_MID: usize = 12;
/// Its high band.
const S_TONE_HIGH: usize = 13;
/// The tube colour's network lift at rest (part of the EQ: out when the EQ is).
const S_REST_LIFT: usize = 14;
/// How many second-order sections a channel runs, at most.
const SECTIONS: usize = 15;

/// The air shelf (first order).
const F_AIR: usize = 0;
/// The tilt's four first-order shelves.
const F_TILT: usize = 1;
/// How many first-order sections a channel runs, at most.
const FIRSTS: usize = 5;

/// The make-up stage's ten colours, in the selector's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Colour {
    /// Today's: a plain tanh, only while Drive is up.
    Clean,
    /// The tube make-up: even harmonics, the network's lift at rest, the transformer's loss.
    Tube,
    /// The broadcast module's transistor stage: odd harmonics, a firmer knee.
    Transistor,
    /// Open: low-order, second and third together.
    Open,
    /// Warm: a little third harmonic.
    Warm,
    /// Edge: odd harmonics weighted toward the top.
    Edge,
    /// Shine: harmonics of the highs added, as an exciter does.
    Shine,
    /// The output transformer: the lows saturate first, and its loss.
    Transformer,
    /// Iron: an input transformer's hysteresis — the curve remembers where it came from.
    Iron,
    /// Transient: saturation that bites on the attacks.
    Transient,
}

impl Colour {
    fn at(index: usize) -> Self {
        match index {
            1 => Self::Tube,
            2 => Self::Transistor,
            3 => Self::Open,
            4 => Self::Warm,
            5 => Self::Edge,
            6 => Self::Shine,
            7 => Self::Transformer,
            8 => Self::Iron,
            9 => Self::Transient,
            _ => Self::Clean,
        }
    }

    /// Whether its curve is lopsided (and leaves an offset a DC filter takes away).
    const fn asymmetric(self) -> bool {
        matches!(self, Self::Tube | Self::Open)
    }

    /// Whether the transformer's loss follows it.
    const fn transformer(self) -> bool {
        matches!(self, Self::Tube | Self::Transformer)
    }
}

/// ⛔ **One first-order section** (direct form II transposed, `f64`): the bilinear transform
/// of `(b1·s + b0)/(a1·s + a0)` with no warp, so a corner above Nyquist (the air shelf's 40 kHz)
/// still lands as a smooth rising skirt rather than being clamped.
#[derive(Clone, Copy, Debug, Default)]
struct FirstOrder {
    b0: f64,
    b1: f64,
    a1: f64,
    state: f64,
}

/// A first-order section's three numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
struct FirstCoefficients {
    b0: f64,
    b1: f64,
    a1: f64,
}

impl FirstCoefficients {
    /// ⛔ A first-order shelf of `gain_db` above (`high`) or below `corner_hz`, its corner the
    /// geometric mean of its pole and zero.
    fn shelf(high: bool, corner_hz: f64, gain_db: f64, sample_rate: f64) -> Self {
        let g = level::from_db(gain_db * 0.5);
        let w = core::f64::consts::TAU * corner_hz.max(1.0);
        // ⚠ Pole and zero a factor `g²` apart, the corner their geometric mean. `H(s) =
        // scale·(s + zero)/(s + pole)`: a high shelf is unity at DC (`scale = pole/zero`) and
        // `pole/zero = g²` above; a low shelf unity above (`scale = 1`) and `zero/pole = g²`
        // below.
        let (zero, pole) = if high { (w / g, w * g) } else { (w * g, w / g) };
        let scale = if high { pole / zero } else { 1.0 };
        let k = 2.0 * sample_rate;
        let (b0, b1) = (scale * (k + zero), scale * (zero - k));
        let (a0, a1) = (k + pole, pole - k);
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            a1: a1 / a0,
        }
    }

    /// The realised response at `freq_hz`.
    fn response_at(self, freq_hz: f64, sample_rate: f64) -> Complex {
        let z_inv = Complex::from_angle(-core::f64::consts::TAU * freq_hz / sample_rate);
        (Complex::new(self.b0, 0.0) + z_inv * self.b1) / (Complex::ONE + z_inv * self.a1)
    }
}

impl FirstOrder {
    fn set(&mut self, c: FirstCoefficients) {
        self.b0 = c.b0;
        self.b1 = c.b1;
        self.a1 = c.a1;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0.mul_add(x, self.state);
        self.state = flush_denormal(self.b1.mul_add(x, -self.a1 * y));
        y
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }
}

/// ⛔ **What one channel's filters are set to** — computed off the audio arithmetic, once per
/// change, never per sample. `None` is a section left out of the path.
#[derive(Clone, Copy, Debug)]
struct Design {
    sections: [Option<Coefficients>; SECTIONS],
    /// Whether each section is a boost (for Boost Saturation).
    boosting: [bool; SECTIONS],
    firsts: [Option<FirstCoefficients>; FIRSTS],
    /// The tilt's level at its 1 kHz pivot, taken back out, linear.
    tilt_trim: f64,
}

impl Default for Design {
    fn default() -> Self {
        Self {
            sections: [None; SECTIONS],
            boosting: [false; SECTIONS],
            firsts: [None; FIRSTS],
            tilt_trim: 1.0,
        }
    }
}

impl Design {
    /// Its magnitude at `freq_hz`, dB.
    fn db_at(&self, freq_hz: f64, sample_rate: f64) -> f64 {
        let mut total = 0.0;
        for c in self.sections.iter().flatten() {
            total += c.magnitude_db_at(freq_hz, sample_rate);
        }
        for c in self.firsts.iter().flatten() {
            total += level::to_db(c.response_at(freq_hz, sample_rate).abs().max(1e-10));
        }
        total + level::to_db(self.tilt_trim)
    }
}

/// ⛔ One section's seeded offsets (D5): gain dB, frequency factor, Q factor.
type Offset = (f64, f64, f64);

/// The make-up stage's state, per channel, at the oversampled rate.
#[derive(Clone, Copy, Debug, Default)]
struct Stage {
    /// Today's Clean curve (antiderivative-antialiased tanh).
    clean: Shaper,
    /// Edge's emphasis and Shine's high band: one first-order high-pass's state.
    high: f64,
    /// Transformer's low band: one first-order low-pass's state.
    low: f64,
    /// Iron's memory: the last error between what came out and what went in.
    iron: f64,
    /// Transient's two envelopes, fast and slow.
    fast: f64,
    slow: f64,
}

/// The make-up stage's per-rate constants.
#[derive(Clone, Copy, Debug, Default)]
struct StageRate {
    /// One-pole coefficient of the 3 kHz split (Edge, Shine).
    high: f64,
    /// One-pole coefficient of the 200 Hz split (Transformer).
    low: f64,
    /// Transient's fast and slow envelope coefficients.
    fast: f64,
    slow: f64,
}

impl StageRate {
    fn at(rate: f64) -> Self {
        let pole = |hz: f64| (-core::f64::consts::TAU * hz / rate).exp();
        let time = |s: f64| crate::filter::time_coefficient(s, rate);
        Self {
            high: pole(3_000.0),
            low: pole(200.0),
            fast: time(0.001),
            slow: time(0.05),
        }
    }
}

impl Stage {
    fn reset(&mut self) {
        *self = Self {
            clean: Shaper::new(Curve::Tanh),
            ..Self::default()
        };
    }

    /// ⛔ **One oversampled sample through `colour`.** Every colour is unity at small signals
    /// (its slope at zero is one and its resting value zero), so its drawn curve is the EQ's and
    /// silence stays silence; what each adds is the harmonics, and Drive is how hard it is hit.
    #[inline]
    fn process(&mut self, colour: Colour, x: f64, rate: &StageRate) -> f64 {
        match colour {
            Colour::Clean => self.clean.process(x),
            Colour::Tube => {
                // ⚠ A biased curve: even harmonics, its resting value and slope taken back out.
                const BIAS: f64 = 0.2;
                let slope = 1.0 - BIAS.tanh().powi(2);
                ((x + BIAS).tanh() - BIAS.tanh()) / slope
            }
            Colour::Transistor => {
                // A firmer, symmetric knee: x / (1 + |x|^2.5)^(1/2.5).
                x / (1.0 + x.abs().powf(2.5)).powf(0.4)
            }
            Colour::Open => {
                let y = x + 0.12 * x * x - 0.06 * x * x * x;
                y.clamp(-1.5, 1.5)
            }
            Colour::Warm => {
                let c = x.clamp(-1.5, 1.5);
                c - c * c * c / 13.5
            }
            Colour::Edge => {
                // Odd harmonics weighted toward the top: the high band driven harder, its
                // linear part handed back so only the harmonics differ.
                self.high = rate.high.mul_add(self.high, (1.0 - rate.high) * x);
                let top = x - self.high;
                let bent = (2.0 * top).tanh() * 0.5;
                x + (bent - top)
            }
            Colour::Shine => {
                self.high = rate.high.mul_add(self.high, (1.0 - rate.high) * x);
                let top = x - self.high;
                // ⚠ Only the nonlinear residue: `tanh(4h) − 4h` starts at h³.
                x + 0.12 * ((4.0 * top).tanh() - 4.0 * top)
            }
            Colour::Transformer => {
                self.low = rate.low.mul_add(self.low, (1.0 - rate.low) * x);
                let bass = self.low;
                x + ((1.5 * bass).tanh() / 1.5 - bass)
            }
            Colour::Iron => {
                // ⛔ A memory of the last error: small signals land on the input (the error
                // decays as 0.3ⁿ), and a saturating one leaves a loop behind it.
                let y = (x + 0.3 * self.iron).tanh();
                self.iron = flush_denormal(y - x);
                y
            }
            Colour::Transient => {
                let level = x.abs();
                self.fast = rate.fast.mul_add(self.fast, (1.0 - rate.fast) * level);
                self.slow = rate.slow.mul_add(self.slow, (1.0 - rate.slow) * level);
                let attack = ((self.fast - self.slow) / self.slow.max(1e-9)).clamp(0.0, 4.0);
                let drive = 1.0 + attack;
                (x * drive).tanh() / drive
            }
        }
    }
}

// `Wavelyne Program EQ`'s control indices, in panel order.
/// Low boost, in decibels.
pub(super) const LOW_BOOST: usize = 0;
/// Low cut, in decibels.
pub(super) const LOW_CUT: usize = 1;
/// Which of the four low corners.
pub(super) const LOW_FREQ: usize = 2;
/// The boost shelf's resonance.
pub(super) const BANDWIDTH: usize = 3;
/// High boost, in decibels.
pub(super) const HIGH_BOOST: usize = 4;
/// Which of the seven boost bands.
pub(super) const BOOST_BAND: usize = 5;
/// High cut, in decibels.
pub(super) const HIGH_CUT: usize = 6;
/// Which of the three high-cut corners.
pub(super) const HIGH_CUT_FREQ: usize = 7;
/// Drive into the make-up stage.
pub(super) const DRIVE: usize = 8;
/// Left/right or mid/side.
pub(super) const MID_SIDE: usize = 9;
/// Output trim.
pub(super) const OUTPUT: usize = 10;
// ── M12's TASK-628, appended ──
/// The EQ in or out (the make-up stage stays).
pub(super) const EQ_IN: usize = 11;
/// The make-up stage's colour.
pub(super) const STAGE: usize = 12;
/// Hum and the supply's noise floor: off, 50 Hz or 60 Hz.
pub(super) const HUM: usize = 13;
/// The mid program section's low peak, dB.
pub(super) const LOW_PEAK: usize = 14;
/// Its frequency.
pub(super) const LOW_PEAK_FREQ: usize = 15;
/// Its dip, dB.
pub(super) const DIP: usize = 16;
/// Its frequency.
pub(super) const DIP_FREQ: usize = 17;
/// Its high peak, dB.
pub(super) const HIGH_PEAK: usize = 18;
/// Its frequency.
pub(super) const HIGH_PEAK_FREQ: usize = 19;
/// The tone section's low band, dB.
pub(super) const TONE_LOW: usize = 20;
/// Its frequency.
pub(super) const TONE_LOW_FREQ: usize = 21;
/// Its shape: Auto, Shelf or Bell.
pub(super) const TONE_LOW_SHAPE: usize = 22;
/// Its all-pass, on or off.
pub(super) const TONE_LOW_PHASE: usize = 23;
/// The tone section's mid band, dB.
pub(super) const TONE_MID: usize = 24;
/// Its centre.
pub(super) const TONE_MID_FREQ: usize = 25;
/// Wide or narrow.
pub(super) const TONE_MID_WIDTH: usize = 26;
/// The tone section's high band, dB.
pub(super) const TONE_HIGH: usize = 27;
/// Its frequency.
pub(super) const TONE_HIGH_FREQ: usize = 28;
/// Its shape: Auto, Shelf or Bell.
pub(super) const TONE_HIGH_SHAPE: usize = 29;
/// Which of the six curve families.
pub(super) const TONE_CURVE: usize = 30;
/// Continuous or the hardware's steps.
pub(super) const TONE_STEPS: usize = 31;
/// The air shelf, dB.
pub(super) const AIR: usize = 32;
/// Its corner.
pub(super) const AIR_FREQ: usize = 33;
/// The tilt, dB per decade.
pub(super) const TILT: usize = 34;
/// Tilt or V.
pub(super) const TILT_MODE: usize = 35;
/// The high-pass, Hz (off at its minimum).
pub(super) const HIGH_PASS: usize = 36;
/// 18 dB/oct, or 12 with a bump.
pub(super) const HIGH_PASS_SLOPE: usize = 37;
/// The low-pass, Hz (off at its maximum).
pub(super) const LOW_PASS: usize = 38;
/// 12 or 6 dB/oct.
pub(super) const LOW_PASS_SLOPE: usize = 39;
/// Saturation on what the boosts add, only.
pub(super) const BOOST_SATURATION: usize = 40;
/// The curve's own loudness change taken back out.
pub(super) const AUTO_GAIN: usize = 41;
/// The seeded per-channel variation: off or dual mono.
pub(super) const VARIATION: usize = 42;
/// Which variation (re-seeded by moving it).
pub(super) const SEED: usize = 43;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = SEED + 1;

/// ⛔ What [`StockDevice::readings`] hands the face: the output's peak (dBFS, held and falling),
/// whether it went over full scale in the last second (1 or 0), and the auto gain applied (dB).
pub(crate) mod reading {
    /// The output's peak, dBFS.
    pub(crate) const PEAK: usize = 0;
    /// Over full scale lately: 1, else 0.
    pub(crate) const CLIP: usize = 1;
    /// The auto gain applied, dB.
    pub(crate) const AUTO_GAIN: usize = 2;
}

/// `Wavelyne Program EQ` — the passive-style program equaliser, raised (TASK-628).
pub(crate) struct ProgramEq {
    /// Its controls.
    params: Params,
    /// Every second-order section, per channel. ⚠ Per channel because it is state.
    sections: [[Svf; SECTIONS]; CHANNELS],
    /// Every first-order section, per channel.
    firsts: [[FirstOrder; FIRSTS]; CHANNELS],
    /// ⛔ What each channel's filters are set to, and the control generation that set them.
    designs: [Design; CHANNELS],
    designed: u64,
    /// Bumped by every control move, so a block redesigns only after one.
    generation: u64,
    /// ⛔ **Who this instance is** (`StockDevice::set_identity`, folded): the variation seed
    /// `Seed`'s Auto (0) draws from, so two instances in Dual Mono differ. `None` until the
    /// engine names it: seed 0.
    identity: Option<u64>,
    /// The make-up stage, per channel.
    stages: [Stage; CHANNELS],
    stage_rate: StageRate,
    /// The make-up stage's oversampler, one per channel.
    ///
    /// ⛔ **One each, not one shared.** An oversampler holds delay lines, and two channels
    /// through one puts each channel's history into the other's output — see `drive/mod.rs`.
    oversamplers: [Oversampler; CHANNELS],
    /// The transformer's loss, per channel, after the stage.
    transformer: [Svf; CHANNELS],
    /// The offset an asymmetric colour leaves, taken away.
    blockers: [DcBlocker; CHANNELS],
    /// One lane's worth of scratch for the oversampled pass. ⚠ Allocated in `prepare`.
    scratch: Vec<f64>,
    /// Output trim and auto gain, smoothed.
    trim: Smoothed,
    /// The auto gain, dB, as the current design asks.
    auto_gain_db: f64,
    /// Hum's phase, in cycles, and the supply's noise, per channel.
    hum_phase: f64,
    noise: [Stream; CHANNELS],
    /// The project seed the noise was drawn from.
    noise_seed: Option<u64>,
    /// How busy the track is: hum and hiss only while it plays.
    activity: f64,
    /// The output's peak (falling), and samples since it last went over full scale.
    peak: f64,
    since_clip: usize,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl ProgramEq {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        let mut device = Self {
            params: Params::new(spec),
            sections: [[Svf::default(); SECTIONS]; CHANNELS],
            firsts: [[FirstOrder::default(); FIRSTS]; CHANNELS],
            designs: [Design::default(); CHANNELS],
            designed: u64::MAX,
            generation: 0,
            identity: None,
            stages: [Stage::default(); CHANNELS],
            stage_rate: StageRate::at(48_000.0 * 4.0),
            oversamplers: [
                Oversampler::new(PROGRAM_EQ_OVERSAMPLE, 1),
                Oversampler::new(PROGRAM_EQ_OVERSAMPLE, 1),
            ],
            transformer: [Svf::default(); CHANNELS],
            blockers: [DcBlocker::default(); CHANNELS],
            scratch: Vec::new(),
            trim: Smoothed::glide(1.0),
            auto_gain_db: 0.0,
            hum_phase: 0.0,
            noise: [
                rng::stream(0, "fx/program_eq/noise/l"),
                rng::stream(0, "fx/program_eq/noise/r"),
            ],
            noise_seed: None,
            activity: 0.0,
            peak: 0.0,
            since_clip: usize::MAX,
            sample_rate: 48_000.0,
        };
        for stage in &mut device.stages {
            stage.reset();
        }
        device
    }

    /// The make-up stage's colour.
    fn colour(&self) -> Colour {
        Colour::at(self.params.index_at(program_eq::STAGE))
    }

    /// ⛔ **Whether the make-up stage runs**: any colour but Clean always (it is part of the
    /// path, as the hardware's tubes are), Clean only while Drive is up — today's rule.
    fn stage_running(&self) -> bool {
        self.colour() != Colour::Clean || self.params.get(program_eq::DRIVE) > 0.0
    }

    /// The low section's corner, in hertz.
    fn low_hz(&self) -> f64 {
        PROGRAM_EQ_LOW_HZ
            .get(self.params.index_at(program_eq::LOW_FREQ))
            .copied()
            .unwrap_or(100.0)
    }

    /// `list[index]` of a selector, or its last entry.
    fn pick(&self, list: &[f64], index: usize) -> f64 {
        let at = self.params.index_at(index).min(list.len() - 1);
        list[at]
    }

    /// ⛔⛔ **The low network's two sections** — the boost's resonant shelf and the cut's above
    /// it, the cut's depth loaded by the boost leg (`PROGRAM_EQ_LOADING_KAPPA`).
    fn low_network(low_hz: f64, bandwidth: f64, boost_db: f64, cut_db: f64) -> [Band; 2] {
        [
            // ⛔ The boost is the resonant one; Bandwidth is its Q.
            Band::low_shelf(low_hz, bandwidth, boost_db),
            Band::low_shelf(
                low_hz * PROGRAM_EQ_CUT_SPREAD,
                PROGRAM_EQ_FLAT_Q,
                -cut_db * cut_loading(boost_db),
            ),
        ]
    }

    /// ⛔ **One channel's design** — every section the controls ask for, each moved by that
    /// channel's seeded offsets.
    #[allow(clippy::too_many_lines)]
    fn design(&self, offsets: &[Offset; SECTIONS]) -> Design {
        let p = &self.params;
        let rate = self.sample_rate;
        let mut design = Design::default();
        let put = |design: &mut Design, slot: usize, band: Band, boosting: bool| {
            let (dg, df, dq) = offsets[slot];
            let moved = Band {
                freq_hz: band.freq_hz * df,
                q: band.q * dq,
                gain_db: if band.gain_db == 0.0 {
                    0.0
                } else {
                    band.gain_db + dg
                },
                ..band
            };
            design.sections[slot] = Some(moved.coefficients(rate));
            design.boosting[slot] = boosting;
        };
        let design = &mut design;
        let eq_in = p.on(program_eq::EQ_IN);
        if eq_in {
            // 1. The filters, off at their end stops.
            let spec = p.spec();
            let hp = p.get(program_eq::HIGH_PASS);
            if hp > spec.params[program_eq::HIGH_PASS].min {
                if p.index_at(program_eq::HIGH_PASS_SLOPE) == 0 {
                    // ⛔ 18 dB/oct: Butterworth's third order, a Q-1 pair and a first-order one.
                    put(design, S_HIGH_PASS, Band::high_pass(hp, 1.0), false);
                    let (_, df, _) = offsets[S_HIGH_PASS_2];
                    design.sections[S_HIGH_PASS_2] =
                        Some(Coefficients::analog(hp * df, 2.0, [1.0, 1.0, 0.0], rate));
                } else {
                    // 12 dB/oct, and the bump an octave above it.
                    put(
                        design,
                        S_HIGH_PASS,
                        Band::high_pass(hp, PROGRAM_EQ_FLAT_Q),
                        false,
                    );
                    put(design, S_HIGH_PASS_2, Band::bell(hp * 2.0, 0.9, 1.5), true);
                }
            }
            let lp = p.get(program_eq::LOW_PASS);
            if lp < spec.params[program_eq::LOW_PASS].max {
                if p.index_at(program_eq::LOW_PASS_SLOPE) == 0 {
                    put(
                        design,
                        S_LOW_PASS,
                        Band::low_pass(lp, PROGRAM_EQ_FLAT_Q),
                        false,
                    );
                } else {
                    let (_, df, _) = offsets[S_LOW_PASS];
                    design.sections[S_LOW_PASS] =
                        Some(Coefficients::analog(lp * df, 2.0, [0.0, 1.0, 1.0], rate));
                }
            }
            // 2. The program section — the original four, always in the path (an unused one is
            //    a 0 dB section, which hands its sample back bit for bit).
            let [boost, cut] = Self::low_network(
                self.low_hz(),
                p.get(program_eq::BANDWIDTH),
                p.get(program_eq::LOW_BOOST),
                p.get(program_eq::LOW_CUT),
            );
            put(design, S_LOW_BOOST, boost, true);
            put(design, S_LOW_CUT, cut, false);
            put(
                design,
                S_HIGH_BOOST,
                Band::bell(
                    self.pick(&PROGRAM_EQ_BOOST_HZ, program_eq::BOOST_BAND),
                    p.get(program_eq::BANDWIDTH),
                    p.get(program_eq::HIGH_BOOST),
                ),
                true,
            );
            put(
                design,
                S_HIGH_CUT,
                Band::high_shelf(
                    self.pick(&PROGRAM_EQ_CUT_HZ, program_eq::HIGH_CUT_FREQ),
                    PROGRAM_EQ_FLAT_Q,
                    -p.get(program_eq::HIGH_CUT),
                ),
                false,
            );
            // 3. The mid program section.
            for (slot, gain, list, index, q, boosting) in [
                (
                    S_LOW_PEAK,
                    p.get(program_eq::LOW_PEAK),
                    &LOW_PEAK_HZ[..],
                    program_eq::LOW_PEAK_FREQ,
                    MID_PEAK_Q,
                    true,
                ),
                (
                    S_DIP,
                    -p.get(program_eq::DIP),
                    &DIP_HZ[..],
                    program_eq::DIP_FREQ,
                    MID_DIP_Q,
                    false,
                ),
                (
                    S_HIGH_PEAK,
                    p.get(program_eq::HIGH_PEAK),
                    &HIGH_PEAK_HZ[..],
                    program_eq::HIGH_PEAK_FREQ,
                    MID_PEAK_Q,
                    true,
                ),
            ] {
                if gain != 0.0 {
                    put(
                        design,
                        slot,
                        Band::bell(self.pick(list, index), q, gain),
                        boosting,
                    );
                }
            }
            // 4. The tone section.
            for (slot, band) in self.tone_bands() {
                let boosting = band.gain_db > 0.0;
                put(design, slot, band, boosting);
            }
            if p.on(program_eq::TONE_LOW_PHASE) {
                put(
                    design,
                    S_TONE_PHASE,
                    Band {
                        shape: crate::filter::Shape::AllPass,
                        freq_hz: p.get(program_eq::TONE_LOW_FREQ),
                        q: PROGRAM_EQ_FLAT_Q,
                        gain_db: 0.0,
                    },
                    false,
                );
            }
            // The tube colour's network lift at rest (part of the network: out with the EQ).
            if self.colour() == Colour::Tube {
                let lift = REST_LIFT_DB[self.params.index_at(program_eq::LOW_FREQ).min(3)];
                put(
                    design,
                    S_REST_LIFT,
                    Band::high_shelf(REST_LIFT_HZ, 0.5, lift),
                    false,
                );
            }
            // 5. The air shelf and the tilt (first order).
            let air = p.get(program_eq::AIR);
            if air > 0.0 {
                let (dg, df, _) = offsets[S_REST_LIFT];
                design.firsts[F_AIR] = Some(FirstCoefficients::shelf(
                    true,
                    self.pick(&AIR_HZ, program_eq::AIR_FREQ) * df,
                    air + dg,
                    rate,
                ));
            }
            let tilt = p.get(program_eq::TILT);
            if tilt != 0.0 {
                let shelves = tilt_shelves(tilt, p.index_at(program_eq::TILT_MODE) == 1);
                for (slot, (high, hz, db)) in shelves.into_iter().enumerate() {
                    design.firsts[F_TILT + slot] =
                        Some(FirstCoefficients::shelf(high, hz, db, rate));
                }
                // ⛔ The pivot: 0 dB at 1 kHz, whatever the slope.
                let at_pivot: f64 = design.firsts[F_TILT..]
                    .iter()
                    .flatten()
                    .map(|c| level::to_db(c.response_at(1_000.0, rate).abs().max(1e-10)))
                    .sum();
                design.tilt_trim = level::from_db(-at_pivot);
            }
        }
        *design
    }

    /// ⛔ **The tone section's three bands** on the chosen curve family (the module note).
    fn tone_bands(&self) -> Vec3Bands {
        let p = &self.params;
        let steps = p.index_at(program_eq::TONE_STEPS) == 1;
        let stepped = |db: f64, step: f64, limit: f64| {
            if steps {
                ((db / step).round() * step).clamp(-limit, limit)
            } else {
                db
            }
        };
        let low = stepped(p.get(program_eq::TONE_LOW), 3.0, 15.0);
        let mid = stepped(p.get(program_eq::TONE_MID), 2.0, 12.0);
        let high = stepped(p.get(program_eq::TONE_HIGH), 3.0, 15.0);
        let family = p.index_at(program_eq::TONE_CURVE);
        let low_hz = p.get(program_eq::TONE_LOW_FREQ);
        let high_hz = p.get(program_eq::TONE_HIGH_FREQ);
        let mid_hz = self.pick(&TONE_MID_HZ, program_eq::TONE_MID_FREQ);
        let narrow = p.index_at(program_eq::TONE_MID_WIDTH) == 1;
        let (low_shelf_q, bell_q) = tone_family_q(family);
        let mut mid_q = tone_mid_q(family, mid);
        if narrow {
            mid_q *= 2.0;
        }
        // Auto: the broadcast module's own (a cut is a shelf, a boost a bell), else per shape.
        let low_is_bell = match p.index_at(program_eq::TONE_LOW_SHAPE) {
            1 => false,
            2 => true,
            _ => family == 0 && low > 0.0,
        };
        let high_is_bell = match p.index_at(program_eq::TONE_HIGH_SHAPE) {
            1 => false,
            2 => true,
            _ => family == 0 && high > 0.0,
        };
        let mut out = Vec3Bands::default();
        if low != 0.0 {
            out.push(
                S_TONE_LOW,
                if low_is_bell {
                    Band::bell(low_hz, bell_q, low)
                } else {
                    Band::low_shelf(low_hz, low_shelf_q, low)
                },
            );
        }
        if mid != 0.0 {
            out.push(S_TONE_MID, Band::bell(mid_hz, mid_q, mid));
        }
        if high != 0.0 {
            // ⚠ The broadcast module's high cut is a gentle low-pass slope: a very soft shelf.
            let shelf_q = if family == 0 && high < 0.0 {
                0.4
            } else {
                low_shelf_q
            };
            out.push(
                S_TONE_HIGH,
                if high_is_bell {
                    Band::bell(high_hz, bell_q, high)
                } else {
                    Band::high_shelf(high_hz, shelf_q, high)
                },
            );
        }
        out
    }

    /// ⛔ **Every channel's seeded offsets** (D5): drawn once per change from the Seed, the same
    /// on every run and render; nothing when Variation is off.
    fn offsets(&self) -> [[Offset; SECTIONS]; CHANNELS] {
        let mut table = [[(0.0, 1.0, 1.0); SECTIONS]; CHANNELS];
        if self.params.index_at(program_eq::VARIATION) == 0 {
            return table;
        }
        // ⛔ 1–9999 a seed chosen; 0 (Auto) the instance's own, from its identity.
        let set = self.params.get(program_eq::SEED).round();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let seed = if set >= 1.0 {
            set as u64
        } else {
            self.identity.unwrap_or(0)
        };
        for (channel, row) in table.iter_mut().enumerate() {
            let mut dice = rng::stream(
                seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ channel as u64,
                "fx/program_eq/variation",
            );
            for slot in row.iter_mut() {
                *slot = (
                    dice.bipolar() * VARIATION_GAIN_DB,
                    1.0 + dice.bipolar() * VARIATION_FREQ,
                    1.0 + dice.bipolar() * VARIATION_Q,
                );
            }
        }
        table
    }

    /// ⛔ **Redesign after a control moved** — both channels' filters, the auto gain. Fixed-size
    /// arithmetic, nothing allocated: safe on the audio thread, and run there only on the block
    /// after a move.
    fn redesign(&mut self) {
        let offsets = self.offsets();
        for (channel, offsets) in offsets.iter().enumerate() {
            let was = self.designs[channel];
            self.designs[channel] = self.design(offsets);
            let now = self.designs[channel];
            for (slot, section) in self.sections[channel].iter_mut().enumerate() {
                if let Some(c) = now.sections[slot] {
                    // ⚠ A section coming back into the path starts from silence, never from
                    // whatever it held when it last ran.
                    if was.sections[slot].is_none() {
                        section.reset();
                    }
                    section.set_coefficients(c);
                }
            }
            for (slot, first) in self.firsts[channel].iter_mut().enumerate() {
                if let Some(c) = now.firsts[slot] {
                    if was.firsts[slot].is_none() {
                        first.reset();
                    }
                    first.set(c);
                }
            }
        }
        let (f, q, g) = TRANSFORMER_LOSS;
        let loss = Band::high_shelf(f, q, g).coefficients(self.sample_rate);
        for t in &mut self.transformer {
            t.set_coefficients(loss);
        }
        self.auto_gain_db = if self.params.on(program_eq::AUTO_GAIN) {
            self.curve_mean_db()
        } else {
            0.0
        };
        self.designed = self.generation;
    }

    /// ⛔ **The curve's own loudness change** — its mean over 24 points from 30 Hz to 16 kHz,
    /// spaced evenly in octaves, taken back out by auto gain (held to ±18 dB).
    fn curve_mean_db(&self) -> f64 {
        let mut total = 0.0;
        for i in 0..24 {
            let hz = 30.0 * (16_000.0_f64 / 30.0).powf(f64::from(i) / 23.0);
            total += self.linear_db_at(hz);
        }
        (-total / 24.0).clamp(-18.0, 18.0)
    }

    /// The EQ's and the stage's linear curve at `freq_hz`, both channels averaged, without the
    /// output or the auto gain.
    fn linear_db_at(&self, freq_hz: f64) -> f64 {
        let transformer = if self.colour().transformer() {
            let (f, q, g) = TRANSFORMER_LOSS;
            Band::high_shelf(f, q, g)
                .coefficients(self.sample_rate)
                .magnitude_db_at(freq_hz, self.sample_rate)
        } else {
            0.0
        };
        let eq: f64 = self
            .designs
            .iter()
            .map(|design| design.db_at(freq_hz, self.sample_rate))
            .sum::<f64>()
            / 2.0;
        eq + transformer
    }

    /// The level the output and auto gain ask for, linear.
    fn trim_target(&self) -> f64 {
        level::from_db(self.params.get(program_eq::OUTPUT) + self.auto_gain_db)
    }
}

/// ⛔ **How much of the cut's nominal depth the cut path keeps** with `boost_db` of boost — the
/// resistive loading of `PROGRAM_EQ_LOADING_KAPPA`.
fn cut_loading(boost_db: f64) -> f64 {
    1.0 / (1.0 + PROGRAM_EQ_LOADING_KAPPA * (level::from_db(boost_db.max(0.0)) - 1.0))
}

/// Up to three tone bands, each with the slot it goes in — fixed-size, so nothing allocates.
#[derive(Clone, Copy, Debug, Default)]
struct Vec3Bands {
    items: [(usize, Band); 3],
    len: usize,
}

impl Vec3Bands {
    fn push(&mut self, slot: usize, band: Band) {
        if self.len < 3 {
            self.items[self.len] = (slot, band);
            self.len += 1;
        }
    }
}

impl IntoIterator for Vec3Bands {
    type Item = (usize, Band);
    type IntoIter = core::iter::Take<core::array::IntoIter<(usize, Band), 3>>;
    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter().take(self.len)
    }
}

/// ⛔ **The tone section's shelf Q and outer-bell Q per curve family**: the broadcast module's,
/// proportional, asymmetric, gentle (shelves damped as far as a second order goes — the least
/// overshoot and phase), inverse, surgical.
fn tone_family_q(family: usize) -> (f64, f64) {
    match family {
        3 => (0.5, 0.5),
        5 => (0.9, 2.5),
        _ => (PROGRAM_EQ_FLAT_Q, 0.6),
    }
}

/// ⛔ **The tone section's mid Q for a gain of `db`** on a family: the broadcast module's and
/// proportional ones wide near 0 dB and focused at the extremes; asymmetric broad boosts and
/// narrow cuts; gentle always broad; inverse steep for small moves and broad for large ones;
/// surgical narrow. ⛔ The first two run the one proportional law (`super::proportional_q`,
/// `q · 10^(|g| / 40)`), never a second.
fn tone_mid_q(family: usize, db: f64) -> f64 {
    match family {
        2 => {
            if db >= 0.0 {
                0.6
            } else {
                1.6
            }
        }
        3 => 0.45,
        4 => 1.6 - (db.abs() / 12.0).min(1.0),
        5 => 3.0,
        _ => proportional_q(TONE_MID_Q, db),
    }
}

/// ⛔ **The tilt's first-order shelves**: `db_per_decade` across 20 Hz–20 kHz. Tilt: three high
/// shelves a decade apart, one per decade. V: the lows and the highs both lifted away from
/// 1 kHz (two low shelves under it and two high shelves over it). The pivot is put back on
/// 0 dB by the caller. Each entry is `(high?, corner, dB)`.
fn tilt_shelves(db_per_decade: f64, v: bool) -> [(bool, f64, f64); 4] {
    if v {
        [
            (false, 316.0, db_per_decade),
            (false, 31.6, db_per_decade),
            (true, 3_160.0, db_per_decade),
            (true, 31_600.0, db_per_decade),
        ]
    } else {
        [
            (true, 63.0, db_per_decade),
            (true, 630.0, db_per_decade),
            (true, 6_300.0, db_per_decade),
            (true, 63_000.0, 0.0),
        ]
    }
}

impl StockDevice for ProgramEq {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        for channel in 0..CHANNELS {
            for section in &mut self.sections[channel] {
                *section = Svf::default();
            }
            for first in &mut self.firsts[channel] {
                *first = FirstOrder::default();
            }
            self.oversamplers[channel] = Oversampler::new(PROGRAM_EQ_OVERSAMPLE, max_block.max(1));
            self.stages[channel].reset();
            self.blockers[channel] = DcBlocker::new(5.0, sample_rate);
            self.transformer[channel] = Svf::default();
        }
        #[allow(clippy::cast_precision_loss)]
        {
            self.stage_rate = StageRate::at(sample_rate * PROGRAM_EQ_OVERSAMPLE as f64);
        }
        self.scratch = vec![0.0; max_block.max(1)];
        self.trim.prepare(sample_rate);
        self.redesign();
        self.settle();
    }

    fn settle(&mut self) {
        self.redesign();
        let target = self.trim_target();
        self.trim.jump(target);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        self.generation = self.generation.wrapping_add(1);
    }

    fn set_identity(&mut self, identity: [u8; 16]) {
        self.identity = Some(identity_seed(identity));
        self.generation = self.generation.wrapping_add(1);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **Zero while the stage is out, because the oversampler is skipped.** A device that
        // declared its oversampler's latency at every setting would have the graph delaying
        // every other track for a stage that is not running; one that declared zero while
        // running it would put the track early.
        if !self.stage_running() {
            return 0;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = self.oversamplers[0].latency_samples().round().max(0.0) as u32;
        samples
    }

    fn reset(&mut self) {
        for channel in 0..CHANNELS {
            for section in &mut self.sections[channel] {
                section.reset();
            }
            for first in &mut self.firsts[channel] {
                first.reset();
            }
            self.stages[channel].reset();
            self.oversamplers[channel].reset();
            self.transformer[channel].reset();
            self.blockers[channel].reset();
        }
        self.scratch.fill(0.0);
        self.activity = 0.0;
        self.hum_phase = 0.0;
        self.noise_seed = None;
        self.peak = 0.0;
        self.since_clip = usize::MAX;
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        #[allow(clippy::cast_possible_truncation)]
        {
            out[reading::PEAK] = level::to_db(self.peak.max(1e-6)) as f32;
            out[reading::AUTO_GAIN] = self.auto_gain_db as f32;
        }
        #[allow(clippy::cast_precision_loss)]
        let lately = (self.since_clip as f64) < self.sample_rate;
        out[reading::CLIP] = if lately { 1.0 } else { 0.0 };
        true
    }

    fn curve_db_at(&self, freq_hz: f64) -> Option<f64> {
        // ⚠ The designs are current after any `settle`; a curve asked for between a control
        // move and the next block is computed fresh, never from a stale design.
        if self.designed == self.generation {
            Some(
                self.linear_db_at(freq_hz)
                    + self.params.get(program_eq::OUTPUT)
                    + self.auto_gain_db,
            )
        } else {
            let mut fresh = Self::new(self.params.spec());
            fresh.params = self.params.clone();
            fresh.sample_rate = self.sample_rate;
            fresh.identity = self.identity;
            fresh.redesign();
            Some(
                fresh.linear_db_at(freq_hz)
                    + fresh.params.get(program_eq::OUTPUT)
                    + fresh.auto_gain_db,
            )
        }
    }

    #[allow(clippy::too_many_lines)]
    fn process(&mut self, block: &mut Block<'_>) {
        if self.designed != self.generation {
            self.redesign();
        }
        let target = self.trim_target();
        self.trim.set(target);
        let colour = self.colour();
        let running = self.stage_running();
        let drive_db = self.params.get(program_eq::DRIVE);
        let drive = level::from_db(drive_db);
        // ⚠ The make-up amp's gain comes back out, so Drive is a *character* control rather than
        // a second output knob.
        let recover = 1.0 / drive;
        let mid_side = self.params.on(program_eq::MID_SIDE);
        let saturate_boosts = self.params.on(program_eq::BOOST_SATURATION);
        let hum = self.params.index_at(program_eq::HUM);
        let seed = block.context.seed;
        if self.noise_seed != Some(seed) {
            self.noise = [
                rng::stream(seed, "fx/program_eq/noise/l"),
                rng::stream(seed, "fx/program_eq/noise/r"),
            ];
            self.noise_seed = Some(seed);
        }

        let frames = block.frames();
        let [left, right] = &mut block.lanes;

        // ⛔ **Mid/side is a change of BASIS, not a mode of the filters.**
        if mid_side {
            for index in 0..frames {
                let mid = (left[index] + right[index]) * 0.5;
                let side = (left[index] - right[index]) * 0.5;
                left[index] = mid;
                right[index] = side;
            }
        }

        for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
            let design = &self.designs[channel];
            let sections = &mut self.sections[channel];
            let firsts = &mut self.firsts[channel];
            let tilt_trim = design.tilt_trim;
            if saturate_boosts {
                // ⛔ **What the boosts add, saturated; the cuts and the rest clean.** The cuts
                // first (a cascade of these sections commutes), then the boosts on a copy, and
                // the difference between the two softly limited and added back.
                for sample in lane.iter_mut() {
                    let mut signal = *sample;
                    for (slot, section) in sections.iter_mut().enumerate() {
                        if design.sections[slot].is_some() && !design.boosting[slot] {
                            signal = section.process(signal);
                        }
                    }
                    for (slot, first) in firsts.iter_mut().enumerate() {
                        if design.firsts[slot].is_some() {
                            signal = first.process(signal);
                        }
                    }
                    if tilt_trim != 1.0 {
                        signal *= tilt_trim;
                    }
                    let mut boosted = signal;
                    for (slot, section) in sections.iter_mut().enumerate() {
                        if design.sections[slot].is_some() && design.boosting[slot] {
                            boosted = section.process(boosted);
                        }
                    }
                    let added = boosted - signal;
                    *sample = signal + (1.5 * added).tanh() / 1.5;
                }
            } else {
                for sample in lane.iter_mut() {
                    let mut signal = *sample;
                    for (slot, section) in sections.iter_mut().enumerate() {
                        if design.sections[slot].is_some() {
                            signal = section.process(signal);
                        }
                    }
                    for (slot, first) in firsts.iter_mut().enumerate() {
                        if design.firsts[slot].is_some() {
                            signal = first.process(signal);
                        }
                    }
                    if tilt_trim != 1.0 {
                        signal *= tilt_trim;
                    }
                    *sample = signal;
                }
            }
            if !running {
                continue;
            }
            // ⛔ **The stage is oversampled and the filters are not**, because only the
            // nonlinearity makes harmonics that can fold.
            let taken = lane.len().min(self.scratch.len());
            self.scratch[..taken].copy_from_slice(&lane[..taken]);
            let stage = &mut self.stages[channel];
            let rate = self.stage_rate;
            if self.oversamplers[channel]
                .run(&mut self.scratch[..taken], |run| {
                    for sample in run.iter_mut() {
                        *sample = stage.process(colour, *sample * drive, &rate) * recover;
                    }
                })
                .is_err()
            {
                // ⚠ A block wider than the oversampler was prepared for runs unoversampled
                // rather than silently doing nothing — the fallback `drive/mod.rs` takes.
                for sample in &mut self.scratch[..taken] {
                    *sample = stage.process(colour, *sample * drive, &rate) * recover;
                }
            }
            lane[..taken].copy_from_slice(&self.scratch[..taken]);
            if colour.asymmetric() {
                for sample in lane.iter_mut() {
                    *sample = self.blockers[channel].process(*sample);
                }
            }
            if colour.transformer() {
                for sample in lane.iter_mut() {
                    *sample = self.transformer[channel].process(*sample);
                }
            }
        }

        if mid_side {
            for index in 0..frames {
                let mid = left[index];
                let side = right[index];
                left[index] = mid + side;
                right[index] = mid - side;
            }
        }

        // ── Hum and the supply's noise floor, while there is signal ──
        if hum > 0 {
            let mains = if hum == 1 { 50.0 } else { 60.0 };
            let step = mains / self.sample_rate;
            for index in 0..frames {
                let loudest = left[index].abs().max(right[index].abs());
                self.activity = if loudest > self.activity {
                    loudest
                } else {
                    (self.activity - loudest).mul_add(0.9999, loudest)
                };
                self.hum_phase = (self.hum_phase + step).fract();
                // ⛔ A hum nobody hears on a silent track: only while it plays.
                if self.activity > ALIVE {
                    let phase = core::f64::consts::TAU * self.hum_phase;
                    let buzz = HUM_LEVEL
                        * (phase.sin() + 0.5 * (2.0 * phase).sin() + 0.25 * (3.0 * phase).sin());
                    left[index] += buzz + self.noise[0].bipolar() * NOISE_LEVEL * 1.73;
                    right[index] += buzz + self.noise[1].bipolar() * NOISE_LEVEL * 1.73;
                }
            }
        }

        // ⛔ Per SAMPLE (CRD16) — see `EqDevice::process`.
        let trim_from = self.trim;
        for lane in [&mut *left, &mut *right] {
            let mut trim = trim_from;
            for sample in lane.iter_mut() {
                *sample *= trim.advance();
            }
            self.trim = trim;
        }

        // The output's peak, for the face's meter and its clip light.
        let mut loudest = 0.0_f64;
        for index in 0..frames {
            loudest = loudest.max(left[index].abs()).max(right[index].abs());
        }
        #[allow(clippy::cast_precision_loss)]
        let fall = level::from_db(-20.0 * frames as f64 / self.sample_rate);
        self.peak = (self.peak * fall).max(loudest);
        self.since_clip = if loudest > 1.0 {
            0
        } else {
            self.since_clip.saturating_add(frames)
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{measure_db_at, measure_latency, render_stereo, sine, GATE_RATE};

    // ─────────────────────────────────────────────────────────────────────
    // Wavelyne Program EQ
    // ─────────────────────────────────────────────────────────────────────

    /// An `Wavelyne Program EQ` prepared at the gate rate.
    fn program_eq_device() -> Box<dyn StockDevice> {
        registry::build("program_eq", 48_000.0, 512).expect("the program EQ is built")
    }

    /// One built with `controls` set, as the engine builds one.
    fn with(controls: &[(usize, f64)]) -> Box<dyn StockDevice> {
        registry::build_with("program_eq", controls, GATE_RATE, 512).expect("it builds")
    }

    #[test]
    fn the_program_eqs_control_indices_name_the_controls_the_registry_has() {
        let spec = registry::find("program_eq").expect("in the roster");
        for (index, id) in [
            (program_eq::LOW_BOOST, "low_boost"),
            (program_eq::LOW_CUT, "low_cut"),
            (program_eq::LOW_FREQ, "low_freq"),
            (program_eq::BANDWIDTH, "bandwidth"),
            (program_eq::HIGH_BOOST, "high_boost"),
            (program_eq::BOOST_BAND, "boost_band"),
            (program_eq::HIGH_CUT, "high_cut"),
            (program_eq::HIGH_CUT_FREQ, "high_cut_freq"),
            (program_eq::DRIVE, "drive"),
            (program_eq::MID_SIDE, "mid_side"),
            (program_eq::OUTPUT, "output"),
            (program_eq::EQ_IN, "eq_in"),
            (program_eq::STAGE, "stage"),
            (program_eq::HUM, "hum"),
            (program_eq::LOW_PEAK, "low_peak"),
            (program_eq::LOW_PEAK_FREQ, "low_peak_freq"),
            (program_eq::DIP, "dip"),
            (program_eq::DIP_FREQ, "dip_freq"),
            (program_eq::HIGH_PEAK, "high_peak"),
            (program_eq::HIGH_PEAK_FREQ, "high_peak_freq"),
            (program_eq::TONE_LOW, "tone_low"),
            (program_eq::TONE_LOW_FREQ, "tone_low_freq"),
            (program_eq::TONE_LOW_SHAPE, "tone_low_shape"),
            (program_eq::TONE_LOW_PHASE, "tone_low_phase"),
            (program_eq::TONE_MID, "tone_mid"),
            (program_eq::TONE_MID_FREQ, "tone_mid_freq"),
            (program_eq::TONE_MID_WIDTH, "tone_mid_width"),
            (program_eq::TONE_HIGH, "tone_high"),
            (program_eq::TONE_HIGH_FREQ, "tone_high_freq"),
            (program_eq::TONE_HIGH_SHAPE, "tone_high_shape"),
            (program_eq::TONE_CURVE, "tone_curve"),
            (program_eq::TONE_STEPS, "tone_steps"),
            (program_eq::AIR, "air"),
            (program_eq::AIR_FREQ, "air_freq"),
            (program_eq::TILT, "tilt"),
            (program_eq::TILT_MODE, "tilt_mode"),
            (program_eq::HIGH_PASS, "high_pass"),
            (program_eq::HIGH_PASS_SLOPE, "high_pass_slope"),
            (program_eq::LOW_PASS, "low_pass"),
            (program_eq::LOW_PASS_SLOPE, "low_pass_slope"),
            (program_eq::BOOST_SATURATION, "boost_saturation"),
            (program_eq::AUTO_GAIN, "auto_gain"),
            (program_eq::VARIATION, "variation"),
            (program_eq::SEED, "seed"),
        ] {
            assert_eq!(spec.params[index].id, id, "index {index}");
        }
        assert_eq!(spec.params.len(), COUNT);
    }

    #[test]
    fn the_selector_labels_name_the_frequencies_the_dsp_uses() {
        // ⛔ *"When two pieces of code can answer the same question, add a test that they
        // agree."* A panel that says 60 Hz and a filter that sits at 100 is a device nobody can
        // find by ear.
        let spec = registry::find("program_eq").expect("in the roster");
        let cases: [(usize, &[f64]); 8] = [
            (program_eq::LOW_FREQ, &PROGRAM_EQ_LOW_HZ),
            (program_eq::BOOST_BAND, &PROGRAM_EQ_BOOST_HZ),
            (program_eq::HIGH_CUT_FREQ, &PROGRAM_EQ_CUT_HZ),
            (program_eq::LOW_PEAK_FREQ, &LOW_PEAK_HZ),
            (program_eq::DIP_FREQ, &DIP_HZ),
            (program_eq::HIGH_PEAK_FREQ, &HIGH_PEAK_HZ),
            (program_eq::TONE_MID_FREQ, &TONE_MID_HZ),
            (program_eq::AIR_FREQ, &AIR_HZ),
        ];
        for (index, frequencies) in cases {
            let labels = spec.params[index].choices;
            assert_eq!(labels.len(), frequencies.len(), "index {index}");
            for (label, hertz) in labels.iter().zip(frequencies) {
                let spoken = if *hertz >= 1_000.0 {
                    format!("{} kHz", hertz / 1_000.0)
                } else {
                    format!("{hertz} Hz")
                };
                assert_eq!(*label, spoken, "index {index}");
            }
        }
    }

    #[test]
    fn the_low_boost_and_cut_interact_the_way_a_passive_network_does() {
        // ⛔⛔ **THE ACCEPTANCE CRITERION FOR THIS DEVICE**, from § 2: 6 dB of boost against
        // 6 dB of cut at 100 Hz gives a **+2.1 dB ±0.3** shelf lift with a **−1.4 dB ±0.2**
        // notch at 180 Hz. Two independent shelves at the same corner cancel exactly, which is a
        // device with two controls that do nothing when both are used.
        let device = with(&[
            (program_eq::LOW_FREQ, 3.0),
            (program_eq::LOW_BOOST, 6.0),
            (program_eq::LOW_CUT, 6.0),
        ]);
        let shelf = device.curve_db_at(30.0).expect("it draws a curve");
        assert!(
            (shelf - 2.1).abs() <= 0.3,
            "the shelf lifted {shelf:.3} dB where the spec asks for 2.1 ±0.3"
        );
        let notch = device.curve_db_at(180.0).expect("it draws a curve");
        assert!(
            (notch - -1.4).abs() <= 0.2,
            "the notch reached {notch:.3} dB where the spec asks for −1.4 ±0.2"
        );
    }

    /// ⛔⛔ **TASK-628's Verify: the boost-and-attenuate interaction against its circuit model.**
    ///
    /// The model, written here independently of the device: each leg's analog second-order
    /// shelf in the Laplace domain (`A·(S² + √A/Q·S + A)/(A·S² + √A/Q·S + 1)`, the boost at the
    /// corner with Bandwidth its damping, the cut 1.8 corners up), the cut's depth loaded by
    /// the boost leg through the resistive divider `ℓ = R_p / (R_p + κ·R_b)` with the boost
    /// leg's `R_b = R_p·(10^(B/20) − 1)`. Evaluated at `jω` in complex arithmetic, it is held
    /// against the curve the device draws AND the audio it plays, within 0.05 dB below 2 kHz,
    /// over every corner and a grid of boost, cut and Bandwidth. ⚠ It also pins the loading
    /// itself: the cut alone reaches its knob's depth, and with boost it reaches `ℓ` of it.
    #[test]
    fn the_boost_and_cut_interaction_is_its_circuit_model() {
        fn shelf(f: f64, corner: f64, q: f64, db: f64) -> Complex {
            let a = level::from_db(db / 2.0);
            let s = Complex::new(0.0, f / corner);
            let root = a.sqrt();
            let num = s * s + s * (root / q) + Complex::new(a, 0.0);
            let den = s * s * a + s * (root / q) + Complex::ONE;
            (num / den) * a
        }
        fn model_db(f: f64, corner: f64, q: f64, boost: f64, cut: f64) -> f64 {
            let r_p = 1.0;
            let r_b = r_p * (level::from_db(boost) - 1.0);
            let loading = r_p / (r_p + PROGRAM_EQ_LOADING_KAPPA * r_b);
            let h = shelf(f, corner, q, boost)
                * shelf(
                    f,
                    corner * PROGRAM_EQ_CUT_SPREAD,
                    PROGRAM_EQ_FLAT_Q,
                    -cut * loading,
                );
            level::to_db(h.abs())
        }
        let mut checked = 0;
        for (corner_index, corner) in PROGRAM_EQ_LOW_HZ.iter().enumerate() {
            for (boost, cut, q) in [
                (6.0, 6.0, 0.7),
                (10.0, 4.0, 0.7),
                (14.0, 14.0, 1.5),
                // ⛔ M12: the knobs' new reach, 18 dB each.
                (18.0, 18.0, 0.7),
                (0.0, 18.0, 1.0),
                (0.0, 8.0, 0.7),
                (8.0, 0.0, 0.4),
                (4.0, 12.0, 2.5),
            ] {
                #[allow(clippy::cast_precision_loss)]
                let mut device = with(&[
                    (program_eq::LOW_FREQ, corner_index as f64),
                    (program_eq::LOW_BOOST, boost),
                    (program_eq::LOW_CUT, cut),
                    (program_eq::BANDWIDTH, q),
                ]);
                for f in [
                    15.0, 25.0, 40.0, 63.0, 100.0, 160.0, 250.0, 500.0, 1_000.0, 2_000.0,
                ] {
                    let model = model_db(f, *corner, q, boost, cut);
                    let drawn = device.curve_db_at(f).expect("it draws");
                    assert!(
                        (drawn - model).abs() < 0.05,
                        "{corner} Hz, boost {boost}, cut {cut}, Q {q}: at {f} Hz the model says \
                         {model:.3} dB and the device draws {drawn:.3}"
                    );
                    checked += 1;
                }
                // And what it plays, at two points — each on a whole number of cycles of the
                // half `measure_db_at` reads (16 384 samples), so a correlation over it is exact.
                let bin = GATE_RATE / 16_384.0;
                for f in [*corner * 0.7, *corner * 2.0] {
                    let f = (f / bin).round().max(4.0) * bin;
                    let measured = measure_db_at(device.as_mut(), f, GATE_RATE);
                    let model = model_db(f, *corner, q, boost, cut);
                    assert!(
                        (measured - model).abs() < 0.1,
                        "{corner} Hz, boost {boost}, cut {cut}: at {f:.0} Hz it plays \
                         {measured:.3} dB against the model's {model:.3}"
                    );
                }
            }
        }
        assert!(checked > 200);
        // ⛔ The loading: alone, a cut is its knob's depth; under 6 dB of boost it keeps 0.65.
        assert!((cut_loading(0.0) - 1.0).abs() < 1e-12);
        assert!(
            (cut_loading(6.0) - 0.65).abs() < 0.001,
            "{}",
            cut_loading(6.0)
        );
        let alone = with(&[(program_eq::LOW_FREQ, 3.0), (program_eq::LOW_CUT, 8.0)]);
        let deep = alone.curve_db_at(15.0).expect("it draws");
        assert!(
            (deep - -8.0).abs() < 0.1,
            "a cut alone reached {deep:.2} dB of its 8"
        );
    }

    #[test]
    fn the_curve_program_eq_draws_is_the_curve_program_eq_applies() {
        // ⛔ Gate 8, made structural, across every linear section of the raised device. ⚠ The
        // make-up stage clean and undriven: a nonlinearity has no single magnitude response.
        let device = with(&[
            (program_eq::LOW_FREQ, 3.0),
            (program_eq::LOW_BOOST, 8.0),
            (program_eq::LOW_CUT, 4.0),
            (program_eq::HIGH_BOOST, 5.0),
            (program_eq::HIGH_CUT, 3.0),
            (program_eq::LOW_PEAK, 4.0),
            (program_eq::DIP, 5.0),
            (program_eq::DIP_FREQ, 7.0),
            (program_eq::HIGH_PEAK, 3.0),
            (program_eq::TONE_LOW, -6.0),
            (program_eq::TONE_MID, 4.0),
            (program_eq::TONE_HIGH, 5.0),
            (program_eq::TONE_LOW_PHASE, 1.0),
            (program_eq::AIR, 6.0),
            (program_eq::TILT, 2.0),
            (program_eq::HIGH_PASS, 30.0),
            (program_eq::LOW_PASS, 18_000.0),
        ]);
        for probe in [40.0, 100.0, 250.0, 1_000.0, 2_500.0, 6_000.0, 10_000.0] {
            let drawn = device.curve_db_at(probe).expect("it draws a curve");
            let mut measured_device = program_eq_device();
            for index in 0..COUNT {
                measured_device.set_param(index, device.param(index));
            }
            measured_device.settle();
            let measured = measure_db_at(measured_device.as_mut(), probe, 48_000.0);
            assert!(
                (drawn - measured).abs() < 0.25,
                "at {probe} Hz the panel draws {drawn:.3} dB and the audio does {measured:.3} dB"
            );
        }
    }

    #[test]
    fn program_eq_declares_no_latency_until_its_stage_runs() {
        // ⛔ **Two answers, and both have to be right.**
        let mut device = program_eq_device();
        assert_eq!(device.latency_samples(), 0);
        assert_eq!(measure_latency(device.as_mut(), 4_096), Some(0));
        for (index, value) in [(program_eq::DRIVE, 6.0), (program_eq::STAGE, 1.0)] {
            let mut device = with(&[(index, value)]);
            let declared = device.latency_samples() as usize;
            assert!(declared > 0, "the stage declared no latency");
            let measured = measure_latency(device.as_mut(), 4_096).expect("an impulse came out");
            assert!(
                measured.abs_diff(declared) <= 1,
                "declared {declared} and measured {measured}"
            );
        }
    }

    #[test]
    fn at_its_defaults_the_program_eq_is_bit_identical() {
        // ⛔ Old projects sound as they did: at its defaults every new section is out of the
        // path and the original four are 0 dB sections, which hand their samples back exactly.
        let left = sine(220.0, 0.4, 4_096, GATE_RATE);
        let right = sine(3_100.0, 0.3, 4_096, GATE_RATE);
        let mut device = program_eq_device();
        let (out_left, out_right) = render_stereo(device.as_mut(), &left, &right, 64);
        assert_eq!(out_left, left);
        assert_eq!(out_right, right);
    }

    #[test]
    fn mid_side_processing_leaves_the_sides_where_they_were() {
        let left = sine(400.0, 0.4, 4_096, GATE_RATE);
        let right = sine(1_700.0, 0.25, 4_096, GATE_RATE);
        let mut device = with(&[(program_eq::MID_SIDE, 1.0)]);
        let (out_left, out_right) = render_stereo(device.as_mut(), &left, &right, 128);
        for (got, want) in out_left
            .iter()
            .zip(&left)
            .chain(out_right.iter().zip(&right))
        {
            assert!(
                (got - want).abs() < 1e-9,
                "came back {got} rather than {want}"
            );
        }
    }

    #[test]
    fn the_program_eqs_two_channels_do_not_share_an_oversampler() {
        let tone = sine(300.0, 0.6, 8_192, GATE_RATE);
        let quiet = vec![0.0_f64; 8_192];
        for stage in 0..10 {
            #[allow(clippy::cast_precision_loss)]
            let mut device = with(&[(program_eq::DRIVE, 9.0), (program_eq::STAGE, stage as f64)]);
            let (left, right) = render_stereo(device.as_mut(), &tone, &quiet, 128);
            let leaked = right.iter().fold(0.0_f64, |acc, s| acc.max(s.abs()));
            let passed = left.iter().fold(0.0_f64, |acc, s| acc.max(s.abs()));
            assert!(
                passed > 0.2,
                "colour {stage}: the tone did not come through: {passed}"
            );
            assert!(
                leaked < 1e-9,
                "colour {stage}: the channels share state: {leaked}"
            );
        }
    }

    /// ⛔ **The mid program section**: each peak and the dip land where their selectors say,
    /// by about the depth their knobs say.
    #[test]
    fn the_mid_program_section_peaks_and_dips_where_it_says() {
        for (gain_index, freq_index, choice, hz, gain, sign) in [
            (
                program_eq::LOW_PEAK,
                program_eq::LOW_PEAK_FREQ,
                1.0,
                300.0,
                8.0,
                1.0,
            ),
            (
                program_eq::DIP,
                program_eq::DIP_FREQ,
                8.0,
                4_000.0,
                6.0,
                -1.0,
            ),
            (
                program_eq::HIGH_PEAK,
                program_eq::HIGH_PEAK_FREQ,
                4.0,
                5_000.0,
                10.0,
                1.0,
            ),
        ] {
            let device = with(&[(gain_index, gain), (freq_index, choice)]);
            let at = device.curve_db_at(hz).expect("it draws");
            assert!((at - sign * gain).abs() < 0.05, "{hz} Hz drew {at:.2}");
            let octave_off = device.curve_db_at(hz * 4.0).expect("it draws");
            assert!(
                octave_off.abs() < at.abs() * 0.5,
                "{hz}: two octaves up it drew {octave_off:.2}"
            );
        }
    }

    /// ⛔ **The broadcast curves**: on the module's family a low cut is a shelf (flat far below)
    /// and a low boost a bell (back toward 0 dB far below); a high cut is a gentle slope.
    #[test]
    fn the_broadcast_family_cuts_with_shelves_and_boosts_with_bells() {
        let cut = with(&[
            (program_eq::TONE_LOW, -9.0),
            (program_eq::TONE_LOW_FREQ, 100.0),
        ]);
        let boost = with(&[
            (program_eq::TONE_LOW, 9.0),
            (program_eq::TONE_LOW_FREQ, 100.0),
        ]);
        let deep_cut = cut.curve_db_at(15.0).expect("draws");
        let deep_boost = boost.curve_db_at(15.0).expect("draws");
        assert!(
            (deep_cut - -9.0).abs() < 0.5,
            "a low cut far below read {deep_cut:.2}"
        );
        assert!(
            deep_boost < 5.0,
            "a low boost far below read {deep_boost:.2}: not a bell"
        );
        assert!((boost.curve_db_at(100.0).expect("draws") - 9.0).abs() < 0.1);
    }

    /// ⛔ **The broadcast mid's proportional Q**: wide near 0 dB, focused at the extremes — the
    /// half-gain bandwidth narrows as the gain rises.
    #[test]
    fn the_broadcast_mid_narrows_as_its_gain_rises() {
        let mut widths = Vec::new();
        for gain in [2.0, 6.0, 12.0] {
            let device = with(&[
                (program_eq::TONE_MID, gain),
                (program_eq::TONE_MID_FREQ, 1.0),
            ]);
            // Octaves either side of 1 kHz where the curve falls to half its peak's decibels.
            let mut up = 1_000.0;
            while device.curve_db_at(up).expect("draws") > gain / 2.0 {
                up *= 1.01;
            }
            widths.push(2.0 * (up / 1_000.0).log2());
        }
        assert!(widths[0] > widths[1] && widths[1] > widths[2], "{widths:?}");
    }

    /// ⛔ **The six families are six curves**: the same gains draw six different curves.
    ///
    /// ⚠ Read at two settings, a cut and a boost of the mid: a family whose mid Q falls with the
    /// gain (the inverse) and one whose Q rises with it (the one proportional law,
    /// `q · 10^(|g| / 40)`) must cross at one gain — near 5 dB on these Qs — and draw alike there
    /// alone; two settings on either side tell every family apart.
    #[test]
    fn each_tone_family_draws_its_own_curve() {
        let mut curves: Vec<Vec<f64>> = Vec::new();
        for family in 0..6 {
            let mut curve: Vec<f64> = Vec::new();
            for mid in [-5.0, 9.0] {
                #[allow(clippy::cast_precision_loss)]
                let device = with(&[
                    (program_eq::TONE_CURVE, family as f64),
                    (program_eq::TONE_LOW, 6.0),
                    (program_eq::TONE_MID, mid),
                    (program_eq::TONE_HIGH, 4.0),
                ]);
                curve.extend(
                    [40.0, 150.0, 600.0, 1_000.0, 1_700.0, 5_000.0, 12_000.0]
                        .iter()
                        .map(|f| device.curve_db_at(*f).expect("draws")),
                );
            }
            for other in &curves {
                let apart = curve
                    .iter()
                    .zip(other)
                    .fold(0.0_f64, |most, (a, b)| most.max((a - b).abs()));
                assert!(apart > 0.3, "family {family} draws another family's curve");
            }
            curves.push(curve);
        }
    }

    /// ⛔ **Steps**: stepped, a tone gain lands on the hardware's 3 dB (low, high) or 2 dB
    /// (mid) steps; continuous, where the knob is.
    #[test]
    fn stepped_tone_gains_land_on_the_hardwares_steps() {
        let stepped = with(&[
            (program_eq::TONE_STEPS, 1.0),
            (program_eq::TONE_MID, 4.7),
            (program_eq::TONE_MID_FREQ, 1.0),
        ]);
        let at = stepped.curve_db_at(1_000.0).expect("draws");
        assert!((at - 4.0).abs() < 0.05, "a stepped 4.7 dB drew {at:.2}");
        let smooth = with(&[
            (program_eq::TONE_MID, 4.7),
            (program_eq::TONE_MID_FREQ, 1.0),
        ]);
        let at = smooth.curve_db_at(1_000.0).expect("draws");
        assert!((at - 4.7).abs() < 0.05, "a continuous 4.7 dB drew {at:.2}");
    }

    /// ⛔ **The air shelf** lifts the top and leaves the low end, more at a lower corner; the
    /// 40 kHz one still rises across the audible top.
    #[test]
    fn the_air_shelf_lifts_the_top_alone() {
        for (choice, at_16k_min) in [(0.0, 5.0), (1.0, 3.0), (2.0, 1.0)] {
            let device = with(&[(program_eq::AIR, 8.0), (program_eq::AIR_FREQ, choice)]);
            let low = device.curve_db_at(200.0).expect("draws");
            let top = device.curve_db_at(16_000.0).expect("draws");
            assert!(low.abs() < 0.2, "air {choice}: 200 Hz moved {low:.2}");
            assert!(top > at_16k_min, "air {choice}: 16 kHz rose only {top:.2}");
        }
    }

    /// ⛔ **The tilt is dB per decade about 1 kHz**: +3 dB/decade is about +6 dB at 100 Hz to
    /// 10 kHz's other end, 0 dB at the pivot; V lifts both ends.
    #[test]
    fn the_tilt_turns_about_one_kilohertz() {
        let device = with(&[(program_eq::TILT, 3.0)]);
        let pivot = device.curve_db_at(1_000.0).expect("draws");
        let low = device.curve_db_at(100.0).expect("draws");
        let high = device.curve_db_at(10_000.0).expect("draws");
        assert!(pivot.abs() < 0.01, "the pivot moved {pivot:.3}");
        assert!(
            (high - low - 6.0).abs() < 1.5,
            "two decades moved {:.2}",
            high - low
        );
        let v = with(&[(program_eq::TILT, 3.0), (program_eq::TILT_MODE, 1.0)]);
        assert!(v.curve_db_at(100.0).expect("draws") > 1.0);
        assert!(v.curve_db_at(10_000.0).expect("draws") > 1.0);
        assert!(v.curve_db_at(1_000.0).expect("draws").abs() < 0.01);
    }

    /// ⛔ **The filters**: off at their end stops; 18 dB/oct is three octaves' worth of slope,
    /// 12 with a bump lifts an octave above; the low-pass at 12 and 6.
    #[test]
    fn the_filters_cut_at_their_slopes() {
        let slope = |device: &dyn StockDevice, a: f64, b: f64| {
            device.curve_db_at(a).expect("draws") - device.curve_db_at(b).expect("draws")
        };
        let hp18 = with(&[(program_eq::HIGH_PASS, 400.0)]);
        let fall = slope(hp18.as_ref(), 100.0, 50.0);
        assert!(
            (fall - 18.0).abs() < 1.0,
            "18 dB/oct fell {fall:.2} an octave down"
        );
        let hp12 = with(&[
            (program_eq::HIGH_PASS, 400.0),
            (program_eq::HIGH_PASS_SLOPE, 1.0),
        ]);
        let fall = slope(hp12.as_ref(), 100.0, 50.0);
        assert!((fall - 12.0).abs() < 1.0, "12 dB/oct fell {fall:.2}");
        assert!(
            hp12.curve_db_at(800.0).expect("draws") > 0.5,
            "no bump an octave above"
        );
        let lp6 = with(&[
            (program_eq::LOW_PASS, 3_000.0),
            (program_eq::LOW_PASS_SLOPE, 1.0),
        ]);
        let fall = slope(lp6.as_ref(), 12_000.0, 6_000.0).abs();
        assert!((fall - 6.0).abs() < 1.5, "6 dB/oct fell {fall:.2}");
    }

    /// ⛔ **EQ In takes the curves out and leaves the stage in**: the tube colour's harmonics
    /// stay, the boost goes.
    #[test]
    fn eq_out_keeps_the_make_up_stage() {
        let out = with(&[
            (program_eq::EQ_IN, 0.0),
            (program_eq::LOW_BOOST, 10.0),
            (program_eq::STAGE, 1.0),
            (program_eq::DRIVE, 12.0),
        ]);
        assert!(
            out.curve_db_at(40.0).expect("draws").abs() < 0.1,
            "the boost stayed in"
        );
        let mut out = out;
        let tone = sine(200.0, 0.5, 48_000, GATE_RATE);
        let (left, _) = render_stereo(out.as_mut(), &tone, &tone, 480);
        let second = crate::testing::magnitude_at(&left[24_000..], 400.0, GATE_RATE);
        assert!(
            second > 1e-3,
            "the tube stage's second harmonic is gone: {second:e}"
        );
    }

    /// ⛔ **The tube colour makes even harmonics; the transistor colour odd ones** — the two
    /// stages' characters, measured on a sine.
    #[test]
    fn the_tube_is_even_and_the_transistor_odd() {
        // ⚠ At a working level, not slammed: hit hard, every curve's clipping is odd.
        let tone = sine(200.0, 0.25, 48_000, GATE_RATE);
        let harmonics = |stage: f64| {
            let mut device = with(&[(program_eq::STAGE, stage)]);
            let (left, _) = render_stereo(device.as_mut(), &tone, &tone, 480);
            let tail = &left[24_000..];
            (
                crate::testing::magnitude_at(tail, 400.0, GATE_RATE),
                crate::testing::magnitude_at(tail, 600.0, GATE_RATE),
            )
        };
        let (tube_2, tube_3) = harmonics(1.0);
        let (transistor_2, transistor_3) = harmonics(2.0);
        assert!(tube_2 > tube_3, "the tube: 2nd {tube_2:e}, 3rd {tube_3:e}");
        assert!(
            transistor_3 > 10.0 * transistor_2,
            "the transistor: 2nd {transistor_2:e}, 3rd {transistor_3:e}"
        );
    }

    /// ⛔ **Every colour is unity at small signals** (its drawn curve is the EQ's) and makes
    /// harmonics when hit — ten colours, ten characters.
    #[test]
    fn every_colour_is_clean_when_quiet_and_coloured_when_hit() {
        for stage in 1..10 {
            #[allow(clippy::cast_precision_loss)]
            let mut quiet = with(&[(program_eq::STAGE, stage as f64)]);
            // ⚠ The drawn curve carries the tube's lift at rest and the transformer's loss; the
            // nonlinear part must add nothing to it.
            let expected = quiet.curve_db_at(1_000.0).expect("it draws");
            let db = crate::testing::measure_db_at_level(quiet.as_mut(), 1_000.0, GATE_RATE, -60.0);
            assert!(
                (db - expected).abs() < 0.05,
                "colour {stage} played a quiet tone at {db:.3} dB where it draws {expected:.3}"
            );
            #[allow(clippy::cast_precision_loss)]
            let mut hit = with(&[(program_eq::STAGE, stage as f64), (program_eq::DRIVE, 12.0)]);
            let tone = sine(1_000.0, 0.8, 48_000, GATE_RATE);
            let (left, _) = render_stereo(hit.as_mut(), &tone, &tone, 480);
            let tail = &left[24_000..];
            let harmonics: f64 = [2_000.0, 3_000.0, 4_000.0, 5_000.0]
                .iter()
                .map(|h| crate::testing::magnitude_at(tail, *h, GATE_RATE))
                .sum();
            assert!(
                harmonics > 1e-3,
                "colour {stage} made no harmonics: {harmonics:e}"
            );
        }
    }

    /// ⛔ **The tube colour's network at rest and its transformer**: the transformer's loss is
    /// about half a decibel at 20 kHz and a tenth at 10 kHz; the network's lift at rest moves
    /// with the low corner selected, and goes with the EQ when EQ In is off.
    #[test]
    fn the_tube_colours_network_lifts_the_top_and_its_transformer_rolls_it_off() {
        let transformer = with(&[(program_eq::STAGE, 7.0)]);
        let at_20k = transformer.curve_db_at(20_000.0).expect("draws");
        let at_10k = transformer.curve_db_at(10_000.0).expect("draws");
        assert!(
            (at_20k - -0.5).abs() < 0.1,
            "the loss at 20 kHz: {at_20k:.3}"
        );
        assert!(
            (-0.15..0.0).contains(&at_10k),
            "the loss at 10 kHz: {at_10k:.3}"
        );
        let lifts: Vec<f64> = (0..4)
            .map(|corner| {
                with(&[
                    (program_eq::STAGE, 1.0),
                    (program_eq::LOW_FREQ, f64::from(corner)),
                ])
                .curve_db_at(14_000.0)
                .expect("draws")
            })
            .collect();
        assert!(lifts.windows(2).all(|w| w[1] > w[0]), "{lifts:?}");
        assert!(lifts[3] - lifts[0] > 0.3, "{lifts:?}");
        let out = with(&[(program_eq::STAGE, 1.0), (program_eq::EQ_IN, 0.0)]);
        let bare = out.curve_db_at(14_000.0).expect("draws");
        let loss = with(&[(program_eq::STAGE, 7.0)])
            .curve_db_at(14_000.0)
            .expect("draws");
        assert!(
            (bare - loss).abs() < 1e-9,
            "EQ out kept the lift at rest: {bare} vs {loss}"
        );
    }

    /// ⛔ **Drive is character, not level**: driven 12 dB into each stage, a quiet tone comes
    /// out within half a decibel of where it went in.
    #[test]
    fn drive_colours_without_getting_louder() {
        let tone = sine(1_000.0, 0.05, 48_000, GATE_RATE);
        for stage in [0.0, 1.0, 2.0, 4.0] {
            let mut device = with(&[(program_eq::STAGE, stage), (program_eq::DRIVE, 12.0)]);
            let (left, _) = render_stereo(device.as_mut(), &tone, &tone, 480);
            let level = crate::testing::magnitude_at(&left[24_000..], 1_000.0, GATE_RATE);
            let db = 20.0 * (level / 0.05).log10();
            assert!(db.abs() < 0.5, "colour {stage} moved the level {db:.2} dB");
        }
    }

    /// ⛔ **Boost Saturation colours what the boosts add and leaves a cut clean**: with only a
    /// cut, nothing changes; with a boost hit hard, harmonics appear.
    #[test]
    fn boost_saturation_colours_the_boosts_only() {
        let tone = sine(100.0, 0.5, 48_000, GATE_RATE);
        let render = |controls: &[(usize, f64)]| {
            let mut device = with(controls);
            render_stereo(device.as_mut(), &tone, &tone, 480).0
        };
        let cut_clean = render(&[(program_eq::LOW_CUT, 8.0)]);
        let cut_saturated = render(&[
            (program_eq::LOW_CUT, 8.0),
            (program_eq::BOOST_SATURATION, 1.0),
        ]);
        for (a, b) in cut_clean.iter().zip(&cut_saturated).skip(24_000) {
            assert!((a - b).abs() < 1e-9, "a cut alone was coloured");
        }
        let boosted = render(&[
            (program_eq::LOW_BOOST, 14.0),
            (program_eq::BOOST_SATURATION, 1.0),
        ]);
        let third = crate::testing::magnitude_at(&boosted[24_000..], 300.0, GATE_RATE);
        assert!(third > 1e-3, "a hard boost was not coloured: {third:e}");
    }

    /// ⛔ **Auto gain takes the curve's own loudness change back out**.
    #[test]
    fn auto_gain_holds_the_level() {
        let loud = with(&[(program_eq::LOW_BOOST, 10.0), (program_eq::AIR, 8.0)]);
        let held = with(&[
            (program_eq::LOW_BOOST, 10.0),
            (program_eq::AIR, 8.0),
            (program_eq::AUTO_GAIN, 1.0),
        ]);
        let mean = |device: &dyn StockDevice| {
            (0..24)
                .map(|i| {
                    let hz = 30.0 * (16_000.0_f64 / 30.0).powf(f64::from(i) / 23.0);
                    device.curve_db_at(hz).expect("draws")
                })
                .sum::<f64>()
                / 24.0
        };
        assert!(mean(loud.as_ref()) > 2.0);
        assert!(
            mean(held.as_ref()).abs() < 0.01,
            "auto gain left {:.3}",
            mean(held.as_ref())
        );
        let mut out = [0.0_f32; READINGS];
        assert!(held.readings(&mut out));
        assert!(out[reading::AUTO_GAIN] < -2.0, "{out:?}");
    }

    /// ⛔ **The seeded variation (D5)**: dual mono gives two channels that differ by a little,
    /// the same every render; a new Seed another pair; off, the channels match.
    #[test]
    fn the_seeded_variation_is_a_little_and_the_same_every_time() {
        let x = sine(1_000.0, 0.3, 16_384, GATE_RATE);
        let controls = [
            (program_eq::HIGH_BOOST, 6.0),
            (program_eq::BOOST_BAND, 0.0),
            (program_eq::VARIATION, 1.0),
            (program_eq::SEED, 7.0),
        ];
        let render = |controls: &[(usize, f64)]| {
            let mut device = with(controls);
            render_stereo(device.as_mut(), &x, &x, 256)
        };
        let (a_l, a_r) = render(&controls);
        let (b_l, b_r) = render(&controls);
        assert_eq!((a_l.clone(), a_r.clone()), (b_l, b_r), "two renders differ");
        let apart = a_l
            .iter()
            .zip(&a_r)
            .fold(0.0_f64, |most, (l, r)| most.max((l - r).abs()));
        assert!(
            (1e-5..0.05).contains(&apart),
            "the two channels differ by {apart}"
        );
        let mut other = controls;
        other[3].1 = 8.0;
        let (c_l, _) = render(&other);
        assert_ne!(a_l, c_l, "another seed is the same variation");
        let (d_l, d_r) = render(&controls[..2]);
        assert_eq!(d_l, d_r, "with the variation off the channels differ");
    }

    /// ⛔ **Seed's Auto is the instance's own** (`StockDevice::set_identity`): two instances in
    /// Dual Mono differ, one instance built again from its identity is the same; a seed chosen
    /// outranks it; with no identity Auto is seed 0, as before.
    #[test]
    fn seeds_auto_is_the_instances_own() {
        let x = sine(1_000.0, 0.3, 8_192, GATE_RATE);
        let controls = [
            (program_eq::HIGH_BOOST, 6.0),
            (program_eq::BOOST_BAND, 0.0),
            (program_eq::VARIATION, 1.0),
        ];
        let render = |identity: Option<[u8; 16]>, extra: &[(usize, f64)]| {
            let mut all = controls.to_vec();
            all.extend_from_slice(extra);
            let mut device = with(&all);
            if let Some(identity) = identity {
                device.set_identity(identity);
            }
            render_stereo(device.as_mut(), &x, &x, 256)
        };
        assert_eq!(
            with(&[]).param(program_eq::SEED),
            0.0,
            "Auto is not the default"
        );
        let (a, b) = ([3_u8; 16], [4_u8; 16]);
        let first = render(Some(a), &[]);
        assert_eq!(
            first,
            render(Some(a), &[]),
            "one identity rendered twice differs"
        );
        assert_ne!(
            first.0,
            render(Some(b), &[]).0,
            "two identities, one variation"
        );
        assert_eq!(
            render(Some(a), &[(program_eq::SEED, 7.0)]),
            render(None, &[(program_eq::SEED, 7.0)]),
            "a chosen seed moved with the identity"
        );
        assert_eq!(
            render(None, &[]),
            render(None, &[(program_eq::SEED, 0.0)]),
            "with no identity Auto is not seed 0"
        );
    }

    /// ⛔ **M12 (TASK-628): the program section's four knobs reach about 18 dB**, as the
    /// passive program EQ's do — the boost and the cuts stopped at 14 before M12 (a value saved
    /// then loads as it was; an automation lane is the coordinator's to move).
    #[test]
    fn the_program_sections_knobs_reach_eighteen_decibels() {
        let spec = registry::find("program_eq").expect("in the roster");
        for index in [
            program_eq::LOW_BOOST,
            program_eq::LOW_CUT,
            program_eq::HIGH_BOOST,
            program_eq::HIGH_CUT,
        ] {
            assert_eq!(spec.params[index].max, 18.0, "{}", spec.params[index].id);
        }
        let high = with(&[
            (program_eq::HIGH_BOOST, 18.0),
            (program_eq::BOOST_BAND, 4.0),
        ]);
        let peak = high.curve_db_at(10_000.0).expect("draws");
        assert!(
            (peak - 18.0).abs() < 0.1,
            "the high boost reached {peak:.2}"
        );
        let low = with(&[(program_eq::LOW_FREQ, 3.0), (program_eq::LOW_BOOST, 18.0)]);
        let deep = low.curve_db_at(10.0).expect("draws");
        assert!((deep - 18.0).abs() < 0.5, "the low boost reached {deep:.2}");
    }

    /// ⛔ **Hum and hiss only while the track plays**, at the levels written down.
    #[test]
    fn hum_plays_only_under_signal() {
        let silence = vec![0.0; 9_600];
        let mut device = with(&[(program_eq::HUM, 1.0)]);
        let (l, r) = render_stereo(device.as_mut(), &silence, &silence, 480);
        assert!(
            l.iter().chain(&r).all(|x| *x == 0.0),
            "a silent track hummed"
        );
        let tone = sine(1_000.0, 0.1, 48_000, GATE_RATE);
        let (l, _) = render_stereo(device.as_mut(), &tone, &tone, 480);
        let hum = crate::testing::magnitude_at(&l[24_000..], 50.0, GATE_RATE);
        assert!((1e-5..1e-4).contains(&hum), "the 50 Hz hum read {hum:e}");
    }

    /// ⛔ **The order written down**: the make-up stage after the EQ — the same EQ boost into a
    /// driven stage is compressed by it (the stage sees the boosted level).
    #[test]
    fn the_sections_run_in_the_order_written_down() {
        let tone = sine(80.0, 0.4, 48_000, GATE_RATE);
        let level_of = |controls: &[(usize, f64)]| {
            let mut device = with(controls);
            let (l, _) = render_stereo(device.as_mut(), &tone, &tone, 480);
            crate::testing::magnitude_at(&l[24_000..], 80.0, GATE_RATE)
        };
        let boosted = level_of(&[(program_eq::LOW_BOOST, 12.0), (program_eq::LOW_FREQ, 3.0)]);
        let driven = level_of(&[
            (program_eq::LOW_BOOST, 12.0),
            (program_eq::LOW_FREQ, 3.0),
            (program_eq::STAGE, 2.0),
            (program_eq::DRIVE, 12.0),
        ]);
        assert!(
            driven < boosted * 0.9,
            "the stage did not see the boost: {driven} vs {boosted}"
        );
    }

    #[test]
    fn the_output_meter_reads_its_peak_and_its_clip() {
        let tone = sine(1_000.0, 0.5, 9_600, GATE_RATE);
        let mut device = with(&[(program_eq::OUTPUT, 9.0)]);
        let _ = render_stereo(device.as_mut(), &tone, &tone, 480);
        let mut out = [0.0_f32; READINGS];
        assert!(device.readings(&mut out));
        assert!(out[reading::PEAK] > 2.0, "{out:?}");
        assert!((out[reading::CLIP] - 1.0).abs() < f32::EPSILON, "{out:?}");
    }
}
