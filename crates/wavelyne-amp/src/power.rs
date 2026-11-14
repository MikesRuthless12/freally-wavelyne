//! ⛔⛔ **The power section** (TASK-648): the phase inverter, a push-pull pair of output
//! valves, the supply they draw from, the global feedback loop and the output transformer —
//! and the expert panel that reaches into them (mains, voltage, rectifier, supply response,
//! bias).
//!
//! ▶ **Each part is the circuit's behaviour, written from its law:**
//!
//! - **the phase inverter**, a long-tailed pair: a symmetric soft clip, `u/√(1+u²)`;
//! - **the output pair**, each valve's current a three-halves power of its grid past its
//!   bias (Child's law), the two subtracted through the transformer's halves. A hot bias
//!   keeps both conducting through the middle (class A); a cold one hands the signal from one
//!   to the other, and the composite's slope dips where it does (crossover);
//! - **the plates' swing**, limited by the supply: a pentode flat-tops hard (a cubic knee), a
//!   triode-wired pair gives way softly; the limit is the supply's voltage, which **sags** as
//!   the pair draws current through the rectifier (a valve rectifier's resistance far more
//!   than a diode's), recovers at the rate the filter capacitors allow, and carries the mains
//!   **ripple** at twice the mains frequency in proportion to what is drawn;
//! - **the feedback loop** from the transformer's secondary to the inverter, one oversampled
//!   sample deep, with **Presence** taking feedback away above its corner (more treble);
//! - **the output transformer**, a primary's low corner and a leakage high corner, inside
//!   the loop as on a real amplifier;
//! - **tremolo**, the bias-wobble kind: the inverter's output swung by a slow sine.
//!
//! Every bend is antiderivative-averaged at the oversampled rate, and nothing here
//! allocates.

use std::f64::consts::{PI, TAU};

use crate::dsp::{
    cascade, complex_div, complex_mul, flush, mean_response, Biquad, OnePole, Shaper,
};
use crate::oversample::FACTOR;

/// ⛔ **One amplifier's power section, as designed.**
#[derive(Clone, Copy, Debug)]
pub(crate) struct PowerDesign {
    /// Pentodes (a hard knee) or triodes.
    pub(crate) pentode: bool,
    /// The output pair's idle bias, as grid drive both valves conduct within: small is cold
    /// class AB, about one is class A.
    pub(crate) bias: f64,
    /// The inverter's swing into the output grids.
    pub(crate) drive: f64,
    /// The input, volts, at which the inverter is driven to its knee.
    pub(crate) pi_volts: f64,
    /// The plates' swing, as a share of the supply.
    pub(crate) headroom: f64,
    /// How far the supply gives way under full draw.
    pub(crate) sag: f64,
    /// How long the supply takes to recover, seconds.
    pub(crate) supply_s: f64,
    /// A valve rectifier (more sag) or diodes.
    pub(crate) tube_rectifier: bool,
    /// The feedback loop's gain at the middle of the band (0: no feedback).
    pub(crate) feedback: f64,
    /// Where Presence works, Hz.
    pub(crate) presence_hz: f64,
    /// The output transformer's low and high corners, Hz.
    pub(crate) transformer: (f64, f64),
    /// How much of the speaker's impedance curve the output shows (its bump and its rising
    /// top), dB: big with no feedback to hold the output still.
    pub(crate) speaker_db: f64,
}

/// Which rectifier the supply runs through.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Rectifier {
    /// The one the model was designed with.
    #[default]
    AsDesigned,
    /// A valve rectifier: the supply sags.
    Tube,
    /// Silicon diodes: the supply stays stiff.
    Diode,
}

/// How much more a valve rectifier lets the supply sag than diodes do.
const DIODE_SAG: f64 = 0.35;

/// ⛔ **The expert panel and the power section's knobs**, as a host hands them over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PowerControls {
    /// Presence, 0..1.
    pub presence: f64,
    /// Sag, 0..1 — 0.5 is as designed.
    pub sag: f64,
    /// The output valves' bias, 0..1 — 0.5 is as designed; up is hotter.
    pub bias: f64,
    /// Triode-wired output valves.
    pub triode: bool,
    /// Class A: the pair biased hot.
    pub class_a: bool,
    /// The mains voltage, as a share of nominal (a variac), 0.75..1.15.
    pub voltage: f64,
    /// The rectifier.
    pub rectifier: Rectifier,
    /// How fast the supply recovers, 0..1 — 0.5 is as designed; up is slower.
    pub supply: f64,
    /// The mains frequency, Hz.
    pub mains_hz: f64,
    /// How much ripple rides the supply, 0..1.
    pub ripple: f64,
    /// Tremolo depth, 0..1.
    pub tremolo_depth: f64,
    /// Tremolo rate, Hz.
    pub tremolo_hz: f64,
}

impl Default for PowerControls {
    fn default() -> Self {
        Self {
            presence: 0.5,
            sag: 0.5,
            bias: 0.5,
            triode: false,
            class_a: false,
            voltage: 1.0,
            rectifier: Rectifier::AsDesigned,
            supply: 0.5,
            mains_hz: 60.0,
            ripple: 0.0,
            tremolo_depth: 0.0,
            tremolo_hz: 5.0,
        }
    }
}

/// ⛔ **The push-pull pair**, antiderivative-averaged: each valve `max(0, ±g + b)^1.5`, the
/// two subtracted, scaled so the slope at rest is one.
#[derive(Clone, Copy, Debug, Default)]
struct PushPull {
    bias: f64,
    norm: f64,
    last_g: f64,
    last_area: f64,
}

/// `x^1.5` for `x ≥ 0`, else 0.
fn three_halves(x: f64) -> f64 {
    if x > 0.0 {
        x * x.sqrt()
    } else {
        0.0
    }
}

/// `x^2.5` for `x ≥ 0`, else 0.
fn five_halves(x: f64) -> f64 {
    if x > 0.0 {
        x * x * x.sqrt()
    } else {
        0.0
    }
}

impl PushPull {
    fn curve(&self, g: f64) -> f64 {
        (three_halves(g + self.bias) - three_halves(self.bias - g)) * self.norm
    }

    fn area(&self, g: f64) -> f64 {
        0.4 * self.norm * (five_halves(g + self.bias) + five_halves(self.bias - g))
    }

    /// Move the bias; the history is re-read under the new curve, so the next sample does
    /// not spike.
    fn set_bias(&mut self, bias: f64) {
        let bias = bias.max(1e-3);
        if bias.to_bits() != self.bias.to_bits() {
            self.bias = bias;
            self.norm = 1.0 / (3.0 * bias.sqrt());
            self.last_area = self.area(self.last_g);
        }
    }

    #[inline]
    fn tick(&mut self, g: f64) -> f64 {
        let area = self.area(g);
        let dg = g - self.last_g;
        let y = if dg.abs() > 1e-9 {
            (area - self.last_area) / dg
        } else {
            self.curve(0.5 * (g + self.last_g))
        };
        self.last_g = g;
        self.last_area = area;
        y
    }

    fn reset(&mut self) {
        self.last_g = 0.0;
        self.last_area = self.area(0.0);
    }
}

/// ⛔ **A pentode's knee**: `u − u³/3` up to one, flat at ⅔ past it — antiderivative
/// averaged (`u²/2 − u⁴/12`, then `⅔|u| − ¼`).
#[derive(Clone, Copy, Debug, Default)]
struct Cubic {
    last_u: f64,
    last_area: f64,
}

fn cubic(u: f64) -> f64 {
    if u.abs() <= 1.0 {
        u - u * u * u / 3.0
    } else {
        (2.0 / 3.0_f64).copysign(u)
    }
}

fn cubic_area(u: f64) -> f64 {
    let size = u.abs();
    if size <= 1.0 {
        let square = u * u;
        0.5 * square - square * square / 12.0
    } else {
        2.0 / 3.0 * size - 0.25
    }
}

impl Cubic {
    #[inline]
    fn tick(&mut self, u: f64) -> f64 {
        let area = cubic_area(u);
        let du = u - self.last_u;
        let y = if du.abs() > 1e-9 {
            (area - self.last_area) / du
        } else {
            cubic(0.5 * (u + self.last_u))
        };
        self.last_u = u;
        self.last_area = area;
        y
    }
}

/// ⛔ **The power section, running** at the oversampled rate.
#[derive(Clone, Debug)]
pub(crate) struct Power {
    design: PowerDesign,
    base_rate: f64,
    over_rate: f64,
    controls: PowerControls,
    // What the controls come to.
    inv_pi: f64,
    drive: f64,
    beta: f64,
    headroom: f64,
    sag: f64,
    attack: f64,
    release: f64,
    ripple: f64,
    presence: f64,
    triode: bool,
    // The parts.
    inverter: Shaper,
    pair: PushPull,
    pentode_knee: Cubic,
    triode_knee: Shaper,
    load: f64,
    transformer_low: OnePole,
    transformer_high: Biquad,
    presence_tap: OnePole,
    fed_back: f64,
    after: [Biquad; 3],
    tremolo_phase: f64,
    ripple_phase: f64,
}

impl Power {
    /// The section `design` at `base_rate` (the host's), running at `FACTOR` times it.
    pub(crate) fn new(design: PowerDesign, base_rate: f64) -> Self {
        #[allow(clippy::cast_precision_loss)]
        let over_rate = base_rate * FACTOR as f64;
        let mut power = Self {
            design,
            base_rate,
            over_rate,
            controls: PowerControls::default(),
            inv_pi: 1.0,
            drive: 1.0,
            beta: 0.0,
            headroom: 1.0,
            sag: 0.0,
            attack: 0.0,
            release: 0.0,
            ripple: 0.0,
            presence: 0.5,
            triode: false,
            inverter: Shaper::at(0.0),
            pair: PushPull::default(),
            pentode_knee: Cubic::default(),
            triode_knee: Shaper::at(0.0),
            load: 0.0,
            transformer_low: OnePole::new(over_rate, design.transformer.0),
            transformer_high: Biquad::lowpass(over_rate, design.transformer.1, 0.75),
            presence_tap: OnePole::new(over_rate, design.presence_hz),
            fed_back: 0.0,
            after: [Biquad::default(); 3],
            tremolo_phase: 0.0,
            ripple_phase: 0.0,
        };
        power.pair.set_bias(design.bias);
        power.set_controls(&PowerControls::default());
        power.reset();
        power
    }

    /// Another design in its place (a model change): no allocation.
    pub(crate) fn redesign(&mut self, design: PowerDesign) {
        self.design = design;
        self.transformer_low = OnePole::new(self.over_rate, design.transformer.0);
        self.transformer_high = Biquad::lowpass(self.over_rate, design.transformer.1, 0.75);
        self.presence_tap = OnePole::new(self.over_rate, design.presence_hz);
        let controls = self.controls;
        self.set_controls(&controls);
        self.reset();
    }

    /// ⛔ **The knobs**, at the top of a block. Never allocates.
    pub(crate) fn set_controls(&mut self, controls: &PowerControls) {
        let design = self.design;
        let c = *controls;
        let voltage = c.voltage.clamp(0.5, 1.5);
        self.triode = c.triode || !design.pentode;
        self.inv_pi = 1.0 / (design.pi_volts * voltage);
        self.drive = design.drive;
        // ⚠ The loop gain is the design's; β follows from the forward gain, so a hotter
        // drive does not run the loop past one.
        let forward = design.drive / design.pi_volts;
        self.beta = design.feedback / forward;
        let knee = if c.triode { 0.6 } else { 1.0 };
        self.headroom = design.headroom * voltage * knee;
        let factor = |tube: bool| if tube { 1.0 } else { DIODE_SAG };
        let chosen = match c.rectifier {
            Rectifier::AsDesigned => design.tube_rectifier,
            Rectifier::Tube => true,
            Rectifier::Diode => false,
        };
        self.sag = design.sag * 2.0 * c.sag.clamp(0.0, 1.0) * factor(chosen)
            / factor(design.tube_rectifier);
        let seconds = design.supply_s * 4f64.powf(c.supply.clamp(0.0, 1.0) - 0.5);
        self.attack = 1.0 - (-1.0 / (0.1 * seconds * self.over_rate)).exp();
        self.release = 1.0 - (-1.0 / (seconds * self.over_rate)).exp();
        self.ripple = c.ripple.clamp(0.0, 1.0) * 0.3 * if chosen { 1.5 } else { 1.0 };
        self.presence = c.presence.clamp(0.0, 1.0);
        let mut bias = design.bias * 4f64.powf(c.bias.clamp(0.0, 1.0) - 0.5);
        if c.class_a {
            bias = (bias * 4.0).max(0.6);
        }
        self.pair.set_bias(bias);
        // After the loop: a passive treble shelf where there is no feedback for Presence to
        // take away, and the speaker's impedance curve.
        let passive_db = if design.feedback > 0.0 {
            0.0
        } else {
            (self.presence - 0.5) * 12.0
        };
        let speaker = design.speaker_db * (1.0 - design.feedback.clamp(0.0, 1.0));
        self.after = [
            Biquad::high_shelf(self.over_rate, design.presence_hz, passive_db),
            Biquad::peak(self.over_rate, 110.0, 1.2, speaker),
            Biquad::high_shelf(self.over_rate, 3_500.0, speaker * 0.6),
        ];
        self.controls = c;
    }

    /// Back to rest.
    pub(crate) fn reset(&mut self) {
        self.inverter = Shaper::at(0.0);
        self.pair.reset();
        self.pentode_knee = Cubic::default();
        self.triode_knee = Shaper::at(0.0);
        self.load = 0.0;
        self.transformer_low.reset();
        self.transformer_high.reset();
        self.presence_tap.reset();
        self.fed_back = 0.0;
        for filter in &mut self.after {
            filter.reset();
        }
        self.tremolo_phase = 0.0;
        self.ripple_phase = 0.0;
    }

    /// Every recursive state under the floor to exact zero.
    pub(crate) fn flush(&mut self) {
        flush(&mut self.load);
        flush(&mut self.fed_back);
        self.transformer_low.flush();
        self.transformer_high.flush();
        self.presence_tap.flush();
        for filter in &mut self.after {
            filter.flush();
        }
    }

    /// ⛔ **`buf` through, at the oversampled rate** — its length a whole number of host
    /// samples. Never allocates.
    pub(crate) fn run(&mut self, buf: &mut [f64]) {
        let c = self.controls;
        let tremolo_step = c.tremolo_hz.max(0.0) / self.base_rate;
        let ripple_step = c.mains_hz.max(0.0) / self.base_rate;
        let depth = c.tremolo_depth.clamp(0.0, 1.0);
        for group in buf.chunks_exact_mut(FACTOR) {
            // ⚠ Once a host sample: the slow things — tremolo, ripple and the supply.
            let tremolo = if depth > 0.0 {
                let swing = 0.5 - 0.5 * (TAU * self.tremolo_phase).cos();
                self.tremolo_phase = (self.tremolo_phase + tremolo_step).fract();
                1.0 - depth * swing
            } else {
                1.0
            };
            let ripple = if self.ripple > 0.0 {
                let hum = (TAU * self.ripple_phase).sin().abs();
                self.ripple_phase = (self.ripple_phase + ripple_step).fract();
                1.0 - self.ripple * self.load.min(1.5) * hum
            } else {
                1.0
            };
            let supply = ripple / self.sag.mul_add(self.load, 1.0);
            let headroom = self.headroom * supply;
            let inv_headroom = 1.0 / headroom;
            for v in group {
                let x = *v - self.beta * self.fed_back;
                let swing = self.inverter.tick(x * self.inv_pi) * tremolo;
                let drawn = self.pair.tick(swing * self.drive);
                let u = drawn * inv_headroom;
                let y = headroom
                    * if self.triode {
                        self.triode_knee.tick(u)
                    } else {
                        self.pentode_knee.tick(u)
                    };
                let level = drawn.abs();
                let follow = if level > self.load {
                    self.attack
                } else {
                    self.release
                };
                self.load += follow * (level - self.load);
                let out = self
                    .transformer_high
                    .tick(self.transformer_low.highpass(y));
                if self.beta > 0.0 {
                    self.fed_back = out - self.presence * self.presence_tap.highpass(out);
                }
                *v = out;
            }
        }
        cascade(&mut self.after, buf);
    }

    /// ⛔ **The section's shape at a whisper**, complex, at `hz`: the forward path's three
    /// averaged bends and the transformer, inside the loop with its one-sample delay and
    /// Presence's tap, then what follows the loop. ⚠ The gain staging is not in it (the
    /// forward gain is taken as one).
    pub(crate) fn response(&self, hz: f64) -> (f64, f64) {
        let rate = self.over_rate;
        let mean = mean_response(rate, hz);
        let means = complex_mul(complex_mul(mean, mean), mean);
        let transformer = complex_mul(
            self.transformer_low.highpass_response(rate, hz),
            self.transformer_high.response(rate, hz),
        );
        let forward = complex_mul(means, transformer);
        let w = 2.0 * PI * hz / rate;
        let delay = (w.cos(), -w.sin());
        let tap = self.presence_tap.highpass_response(rate, hz);
        let shaping = (1.0 - self.presence * tap.0, -self.presence * tap.1);
        let loop_gain = self.design.feedback;
        let around = complex_mul(complex_mul(delay, forward), shaping);
        let denominator = (1.0 + loop_gain * around.0, loop_gain * around.1);
        let mut h = complex_div(forward, denominator);
        for filter in &self.after {
            h = complex_mul(h, filter.response(rate, hz));
        }
        h
    }

    /// How much the supply has sagged, as a share of its voltage.
    #[cfg(test)]
    pub(crate) fn sagged(&self) -> f64 {
        1.0 - 1.0 / self.sag.mul_add(self.load, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: f64 = 48_000.0;

    fn design(feedback: f64, tube_rectifier: bool, bias: f64) -> PowerDesign {
        PowerDesign {
            pentode: true,
            bias,
            drive: 1.4,
            pi_volts: 2.0,
            headroom: 1.0,
            sag: 0.8,
            supply_s: 0.12,
            tube_rectifier,
            feedback,
            presence_hz: 4_000.0,
            transformer: (35.0, 14_000.0),
            speaker_db: 2.0,
        }
    }

    /// `hz` at `volts` peak for `seconds`, oversampled (held, which is enough here).
    fn tone(hz: f64, volts: f64, seconds: f64) -> Vec<f64> {
        let n = (seconds * BASE) as usize * FACTOR;
        let over = BASE * FACTOR as f64;
        (0..n)
            .map(|i| volts * (TAU * hz * i as f64 / over).sin())
            .collect()
    }

    fn rms(x: &[f64]) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let n = x.len() as f64;
        (x.iter().map(|v| v * v).sum::<f64>() / n).sqrt()
    }

    #[test]
    fn a_valve_rectifier_sags_further_than_diodes() {
        // ⛔ The same chord, the same section, two rectifiers: the valve's supply falls
        // further, so the output is pulled down more.
        let mut sagged = [0.0; 2];
        for (slot, rectifier) in [Rectifier::Tube, Rectifier::Diode].into_iter().enumerate() {
            let mut power = Power::new(design(0.4, true, 0.15), BASE);
            power.set_controls(&PowerControls {
                rectifier,
                ..PowerControls::default()
            });
            let mut buf = tone(220.0, 4.0, 0.3);
            power.run(&mut buf);
            sagged[slot] = power.sagged();
        }
        assert!(
            sagged[0] > 1.5 * sagged[1] && sagged[1] > 0.0,
            "valve {} against diode {}",
            sagged[0],
            sagged[1]
        );
    }

    #[test]
    fn a_lower_mains_voltage_clips_sooner() {
        // ⛔ A variac at 80 %: the same drive comes out with less headroom and more of it
        // flattened.
        let level = |voltage: f64| {
            let mut power = Power::new(design(0.4, false, 0.15), BASE);
            power.set_controls(&PowerControls {
                voltage,
                ..PowerControls::default()
            });
            let mut buf = tone(220.0, 6.0, 0.2);
            power.run(&mut buf);
            rms(&buf[buf.len() / 2..])
        };
        assert!(level(0.8) < 0.9 * level(1.0));
    }

    #[test]
    fn ripple_hums_at_twice_the_mains_only_while_something_plays() {
        // ⛔ Full-wave ripple sits at twice the mains frequency and rides the signal: a
        // 1 kHz tone grows sidebands at 1 kHz ± 120 Hz with 60 Hz mains, and silence stays
        // exact silence.
        let mut power = Power::new(design(0.0, true, 0.15), BASE);
        power.set_controls(&PowerControls {
            ripple: 1.0,
            mains_hz: 60.0,
            ..PowerControls::default()
        });
        let mut quiet = vec![0.0; 8 * 4_800];
        power.run(&mut quiet);
        assert!(quiet.iter().all(|v| *v == 0.0));
        let mut buf = tone(1_000.0, 5.0, 0.5);
        power.run(&mut buf);
        #[allow(clippy::cast_precision_loss)]
        let over = BASE * FACTOR as f64;
        let energy = |hz: f64| {
            let tail = &buf[buf.len() / 2..];
            let (mut s, mut c) = (0.0, 0.0);
            for (i, v) in tail.iter().enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let phase = TAU * hz * i as f64 / over;
                s += v * phase.sin();
                c += v * phase.cos();
            }
            s.hypot(c)
        };
        // ⚠ Every probe a whole number of cycles in the quarter second read, so the tone
        // itself leaks into none of them.
        let side = energy(1_120.0) + energy(880.0);
        let off = energy(1_048.0) + energy(952.0);
        assert!(side > 10.0 * off, "sidebands {side}, elsewhere {off}");
    }

    #[test]
    fn the_tremolo_swings_the_level_at_its_rate() {
        let mut power = Power::new(design(0.3, false, 0.3), BASE);
        power.set_controls(&PowerControls {
            tremolo_depth: 0.8,
            tremolo_hz: 4.0,
            ..PowerControls::default()
        });
        let mut buf = tone(1_000.0, 0.5, 1.0);
        power.run(&mut buf);
        // The envelope, a host sample at a time.
        let per = 480 * FACTOR;
        let levels: Vec<f64> = buf.chunks(per).map(rms).collect();
        let (most, least) = levels[20..]
            .iter()
            .fold((0.0_f64, f64::MAX), |(a, b), v| (a.max(*v), b.min(*v)));
        assert!(least < 0.4 * most, "it swung from {least} to {most}");
    }

    #[test]
    fn a_cold_pair_crosses_over_and_a_hot_one_does_not() {
        // ⛔ At a low level — a grid swing of about twice the cold bias — a cold-biased
        // pair hands the wave across with a dip in its slope (odd harmonics); class A,
        // both valves conducting throughout, stays straight.
        let third = |bias: f64| {
            let mut power = Power::new(design(0.0, false, bias), BASE);
            let mut buf = tone(500.0, 0.06, 0.4);
            power.run(&mut buf);
            #[allow(clippy::cast_precision_loss)]
            let over = BASE * FACTOR as f64;
            let at = |hz: f64| {
                let tail = &buf[buf.len() / 2..];
                let (mut s, mut c) = (0.0, 0.0);
                for (i, v) in tail.iter().enumerate() {
                    #[allow(clippy::cast_precision_loss)]
                    let phase = TAU * hz * i as f64 / over;
                    s += v * phase.sin();
                    c += v * phase.cos();
                }
                s.hypot(c)
            };
            at(1_500.0) / at(500.0)
        };
        assert!(third(0.02) > 3.0 * third(1.0), "{} against {}", third(0.02), third(1.0));
    }

    #[test]
    fn presence_lifts_the_top_through_the_loop() {
        let mut flat = Power::new(design(0.6, false, 0.15), BASE);
        flat.set_controls(&PowerControls {
            presence: 0.0,
            ..PowerControls::default()
        });
        let mut bright = flat.clone();
        bright.set_controls(&PowerControls {
            presence: 1.0,
            ..PowerControls::default()
        });
        let db = |power: &Power, hz: f64| {
            let (re, im) = power.response(hz);
            20.0 * re.hypot(im).log10()
        };
        let lift = (db(&bright, 6_000.0) - db(&bright, 300.0)) - (db(&flat, 6_000.0) - db(&flat, 300.0));
        assert!(lift > 2.0, "Presence lifted the top by {lift} dB");
    }

    #[test]
    fn the_loop_holds_under_any_drive_and_silence_is_silence() {
        for feedback in [0.0, 0.3, 0.6] {
            for bias in [0.02, 0.15, 1.0] {
                let mut power = Power::new(design(feedback, true, bias), BASE);
                let mut buf = tone(80.0, 40.0, 0.2);
                power.run(&mut buf);
                assert!(buf.iter().all(|v| v.is_finite() && v.abs() < 4.0));
                power.reset();
                let mut quiet = vec![0.0; 8 * 480];
                power.run(&mut quiet);
                assert!(quiet.iter().all(|v| *v == 0.0));
            }
        }
    }
}
