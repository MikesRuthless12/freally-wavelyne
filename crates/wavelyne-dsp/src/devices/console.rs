//! ⛔⛔ **The console drive** — the one analogue console stage in the product (M12's TASK-629),
//! `Wavelyne Channel Strip`'s console, written once so every device with an analogue switch
//! runs this one and never a second (the Bus Compressor's analogue colour is the next to take
//! it: a [`ConsoleSettings`] from its own controls, a [`Console`] per instance).
//!
//! ## What it does, per channel and in this order
//!
//! 1. **Its flat colour**: two gentle second-order sections — what a section left out of a
//!    strip still sounds like through the console (on the bus stage a little more weight and a
//!    little less top). Four colours of ours, each described by behaviour:
//!    *Large Format*, *Vintage Desk*, *Class A*, *Discrete*.
//! 2. **The drive curve**: `u = x·drive`, an odd part `tanh(k·u)/k` and a bounded even part
//!    `e·u²/(1 + u²)`, the gain handed back (`/drive`), so Drive is character and not level.
//!    Unity at small signals (slope one, rest zero). At the nominal level (−18 dBFS) the second
//!    and third harmonics come to the Distortion figure, shared by the colour's ratio. The mic
//!    input cuts the headroom by 12 dB more. A DC filter follows a lopsided curve.
//! 3. **Crosstalk**: each side leaks a high-passed trace of the other (capacitive: more leak up
//!    the top), about −70 dB.
//! 4. **Noise**: white, tilted darker or brighter, at −96 dBFS raised by a preamp's gain — only
//!    while the track plays.
//!
//! ## ⛔ D5 — the per-channel variation is seeded offsets on the stage's OWN settings
//!
//! Never a circuit's component list each drawn within its tolerance (the patents file's D5).
//! A [`Variation`] is a small set of offsets to this stage's own curve and settings: each colour
//! section's gain ±0.15 dB, frequency ±1.5 % and Q ±3 %; the drive curve's odd and even depth
//! ±10 %; the noise floor ±1 dB and its tilt; the crosstalk ±2 dB — drawn once, from the
//! device's own dice for the channel ([`Variation::draw`]), so a channel is the same channel
//! on every run and render.
//!
//! ⛔ `process` allocates nothing, locks nothing and never panics; the noise is drawn from the
//! project's seed and the channel, never from a shared generator.

use crate::device::CHANNELS;
use crate::filter::{flush_denormal, Band, Coefficients, DcBlocker, SectionBank};
use crate::level;
use crate::rng::{self, Stream};

/// One section's seeded offsets (D5): gain dB, frequency factor, Q factor.
pub(crate) type Offset = (f64, f64, f64);
/// No offset at all.
pub(crate) const NO_OFFSET: Offset = (0.0, 1.0, 1.0);

/// Butterworth's Q, the colour's shelves'.
const FLAT_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;
/// ⛔ The nominal level the Distortion figure is set at: −18 dBFS, an amplitude of 0.126.
const NOMINAL: f64 = 0.126;
/// The noise floor before a preamp's gain raises it, dBFS RMS.
const NOISE_FLOOR_DB: f64 = -96.0;
/// The crosstalk's depth, dB.
const CROSSTALK_DB: f64 = -70.0;
/// Below this the track is silent and the console's noise is not heard.
const ALIVE: f64 = 1e-6;

/// ⛔ **What a console stage is set to** — every setting by value, so any device can hold one
/// (the strip reads its own controls into it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ConsoleSettings {
    /// The colour: 0 off (the stage is not run), 1 Large Format, 2 Vintage Desk, 3 Class A,
    /// 4 Discrete.
    pub(crate) colour: usize,
    /// The bus stage (the summing amplifier) rather than a channel's.
    pub(crate) bus: bool,
    /// Drive, dB: more level into the curve, the gain handed back.
    pub(crate) drive_db: f64,
    /// The mic input: 12 dB less headroom again.
    pub(crate) mic_input: bool,
    /// The harmonics at the nominal level, dB (−120 … −30).
    pub(crate) distortion_db: f64,
    /// The noise on.
    pub(crate) noise: bool,
    /// A preamp's gain, dB: the noise floor raised with it.
    pub(crate) preamp_gain_db: f64,
    /// Crosstalk on.
    pub(crate) crosstalk: bool,
    /// ⛔ The channel (≥ 1): what the noise is drawn from, with the project's seed.
    pub(crate) channel: u64,
}

impl Default for ConsoleSettings {
    /// Off.
    fn default() -> Self {
        Self {
            colour: 0,
            bus: false,
            drive_db: 0.0,
            mic_input: false,
            distortion_db: -60.0,
            noise: true,
            preamp_gain_db: 0.0,
            crosstalk: true,
            channel: 1,
        }
    }
}

/// ⛔⛔ **D5: one channel's console offsets** — its colour's two sections and its stage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Variation {
    /// The colour's low and high sections.
    pub(crate) colour: [Offset; 2],
    /// The even depth's factor (1 ± 0.1).
    pub(crate) even: f64,
    /// The odd depth's factor (1 ± 0.1).
    pub(crate) odd: f64,
    /// The noise floor's offset, dB (±1).
    pub(crate) noise_db: f64,
    /// The noise's tilt (−0.3 … 0.3: darker … brighter).
    pub(crate) tilt: f64,
    /// The crosstalk's offset, dB (±2).
    pub(crate) crosstalk_db: f64,
}

impl Variation {
    /// No variation: every channel the console's nominal one.
    pub(crate) const NONE: Self = Self {
        colour: [NO_OFFSET; 2],
        even: 1.0,
        odd: 1.0,
        noise_db: 0.0,
        tilt: 0.0,
        crosstalk_db: 0.0,
    };

    /// ⛔ **Drawn from `dice`**, after whatever the device drew from it before: the colour's two
    /// sections (gain, frequency, Q each), then the stage's even and odd depth, noise, tilt and
    /// crosstalk. ⚠ The order is the record: a channel is these numbers in this order.
    pub(crate) fn draw(dice: &mut Stream) -> Self {
        let mut colour = [NO_OFFSET; 2];
        for slot in &mut colour {
            *slot = (
                dice.bipolar() * 0.15,
                1.0 + dice.bipolar() * 0.015,
                1.0 + dice.bipolar() * 0.03,
            );
        }
        Self {
            colour,
            even: 1.0 + dice.bipolar() * 0.1,
            odd: 1.0 + dice.bipolar() * 0.1,
            noise_db: dice.bipolar(),
            tilt: dice.bipolar() * 0.3,
            crosstalk_db: dice.bipolar() * 2.0,
        }
    }
}

/// ⛔ **One channel's stage**: the drive curve, noise and crosstalk its variation moved.
#[derive(Clone, Copy, Debug, Default)]
struct Model {
    /// The even (second-harmonic) depth, at the nominal level.
    even: f64,
    /// The odd curve's `k` (`tanh(k·u)/k`).
    odd: f64,
    /// The noise floor, linear RMS.
    noise: f64,
    /// The noise's tilt (−0.3 … 0.3: darker … brighter).
    tilt: f64,
    /// The crosstalk's gain, linear.
    crosstalk: f64,
}

impl Model {
    /// ⛔ **The drive curve's depths, the noise and the crosstalk** of a colour, moved by a
    /// channel's variation.
    fn of(settings: &ConsoleSettings, variation: &Variation) -> Self {
        // Each colour's share of second and third harmonic.
        let (r2, r3): (f64, f64) = match settings.colour {
            1 => (0.2, 0.8),
            2 => (0.6, 0.4),
            3 => (0.85, 0.15),
            _ => (0.1, 0.9),
        };
        let (r2, r3) = if settings.bus {
            (r2 * 0.8, r3 * 1.1)
        } else {
            (r2, r3)
        };
        // ⚠ Shares of one figure: together they come to the Distortion control's.
        let norm = r2.hypot(r3);
        let (r2, r3) = (r2 / norm, r3 / norm);
        // ⛔ At the nominal level the harmonics come to the Distortion figure: `h2 = even·A/2`,
        // `h3 = k²·A²/12`.
        let thd = level::from_db(settings.distortion_db);
        let even = 2.0 * thd * r2 / NOMINAL * variation.even;
        let odd = (12.0 * thd * r3).sqrt() / NOMINAL * variation.odd;
        let base_noise_db = NOISE_FLOOR_DB + settings.preamp_gain_db + variation.noise_db;
        let crosstalk = level::from_db(CROSSTALK_DB + variation.crosstalk_db);
        Self {
            even,
            odd,
            noise: level::from_db(base_noise_db),
            tilt: variation.tilt,
            crosstalk,
        }
    }
}

/// The stage's per-channel running state.
#[derive(Clone, Copy, Debug, Default)]
struct State {
    dc: DcBlocker,
    /// The noise's tilt filter.
    noise_low: f64,
    /// The crosstalk's high-pass (a one-pole low-pass taken away).
    leak_low: f64,
}

/// ⛔⛔ **The console drive** — see the module note. `prepare` sets the rate; `set` designs both
/// channels after a setting moved (fixed-size arithmetic, safe on the audio thread); `process`
/// runs a block.
#[derive(Clone, Debug)]
pub(crate) struct Console {
    sample_rate: f64,
    settings: ConsoleSettings,
    /// The flat colour, two sections a channel.
    colour: SectionBank<2>,
    models: [Model; CHANNELS],
    state: [State; CHANNELS],
    /// The noise, one stream a side, and the `(project seed, channel)` it was drawn for.
    noise: [Stream; CHANNELS],
    noise_seed: Option<(u64, u64)>,
    /// The two streams' domains — the device's own, so two devices never share noise.
    noise_domains: [&'static str; CHANNELS],
    /// The louder side's level, slowly let go: whether the track is playing.
    activity: f64,
}

impl Console {
    /// Off, at 48 kHz, its noise drawn under `noise_domains` (the left's and the right's).
    pub(crate) fn new(noise_domains: [&'static str; CHANNELS]) -> Self {
        Self {
            sample_rate: 48_000.0,
            settings: ConsoleSettings::default(),
            colour: SectionBank::default(),
            models: [Model::default(); CHANNELS],
            state: [State::default(); CHANNELS],
            noise: [
                rng::stream(0, noise_domains[0]),
                rng::stream(0, noise_domains[1]),
            ],
            noise_seed: None,
            noise_domains,
            activity: 0.0,
        }
    }

    /// At `sample_rate`: the colour emptied, the DC filters made for the rate. ⛔ Call `set`
    /// after, so the colour is designed at this rate.
    pub(crate) fn prepare(&mut self, sample_rate: f64) {
        self.sample_rate = sample_rate;
        self.colour = SectionBank::default();
        self.state = [State {
            dc: DcBlocker::new(5.0, sample_rate),
            ..State::default()
        }; CHANNELS];
    }

    /// ⛔ **Both channels designed**: `settings`, each side moved by its own variation (the
    /// same one twice for a matched pair). Fixed-size arithmetic, nothing allocated.
    pub(crate) fn set(&mut self, settings: &ConsoleSettings, variations: &[Variation; CHANNELS]) {
        self.settings = *settings;
        for (side, variation) in variations.iter().enumerate() {
            let colour = self.colour_designs(variation);
            self.colour.set(side, colour);
            self.models[side] = Model::of(settings, variation);
        }
    }

    /// Whether the stage is in the path (a colour chosen).
    pub(crate) fn on(&self) -> bool {
        self.settings.colour > 0
    }

    /// ⛔ **The console's flat colour** for one channel — what a section left out still sounds
    /// like through it (on the bus stage, a little more weight and a little less top).
    fn colour_designs(&self, variation: &Variation) -> [Option<Coefficients>; 2] {
        let colour = self.settings.colour;
        if colour == 0 {
            return [None; 2];
        }
        let (low, high) = match colour {
            1 => (
                Band::low_shelf(40.0, FLAT_Q, -0.5),
                Band::high_shelf(14_000.0, FLAT_Q, -0.4),
            ),
            2 => (
                Band::low_shelf(80.0, FLAT_Q, 0.4),
                Band::high_shelf(12_000.0, FLAT_Q, -0.8),
            ),
            3 => (
                Band::bell(60.0, 0.8, 0.5),
                Band::high_shelf(15_000.0, FLAT_Q, -0.5),
            ),
            _ => (
                Band::low_shelf(50.0, FLAT_Q, 0.2),
                Band::bell(6_000.0, 0.7, 0.3),
            ),
        };
        let (low, high) = if self.settings.bus {
            (
                Band {
                    gain_db: low.gain_db + 0.3,
                    ..low
                },
                Band {
                    gain_db: high.gain_db - 0.2,
                    ..high
                },
            )
        } else {
            (low, high)
        };
        let moved = |band: Band, (dg, df, dq): Offset| Band {
            freq_hz: band.freq_hz * df,
            q: band.q * dq,
            gain_db: band.gain_db + dg,
            ..band
        };
        [
            Some(moved(low, variation.colour[0]).coefficients(self.sample_rate)),
            Some(moved(high, variation.colour[1]).coefficients(self.sample_rate)),
        ]
    }

    /// The colour's response on `side` at `freq_hz`, dB (0 while off). ⚠ The drive curve is
    /// unity at small signals, so this is the stage's whole linear curve.
    pub(crate) fn colour_db_at(&self, side: usize, freq_hz: f64) -> f64 {
        self.colour.db_at(side, freq_hz, self.sample_rate)
    }

    /// ⛔ **One block through the console**: its flat colour, its drive curve (the gain handed
    /// back, so Drive is character and not level), crosstalk and noise while the track plays.
    /// `project_seed` is the project's (`Context::seed`); the noise is drawn from it and the
    /// channel. Nothing while the stage is off.
    pub(crate) fn process(&mut self, left: &mut [f64], right: &mut [f64], project_seed: u64) {
        if !self.on() {
            return;
        }
        let s = self.settings;
        let drive = level::from_db(s.drive_db) * if s.mic_input { 4.0 } else { 1.0 };
        let channel = s.channel;
        if self.noise_seed != Some((project_seed, channel)) {
            let seed = project_seed ^ channel.wrapping_mul(0xA24B_AED4_963E_E407);
            self.noise = [
                rng::stream(seed, self.noise_domains[0]),
                rng::stream(seed, self.noise_domains[1]),
            ];
            self.noise_seed = Some((project_seed, channel));
        }
        let leak_pole = (-core::f64::consts::TAU * 2_000.0 / self.sample_rate).exp();
        let tilt_pole = (-core::f64::consts::TAU * 1_000.0 / self.sample_rate).exp();
        let n = left.len().min(right.len());
        for i in 0..n {
            let loudest = left[i].abs().max(right[i].abs());
            self.activity = if loudest > self.activity {
                loudest
            } else {
                (self.activity - loudest).mul_add(0.9999, loudest)
            };
            let mut pair = [left[i], right[i]];
            for (side, sample) in pair.iter_mut().enumerate() {
                let model = self.models[side];
                let x = self.colour.process(side, *sample);
                let u = x * drive;
                // ⛔ Unity at small signals (slope one, rest zero): the odd part a tanh of
                // depth k, the even part bounded; the gain handed back.
                let odd = if model.odd > 1e-9 {
                    (model.odd * u).tanh() / model.odd
                } else {
                    u
                };
                let even = model.even * u * u / (1.0 + u * u);
                let mut y = (odd + even) / drive;
                if model.even > 0.0 {
                    y = self.state[side].dc.process(y);
                }
                *sample = y;
            }
            if s.crosstalk {
                // ⛔ Each side leaks a high-passed trace of the other (capacitive: more leak
                // up the top), its depth the channel's own.
                let mut leaks = [0.0; CHANNELS];
                for (side, leak) in leaks.iter_mut().enumerate() {
                    let other = pair[1 - side];
                    let state = &mut self.state[side];
                    state.leak_low =
                        flush_denormal(leak_pole.mul_add(state.leak_low - other, other));
                    *leak = (other - state.leak_low) * self.models[side].crosstalk;
                }
                pair[0] += leaks[0];
                pair[1] += leaks[1];
            }
            if s.noise && self.activity > ALIVE {
                for (side, sample) in pair.iter_mut().enumerate() {
                    let model = self.models[side];
                    let white = self.noise[side].bipolar() * 1.73;
                    let state = &mut self.state[side];
                    state.noise_low =
                        flush_denormal(tilt_pole.mul_add(state.noise_low - white, white));
                    // ⚠ Tilt: toward the low-passed copy (darker) or away from it (brighter).
                    let tilted = white + model.tilt * (white - state.noise_low);
                    *sample += tilted * model.noise;
                }
            }
            left[i] = pair[0];
            right[i] = pair[1];
        }
    }

    /// Silence, as new: the colour's and the stage's state emptied, the noise drawn afresh on
    /// the next block.
    pub(crate) fn reset(&mut self) {
        self.colour.reset();
        for state in &mut self.state {
            state.dc.reset();
            state.noise_low = 0.0;
            state.leak_low = 0.0;
        }
        self.noise_seed = None;
        self.activity = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(colour: usize) -> ConsoleSettings {
        ConsoleSettings {
            colour,
            ..ConsoleSettings::default()
        }
    }

    /// ⛔ **Off is a wire**: no colour, no curve, the block handed back untouched.
    #[test]
    fn off_the_console_is_a_wire() {
        let mut console = Console::new(["test/console/l", "test/console/r"]);
        console.prepare(48_000.0);
        console.set(&settings(0), &[Variation::NONE; CHANNELS]);
        let mut l: Vec<f64> = (0..256).map(|i| (f64::from(i) * 0.1).sin() * 0.5).collect();
        let mut r = l.clone();
        let (l0, r0) = (l.clone(), r.clone());
        console.process(&mut l, &mut r, 7);
        assert_eq!(l, l0);
        assert_eq!(r, r0);
        assert_eq!(console.colour_db_at(0, 1_000.0), 0.0);
    }

    /// ⛔ **Reusable as it stands**: a device that is not the strip sets one up from its own
    /// settings, and two channels drawn from two dice are two consoles, one dice twice one.
    #[test]
    fn a_second_device_runs_the_same_console() {
        let run = |variation: Variation| {
            let mut console = Console::new(["test/console/l", "test/console/r"]);
            console.prepare(48_000.0);
            let s = ConsoleSettings {
                colour: 2,
                drive_db: 6.0,
                ..ConsoleSettings::default()
            };
            console.set(&s, &[variation; CHANNELS]);
            let mut l: Vec<f64> = (0..4_800)
                .map(|i| (f64::from(i) * 0.05).sin() * 0.3)
                .collect();
            let mut r = l.clone();
            console.process(&mut l, &mut r, 1);
            (l, console.colour_db_at(0, 12_000.0))
        };
        let one = run(Variation::draw(&mut rng::stream(5, "test/console/dice")));
        let again = run(Variation::draw(&mut rng::stream(5, "test/console/dice")));
        let other = run(Variation::draw(&mut rng::stream(6, "test/console/dice")));
        assert_eq!(one, again, "one channel twice is two channels");
        assert_ne!(one.0, other.0, "two channels are one");
        // The Vintage Desk's top: its −0.8 dB shelf at 12 kHz, moved a fraction of a decibel.
        assert!((one.1 - -0.4).abs() < 0.3, "{}", one.1);
    }
}
