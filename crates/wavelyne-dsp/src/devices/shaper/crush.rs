//! ⛔ **The crush shaper** — bit depth (lane A, 16 bits down to the floor) and sample rate (lane B,
//! 44.1 kHz down to the floor, 8.82 Hz at the lowest) each drawn (TASK-649).
//!
//! A push off centre before the steps (its resting value taken off after, so silence stays
//! silence), dither of one step before them, the rate's clock wandering by a seeded jitter, a
//! low-pass at the new rate's half before it drops (anti-aliasing, when asked), and a treble shelf
//! that darkens the top as the crush deepens.
//!
//! ⚠ The dither rides on the input's own activity (`Shaper::activity`), so a silent input stays
//! exactly silent: a crusher that hissed on nothing is one a producer takes off.

use super::state::BANDS;
use crate::device::CHANNELS;
use crate::filter::{Band, Svf};
use crate::rng;

/// ⛔ The crusher's settings for a block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CrushSettings {
    /// The fewest bits, 1 → 16.
    pub(crate) bits: f64,
    /// The lowest rate, Hz.
    pub(crate) rate_floor: f64,
    /// The push, −1 → 1 of a step… of full scale.
    pub(crate) bias: f64,
    /// Dither, 0 → 1 of a step.
    pub(crate) dither: f64,
    /// The clock's wander, 0 → 1 of a period.
    pub(crate) jitter: f64,
    /// A low-pass before the rate drops.
    pub(crate) anti_alias: bool,
    /// How far the top is taken off at the deepest crush, 0 → 1.
    pub(crate) darken: f64,
}

/// One channel of one band.
#[derive(Clone, Copy, Debug, Default)]
struct Channel {
    /// The held sample.
    held: f64,
    /// How far through the slow clock's period, 0 → 1.
    phase: f64,
    /// Where this period ends (1, moved by the jitter).
    period_end: f64,
    /// The anti-alias low-pass.
    guard: Svf,
    /// The darkening shelf.
    shelf: Svf,
}

/// ⛔ **The crush shaper's state.**
#[derive(Clone, Debug)]
pub(crate) struct Crush {
    /// `[band][channel]`.
    channels: [[Channel; CHANNELS]; BANDS],
    /// The jitter's and the dither's stream.
    draw: rng::Stream,
    /// The rate.
    rate: f64,
}

/// The stream's domain.
const DOMAIN: &str = "fx/shaper/crush";

impl Crush {
    /// A crusher at `rate`.
    pub(crate) fn new(rate: f64) -> Self {
        let channel = Channel {
            period_end: 1.0,
            ..Channel::default()
        };
        Self {
            channels: [[channel; CHANNELS]; BANDS],
            draw: rng::stream(0, DOMAIN),
            rate,
        }
    }

    /// Empty it, the stream back to its start from `seed`.
    pub(crate) fn reset(&mut self, seed: u64) {
        for channel in self.channels.iter_mut().flatten() {
            *channel = Channel {
                period_end: 1.0,
                ..Channel::default()
            };
        }
        self.draw = rng::stream(seed, DOMAIN);
    }

    /// ⛔ **One band's frame crushed** — `a` the bit lane, `b` the rate lane, `alive` the input's
    /// activity (0 on silence).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn process(
        &mut self,
        settings: &CrushSettings,
        band: usize,
        input: [f64; CHANNELS],
        a: f64,
        b: f64,
        depth: f64,
        alive: f64,
    ) -> [f64; CHANNELS] {
        // Lane A's top is 16 bits, its bottom the floor; lane B's top is 44.1 kHz, its bottom the
        // floor, on a log scale.
        let crush_a = depth * (1.0 - a);
        let crush_b = depth * (1.0 - b);
        let bits = (16.0 - settings.bits.clamp(1.0, 16.0)).mul_add(-crush_a, 16.0);
        let steps = (bits - 1.0).exp2();
        let floor = settings.rate_floor.clamp(1.0, 44_100.0);
        let slow_rate = 44_100.0 * (floor / 44_100.0).powf(crush_b);
        let step = slow_rate / self.rate;
        let darkening = settings.darken * crush_a.max(crush_b);
        let Some(pair) = self.channels.get_mut(band) else {
            return input;
        };
        let mut out = [0.0; CHANNELS];
        for (channel, state) in pair.iter_mut().enumerate() {
            let mut x = input[channel];
            if settings.anti_alias && step < 1.0 {
                state.guard.set(
                    Band::low_pass((slow_rate * 0.45).max(10.0), 0.707),
                    self.rate,
                );
                x = state.guard.process(x);
            }
            // ⚠ The slow clock: a new sample each time it passes the end of its period.
            if step >= 1.0 {
                state.held = x;
            } else {
                state.phase += step;
                if state.phase >= state.period_end {
                    state.phase -= state.period_end;
                    state.held = x;
                    state.period_end = if settings.jitter > 0.0 {
                        (settings.jitter * 0.5).mul_add(self.draw.bipolar(), 1.0)
                    } else {
                        1.0
                    };
                }
            }
            let dither = if settings.dither > 0.0 && alive > 0.0 {
                // ⚠ Triangular, one step wide at full Dither, and only while something plays.
                (self.draw.unit() - self.draw.unit()) * settings.dither * alive / steps
            } else {
                0.0
            };
            let quantise = |value: f64| (value * steps).round() / steps;
            let crushed = quantise(state.held + settings.bias + dither) - quantise(settings.bias);
            out[channel] = if darkening > 0.0 {
                state.shelf.set(
                    Band::high_shelf(3_000.0, 0.707, -24.0 * darkening),
                    self.rate,
                );
                state.shelf.process(crushed)
            } else {
                crushed
            };
        }
        out
    }
}
