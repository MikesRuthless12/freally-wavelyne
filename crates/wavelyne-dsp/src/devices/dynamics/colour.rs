//! ⛔ **The colours the compressors put on what they compress** — TASK-622's character section
//! and each circuit's own drive, TASK-623's analogue switch and even-harmonic colours.
//!
//! ⚠ **Built on the crate's one nonlinearity**, [`crate::shaper::Shaper`] (antiderivative
//! anti-aliased), its one DC blocker and its one one-pole: never a second saturator. Every
//! curve is level-compensated (`f(x·drive) / drive`, its small-signal slope one), so Drive
//! changes how hard the colour is pushed and not how loud the device is.
//!
//! ⛔ **Silence stays silence.** A biased curve has its resting value taken off, and the noise
//! and hum ride on what is passing through (as `Wavelyne Tape Echo`'s hiss does): a silent
//! track never hisses.

use crate::filter::{DcBlocker, OnePole};
use crate::level;
use crate::rng;
use crate::shaper::{Curve, Shaper};

/// ⛔ The Character selector's choices, in order — pinned to the registry's by a test.
#[cfg(test)]
pub(super) const CHARACTERS: [&str; 6] = ["Off", "Circuit", "Warmth", "Valve", "Grit", "Sheen"];

/// ⛔ The Circuit Noise selector's choices, in order — pinned to the registry's by a test.
#[cfg(test)]
pub(super) const NOISES: [&str; 4] = ["Off", "Hiss", "Hiss and 50 Hz Hum", "Hiss and 60 Hz Hum"];

/// What one colour stage does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ColourMode {
    /// Nothing: the signal passes to the bit.
    Off,
    /// A curve, pushed with a bias (even harmonics) or without (odd only).
    Shape {
        /// Which curve.
        curve: Curve,
        /// Its bias.
        bias: f64,
    },
    /// The top end alone saturated — bright.
    Sheen,
    /// The low end saturated more the deeper the compression goes.
    Warmth,
}

/// ⛔ **Each circuit's own colour** — TASK-622's *drive per circuit*.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CircuitVoice {
    /// A VCA bus channel: its hot input clips.
    Vca,
    /// An optical cell into a tube stage.
    OptoTube,
    /// A solid-state optical leveller: a hint of distortion.
    OptoSolid,
    /// The earlier FET revision: grittier.
    FetEarly,
    /// The later FET revision: cleaner.
    FetLate,
    /// A variable-mu tube stage: driven hard, its tubes clip and cap the compression.
    Tube,
    /// Every other style: a gentle, clean shoulder.
    Clean,
}

impl CircuitVoice {
    /// ⛔ The curve and bias the circuit pushes through.
    #[must_use]
    pub(super) const fn mode(self) -> ColourMode {
        let (curve, bias) = match self {
            Self::Vca => (Curve::Cubic, 0.0),
            Self::OptoTube => (Curve::Tanh, 0.15),
            Self::OptoSolid => (Curve::Tanh, 0.05),
            Self::FetEarly => (Curve::Arctan, 0.2),
            Self::FetLate => (Curve::Arctan, 0.08),
            Self::Tube => (Curve::Tanh, 0.0),
            Self::Clean => (Curve::Tanh, 0.02),
        };
        ColourMode::Shape { curve, bias }
    }
}

/// ⛔ The mode a Character choice (index into [`CHARACTERS`]) asks for, given the circuit.
#[must_use]
pub(super) const fn character_mode(choice: usize, circuit: CircuitVoice) -> ColourMode {
    match choice {
        1 => circuit.mode(),
        2 => ColourMode::Warmth,
        3 => ColourMode::Shape {
            curve: Curve::Tanh,
            bias: 0.25,
        },
        4 => ColourMode::Shape {
            curve: Curve::Cubic,
            bias: 0.0,
        },
        5 => ColourMode::Sheen,
        _ => ColourMode::Off,
    }
}

/// The curve's slope at `bias` — what a small signal sees, divided out.
fn slope_at(curve: Curve, bias: f64) -> f64 {
    let h = 1e-5;
    ((curve.evaluate(bias + h) - curve.evaluate(bias - h)) / (2.0 * h)).max(1e-6)
}

/// Where the Sheen's top end begins.
const SHEEN_HZ: f64 = 2_500.0;
/// Where the Warmth's low end ends.
const WARMTH_HZ: f64 = 250.0;
/// The Sheen pushes its top end this much harder than the Drive says.
const SHEEN_PUSH: f64 = 2.0;
/// The Warmth's bias.
const WARMTH_BIAS: f64 = 0.3;

/// ⛔ **One channel's colour stage.**
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct ColourStage {
    /// The nonlinearity.
    shaper: Shaper,
    /// The offset a bias leaves.
    blocker: DcBlocker,
    /// The split for the Sheen and the Warmth.
    split: OnePole,
    /// What it is set to.
    mode: Option<ColourMode>,
    /// The curve's resting value at its bias.
    rest: f64,
    /// The slope it divides out.
    slope: f64,
    /// The rate it runs at (the oversampled one, inside an oversampler).
    rate: f64,
}

impl ColourStage {
    /// ⛔ Set its mode and the rate it runs at. ⚠ Per block; allocates nothing, and does
    /// nothing at all when neither moved.
    pub(super) fn configure(&mut self, mode: ColourMode, rate: f64) {
        let rate_moved = (self.rate - rate).abs() > f64::EPSILON;
        if self.mode == Some(mode) && !rate_moved {
            return;
        }
        self.mode = Some(mode);
        self.rate = rate;
        self.blocker = DcBlocker::new(5.0, rate);
        let (curve, bias) = match mode {
            ColourMode::Shape { curve, bias } => (curve, bias),
            ColourMode::Sheen => (Curve::Arctan, 0.0),
            ColourMode::Warmth => (Curve::Tanh, WARMTH_BIAS),
            ColourMode::Off => (Curve::Tanh, 0.0),
        };
        self.split = OnePole::new(
            if mode == ColourMode::Sheen {
                SHEEN_HZ
            } else {
                WARMTH_HZ
            },
            rate,
        );
        self.shaper.set_curve(curve);
        self.shaper.prime(bias);
        self.rest = curve.evaluate(bias);
        self.slope = slope_at(curve, bias);
    }

    /// Empty it.
    pub(super) fn reset(&mut self) {
        self.blocker.reset();
        self.split.reset();
        let bias = match self.mode {
            Some(ColourMode::Shape { bias, .. }) => bias,
            Some(ColourMode::Warmth) => WARMTH_BIAS,
            _ => 0.0,
        };
        self.shaper.prime(bias);
    }

    /// ⛔ **One sample through.** `drive` is linear (`≥ 1`); `depth` (`0.0 ..= 1.0`) is how deep
    /// the compression is, which only the Warmth reads.
    pub(super) fn process(&mut self, x: f64, drive: f64, depth: f64) -> f64 {
        let drive = drive.max(1.0);
        match self.mode {
            None | Some(ColourMode::Off) => x,
            Some(ColourMode::Shape { bias, .. }) => {
                let shaped = (self.shaper.process(x.mul_add(drive, bias)) - self.rest)
                    / (drive * self.slope);
                if bias == 0.0 {
                    shaped
                } else {
                    self.blocker.process(shaped)
                }
            }
            Some(ColourMode::Sheen) => {
                let low = self.split.process(x);
                let high = x - low;
                let push = drive * SHEEN_PUSH;
                low + self.shaper.process(high * push) / (push * self.slope)
            }
            Some(ColourMode::Warmth) => {
                let low = self.split.process(x);
                let shaped = (self.shaper.process(low.mul_add(drive, WARMTH_BIAS)) - self.rest)
                    / (drive * self.slope);
                let coloured = depth.clamp(0.0, 1.0).mul_add(shaped - low, x);
                self.blocker.process(coloured)
            }
        }
    }
}

/// The hiss's level, in dBFS at full scale through it.
const HISS_DB: f64 = -86.0;
/// The hum's level.
const HUM_DB: f64 = -82.0;
/// How long what has passed through keeps the noise up, in seconds.
const ACTIVITY_FALL_S: f64 = 0.05;

/// ⛔ **A circuit's noise floor and its mains hum** (TASK-622: *mains hum, 50 or 60 Hz, and
/// the circuit's noise floor modelled, or switched off*), riding on what passes through.
#[derive(Clone, Debug)]
pub(super) struct Noise {
    /// The hiss, seeded per channel so the two sides are not one noise up the middle.
    hiss: rng::Stream,
    /// Where it was seeded from, so a reset draws the same hiss again.
    seed: u64,
    /// The stream's domain.
    domain: &'static str,
    /// The hum's phase, in cycles.
    phase: f64,
    /// How much has passed through lately.
    activity: f64,
    /// Its fall per sample.
    fall: f64,
    /// The rate.
    rate: f64,
    /// The hiss's level, linear — [`HISS_DB`], solved once rather than every sample.
    hiss_level: f64,
    /// The hum's level, linear — [`HUM_DB`].
    hum_level: f64,
}

impl Noise {
    /// One channel's noise, seeded by `channel`.
    pub(super) fn new(channel: usize, domain: &'static str) -> Self {
        let seed = channel as u64 + 1;
        Self {
            hiss: rng::stream(seed, domain),
            seed,
            domain,
            phase: 0.0,
            activity: 0.0,
            fall: 0.0,
            rate: 48_000.0,
            hiss_level: level::from_db(HISS_DB),
            hum_level: level::from_db(HUM_DB),
        }
    }

    /// Ready for `sample_rate`.
    pub(super) fn prepare(&mut self, sample_rate: f64) {
        self.rate = sample_rate.max(1.0);
        self.fall = super::coefficient(ACTIVITY_FALL_S, self.rate);
    }

    /// Back to where it was seeded.
    pub(super) fn reset(&mut self) {
        self.hiss = rng::stream(self.seed, self.domain);
        self.phase = 0.0;
        self.activity = 0.0;
    }

    /// ⛔ **The noise to add** to `signal`, by `kind` (index into [`NOISES`]).
    pub(super) fn process(&mut self, signal: f64, kind: usize) -> f64 {
        if kind == 0 {
            return 0.0;
        }
        self.activity = crate::filter::flush_denormal(signal.abs().max(self.activity * self.fall));
        let hum_hz = match kind {
            2 => 50.0,
            3 => 60.0,
            _ => 0.0,
        };
        if hum_hz > 0.0 {
            self.phase = (self.phase + hum_hz / self.rate).fract();
        }
        if self.activity < 1e-6 {
            return 0.0;
        }
        let ride = self.activity.min(1.0);
        let mut noise = self.hiss.bipolar() * self.hiss_level;
        if hum_hz > 0.0 {
            let turn = core::f64::consts::TAU * self.phase;
            noise += 0.3f64.mul_add((3.0 * turn).sin(), turn.sin()) * self.hum_level;
        }
        noise * ride
    }
}

/// The split between TASK-623's low and high colours.
const EVEN_SPLIT_HZ: f64 = 800.0;
/// Their bias: what makes the harmonics even.
const EVEN_BIAS: f64 = 0.3;
/// How hard each is pushed.
const EVEN_PUSH: f64 = 1.5;

/// ⛔ **Two even-harmonic colours, one for the lows and low mids, one for the mids and highs**
/// — TASK-623's mastering mode (the reference's two colour switches).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct EvenColour {
    /// The split.
    split: OnePole,
    /// The low band's curve.
    low: Shaper,
    /// The high band's curve.
    high: Shaper,
    /// The offset the bias leaves.
    blocker: DcBlocker,
    /// The curve's resting value.
    rest: f64,
    /// Its slope at rest.
    slope: f64,
}

impl EvenColour {
    /// Ready for `sample_rate`.
    pub(super) fn prepare(&mut self, sample_rate: f64) {
        self.split = OnePole::new(EVEN_SPLIT_HZ, sample_rate);
        self.blocker = DcBlocker::new(5.0, sample_rate);
        self.low = Shaper::new(Curve::Tanh);
        self.high = Shaper::new(Curve::Tanh);
        self.rest = Curve::Tanh.evaluate(EVEN_BIAS);
        self.slope = slope_at(Curve::Tanh, EVEN_BIAS);
        self.reset();
    }

    /// Empty it.
    pub(super) fn reset(&mut self) {
        self.split.reset();
        self.blocker.reset();
        self.low.prime(EVEN_BIAS);
        self.high.prime(EVEN_BIAS);
    }

    /// ⛔ One sample, either colour on or off. ⚠ Both off is the signal to the bit.
    pub(super) fn process(&mut self, x: f64, low_on: bool, high_on: bool) -> f64 {
        if !low_on && !high_on {
            return x;
        }
        let low = self.split.process(x);
        let high = x - low;
        let colour = |shaper: &mut Shaper, band: f64, rest: f64, slope: f64| {
            (shaper.process(band.mul_add(EVEN_PUSH, EVEN_BIAS)) - rest) / (EVEN_PUSH * slope)
        };
        let low = if low_on {
            colour(&mut self.low, low, self.rest, self.slope)
        } else {
            low
        };
        let high = if high_on {
            colour(&mut self.high, high, self.rest, self.slope)
        } else {
            high
        };
        self.blocker.process(low + high)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    /// The level of the second and third harmonics of a 200 Hz tone through `run`, against the
    /// fundamental, in decibels.
    fn harmonics(mut run: impl FnMut(f64) -> f64) -> (f64, f64) {
        let input = crate::testing::sine(200.0, 0.5, 48_000, RATE);
        let output: Vec<f64> = input.iter().map(|x| run(*x)).collect();
        let at = |hz: f64| crate::testing::magnitude_at(&output[24_000..], hz, RATE);
        let fundamental = at(200.0);
        (
            level::to_db(at(400.0) / fundamental),
            level::to_db(at(600.0) / fundamental),
        )
    }

    #[test]
    fn off_is_the_signal_to_the_bit_and_every_colour_keeps_silence_silent() {
        let mut stage = ColourStage::default();
        stage.configure(ColourMode::Off, RATE);
        for x in [0.4, -0.2, 1e-40] {
            assert_eq!(stage.process(x, 4.0, 1.0).to_bits(), x.to_bits());
        }
        for (choice, name) in CHARACTERS.iter().enumerate().skip(1) {
            let mut stage = ColourStage::default();
            stage.configure(character_mode(choice, CircuitVoice::FetEarly), RATE);
            for _ in 0..4_800 {
                assert_eq!(stage.process(0.0, 8.0, 1.0), 0.0, "{name} made a sound");
            }
        }
    }

    #[test]
    fn a_biased_colour_makes_even_harmonics_and_an_unbiased_one_does_not() {
        let mut valve = ColourStage::default();
        valve.configure(character_mode(3, CircuitVoice::Clean), RATE);
        let (second, _) = harmonics(|x| valve.process(x, 4.0, 0.0));
        assert!(
            second > -50.0,
            "the valve made no second harmonic: {second:.1} dB"
        );
        let mut grit = ColourStage::default();
        grit.configure(character_mode(4, CircuitVoice::Clean), RATE);
        let (second, third) = harmonics(|x| grit.process(x, 4.0, 0.0));
        assert!(
            second < -80.0,
            "the grit made a second harmonic: {second:.1} dB"
        );
        assert!(
            third > -40.0,
            "the grit made no third harmonic: {third:.1} dB"
        );
    }

    #[test]
    fn the_warmth_grows_with_the_compression() {
        let mut shallow = ColourStage::default();
        shallow.configure(ColourMode::Warmth, RATE);
        let mut deep = ColourStage::default();
        deep.configure(ColourMode::Warmth, RATE);
        let (light, _) = harmonics(|x| shallow.process(x, 4.0, 0.1));
        let (heavy, _) = harmonics(|x| deep.process(x, 4.0, 1.0));
        assert!(
            heavy > light + 15.0,
            "{light:.1} dB shallow, {heavy:.1} dB deep"
        );
    }

    #[test]
    fn noise_and_hum_ride_on_the_signal() {
        let mut noise = Noise::new(0, "compressor/hiss");
        noise.prepare(RATE);
        assert!((0..48_000).all(|_| noise.process(0.0, 3) == 0.0));
        let tone = crate::testing::sine(1_000.0, 0.9, 48_000, RATE);
        let added: Vec<f64> = tone.iter().map(|x| noise.process(*x, 3)).collect();
        let hum = crate::testing::magnitude_at(&added[24_000..], 60.0, RATE);
        assert!(
            (level::to_db(hum) - HUM_DB).abs() < 1.5,
            "the hum sat at {:.1} dB",
            level::to_db(hum)
        );
    }

    #[test]
    fn the_even_colours_make_even_harmonics_where_they_are_switched_on() {
        let mut both_off = EvenColour::default();
        both_off.prepare(RATE);
        for x in [0.3, -0.6] {
            assert_eq!(both_off.process(x, false, false).to_bits(), x.to_bits());
        }
        let mut low = EvenColour::default();
        low.prepare(RATE);
        let (second, _) = harmonics(|x| low.process(x, true, false));
        assert!(
            second > -50.0,
            "the low colour made no second harmonic: {second:.1} dB"
        );
    }
}
