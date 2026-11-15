//! ⛔⛔ **What reaches a listener before the tail** — `Wavelyne Reverb`'s
//! early reflections, its build-up, its input echoes and its shaped multitap
//! (TASK-643).
//!
//! ▶ **All of it is taps on the pre-delay line**, the one line the input is
//! already written into: an early reflection is the input heard again a few
//! milliseconds late from a wall; a slow build-up is the input fed to the tank
//! as a ramp of taps rather than once; an input echo is a tap heard before the
//! reverb; and the shaped mode is a long run of taps whose levels draw the
//! tail's envelope — gated, reverse, two-slope — with short diffusers after,
//! the way the early digital "nonlinear" programs were built.
//!
//! ⛔ **Every pattern is generated from a few numbers and a fixed seed**, never
//! a table of measured times: nothing here is a captured room
//! (`the_gate_suite`'s `no_device_carries_an_impulse_response`).

use crate::delay::{AllPass, DelayLine};
use crate::rng;

/// ⛔ How many reflections a channel's pattern has at most.
pub(crate) const EARLY_TAPS: usize = 18;

/// One reflection: how late, in seconds at unit size, and how loud.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Reflection {
    /// How late, in seconds, at an Early Size of 100 %.
    seconds: f64,
    /// How loud.
    gain: f64,
    /// Whether it is heard from the other side's input.
    crossed: bool,
}

/// ⛔ **What one early-reflection pattern is made from.**
#[derive(Clone, Copy, Debug, PartialEq)]
struct PatternShape {
    /// How many reflections.
    count: usize,
    /// When the first arrives, in milliseconds.
    first_ms: f64,
    /// How long the pattern lasts, in milliseconds.
    span_ms: f64,
    /// How far the last falls below the first, in decibels.
    fall_db: f64,
    /// How the reflections bunch: `1.0` even, above it late, below it early.
    curve: f64,
    /// How far each strays from its place, as a fraction of a gap.
    jitter: f64,
}

/// ⛔ **The ten patterns**, in the Early Pattern selector's order.
const PATTERNS: [PatternShape; 10] = [
    // A small room: a dozen close walls.
    PatternShape {
        count: 12,
        first_ms: 2.0,
        span_ms: 25.0,
        fall_db: 12.0,
        curve: 1.2,
        jitter: 0.4,
    },
    // A medium room.
    PatternShape {
        count: 14,
        first_ms: 4.0,
        span_ms: 45.0,
        fall_db: 12.0,
        curve: 1.1,
        jitter: 0.4,
    },
    // A large room.
    PatternShape {
        count: 16,
        first_ms: 7.0,
        span_ms: 80.0,
        fall_db: 14.0,
        curve: 1.0,
        jitter: 0.35,
    },
    // The front of a hall: sparse first, then gathering.
    PatternShape {
        count: 16,
        first_ms: 15.0,
        span_ms: 120.0,
        fall_db: 10.0,
        curve: 1.6,
        jitter: 0.3,
    },
    // A church: long and slow to gather.
    PatternShape {
        count: 18,
        first_ms: 20.0,
        span_ms: 180.0,
        fall_db: 9.0,
        curve: 0.8,
        jitter: 0.3,
    },
    // A slap: a few strong, late walls.
    PatternShape {
        count: 4,
        first_ms: 40.0,
        span_ms: 60.0,
        fall_db: 4.0,
        curve: 1.0,
        jitter: 0.1,
    },
    // Dense: many, close, level.
    PatternShape {
        count: 18,
        first_ms: 1.0,
        span_ms: 30.0,
        fall_db: 3.0,
        curve: 1.0,
        jitter: 0.5,
    },
    // Sparse: a few, far apart.
    PatternShape {
        count: 6,
        first_ms: 12.0,
        span_ms: 150.0,
        fall_db: 8.0,
        curve: 1.0,
        jitter: 0.4,
    },
    // A corridor: evenly spaced, a flutter.
    PatternShape {
        count: 10,
        first_ms: 6.0,
        span_ms: 70.0,
        fall_db: 15.0,
        curve: 1.0,
        jitter: 0.0,
    },
    // Scattered: anywhere across a fifth of a second.
    PatternShape {
        count: 18,
        first_ms: 3.0,
        span_ms: 200.0,
        fall_db: 12.0,
        curve: 1.0,
        jitter: 1.0,
    },
];

/// The longest any pattern lasts, in seconds at unit size.
pub(super) const LONGEST_PATTERN_S: f64 = 0.2;

/// ⛔ **The early reflections**, designed from a pattern, a size and a spread.
#[derive(Clone, Debug)]
pub(super) struct Early {
    /// Each channel's reflections.
    taps: [[Reflection; EARLY_TAPS]; 2],
    /// How many are in use.
    count: usize,
    /// What they were designed for: the pattern and the spread.
    designed: Option<(usize, usize)>,
    /// ⛔ The ambience's drift, per reflection — a smoothed random walk.
    drift: [[f64; EARLY_TAPS]; 2],
    /// Where each drift is heading.
    drift_target: [[f64; EARLY_TAPS]; 2],
    /// Samples until the drift draws again.
    countdown: usize,
    /// The drift's draws.
    rng: rng::Stream,
}

impl Early {
    /// Nothing designed yet.
    pub(super) fn new() -> Self {
        Self {
            taps: [[Reflection::default(); EARLY_TAPS]; 2],
            count: 0,
            designed: None,
            drift: [[0.0; EARLY_TAPS]; 2],
            drift_target: [[0.0; EARLY_TAPS]; 2],
            countdown: 0,
            rng: rng::stream(0, "reverb/early-drift"),
        }
    }

    /// ⛔ **The pattern, designed** — only when the pattern or the spread
    /// moved. ⚠ Deterministic: the same pattern is the same reflections in
    /// every project, from a seed of its own.
    ///
    /// ▶ **Spread decorrelates the two sides**: at 1 they hear the same
    /// walls, at 7 each side its own — the register's seven early-reflection
    /// spacing variations.
    pub(super) fn design(&mut self, pattern: usize, spread: usize) {
        let pattern = pattern.min(PATTERNS.len() - 1);
        let spread = spread.clamp(1, 7);
        if self.designed == Some((pattern, spread)) {
            return;
        }
        self.designed = Some((pattern, spread));
        let shape = PATTERNS[pattern];
        let count = shape.count.min(EARLY_TAPS);
        self.count = count;
        #[allow(clippy::cast_precision_loss)]
        let apart = f64::from(u32::try_from(spread - 1).unwrap_or(0)) / 6.0;
        let mut left = rng::stream(pattern as u64, "reverb/early");
        let mut right = rng::stream(pattern as u64 + 100, "reverb/early");
        let mut energy = [0.0_f64; 2];
        for index in 0..count {
            #[allow(clippy::cast_precision_loss)]
            let place = (index as f64 + 0.5) / count as f64;
            let mut left_at = 0.0;
            for (side, stream) in [&mut left, &mut right].into_iter().enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let stray = stream.bipolar() * shape.jitter * 0.5 / count.max(1) as f64;
                let own = (place + stray).clamp(0.0, 1.0).powf(shape.curve);
                // ⚠ The right side starts from the left's walls and moves
                // towards its own as the spread opens.
                let at = if side == 0 {
                    left_at = own;
                    own
                } else {
                    (1.0 - apart).mul_add(left_at, apart * own)
                };
                let seconds = (shape.first_ms + at * (shape.span_ms - shape.first_ms)) / 1_000.0;
                let fall = crate::level::from_db(-shape.fall_db * at);
                // ⚠ Alternate signs, so the pattern is not a click repeated.
                let sign = if (index + side).is_multiple_of(2) {
                    1.0
                } else {
                    -0.8
                };
                let gain = fall * sign;
                self.taps[side][index] = Reflection {
                    seconds,
                    gain,
                    crossed: index % 3 == 2,
                };
                energy[side] = gain.mul_add(gain, energy[side]);
            }
        }
        // ⛔ **Unit energy per side**, so a pattern of four strong walls and
        // one of eighteen quiet ones are heard at the same level.
        for (side, total) in energy.iter().enumerate() {
            let scale = 1.0 / total.max(1e-12).sqrt();
            for tap in self.taps[side].iter_mut().take(count) {
                tap.gain *= scale;
            }
        }
    }

    /// ⛔ TASK-679C: **each reflection as [`Self::read`] places it**, without the drift: its
    /// arrival in seconds (`base_s` the pre-delay, at `size`) and its gain × `level`, per side.
    /// The count written; nothing allocated.
    pub(super) fn taps(
        &self,
        base_s: f64,
        size: f64,
        level: f64,
        out: &mut [[(f64, f64); EARLY_TAPS]; 2],
    ) -> usize {
        for (side, row) in out.iter_mut().enumerate() {
            for (slot, tap) in row.iter_mut().zip(self.taps[side].iter()).take(self.count) {
                *slot = (tap.seconds.mul_add(size, base_s), tap.gain * level);
            }
        }
        self.count
    }

    /// Back to rest: the drift recentred and its stream restarted.
    pub(super) fn reset(&mut self) {
        self.drift = [[0.0; EARLY_TAPS]; 2];
        self.drift_target = [[0.0; EARLY_TAPS]; 2];
        self.countdown = 0;
        self.rng = rng::stream(0, "reverb/early-drift");
    }

    /// ⛔ **One frame of the reflections**, read from the two pre-delay
    /// lines `base` samples back plus each reflection's own delay at `size`.
    ///
    /// ⚠ With `drifting`, each reflection's time wanders by up to 3 % —
    /// the ambience's time-varying reflections.
    pub(super) fn read(
        &mut self,
        lines: [&DelayLine; 2],
        base: f64,
        size: f64,
        drifting: bool,
        sample_rate: f64,
    ) -> [f64; 2] {
        if drifting {
            self.drift_step(sample_rate);
        }
        let mut out = [0.0_f64; 2];
        for (side, slot) in out.iter_mut().enumerate() {
            for (index, tap) in self.taps[side].iter().take(self.count).enumerate() {
                let wander = if drifting {
                    0.03f64.mul_add(self.drift[side][index], 1.0)
                } else {
                    1.0
                };
                let delay = tap.seconds * size * wander * sample_rate + base;
                let from = if tap.crossed { 1 - side } else { side };
                *slot += lines[from].read(delay.max(1.0)) * tap.gain;
            }
        }
        out
    }

    /// The drift, one sample on: new targets twice a second.
    fn drift_step(&mut self, sample_rate: f64) {
        if self.countdown == 0 {
            for target in self.drift_target.iter_mut().flatten() {
                *target = self.rng.bipolar();
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let every = (sample_rate * 0.5).max(1.0) as usize;
            self.countdown = every;
        }
        self.countdown -= 1;
        let pole = (-core::f64::consts::TAU * 0.6 / sample_rate).exp();
        for (drift, target) in self
            .drift
            .iter_mut()
            .flatten()
            .zip(self.drift_target.iter().flatten())
        {
            *drift = pole.mul_add(*drift - target, *target);
        }
    }
}

/// ⛔ How many taps a build-up ramp reads.
pub(super) const BUILD_TAPS: usize = 16;

/// ⛔⛔ **A slow build, as a ramp of taps** — the Attack control.
///
/// ▶ The tank is fed the input not once but sixteen times across the attack,
/// each a little louder than the last: the impulse response becomes the tank's
/// own, smeared by a rising ramp, so the reverb swells in over the attack time
/// and a long one sounds like a reverse swell. ⚠ Unit energy, so a slow build
/// is as loud as an instant one.
#[derive(Clone, Copy, Debug)]
pub(super) struct BuildUp {
    /// Each tap's delay, as a fraction of the attack, and its gain.
    taps: [(f64, f64); BUILD_TAPS],
}

impl BuildUp {
    /// The ramp.
    pub(super) fn new() -> Self {
        let mut stream = rng::stream(7, "reverb/build-up");
        let mut taps = [(0.0, 0.0); BUILD_TAPS];
        let mut energy = 0.0;
        for (index, tap) in taps.iter_mut().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let place = (index as f64 + 0.5 + 0.3 * stream.bipolar()) / BUILD_TAPS as f64;
            // ⚠ Rising towards the end: the latest tap is the loudest.
            *tap = (place.clamp(0.0, 1.0), place.clamp(0.0, 1.0));
            energy += tap.1 * tap.1;
        }
        let scale = 1.0 / f64::sqrt(energy);
        for tap in &mut taps {
            tap.1 *= scale;
        }
        Self { taps }
    }

    /// One frame of the ramp from `line`, `base` samples back, over
    /// `attack` samples.
    pub(super) fn read(&self, line: &DelayLine, base: f64, attack: f64) -> f64 {
        self.taps.iter().fold(0.0, |sum, (at, gain)| {
            line.read(at.mul_add(attack, base).max(0.0))
                .mul_add(*gain, sum)
        })
    }
}

/// ⛔ **The input-echo patterns**: each a list of `(fraction of the Echo
/// Time, level)`, up to six taps — the register's seven patterns, ours.
pub(super) const ECHO_PATTERNS: [&[(f64, f64)]; 7] = [
    &[(1.0, 1.0), (2.0, 0.6)],
    &[(1.0 / 3.0, 1.0), (2.0 / 3.0, 0.8), (1.0, 0.6)],
    &[(0.5, 1.0), (0.75, 0.7), (1.0, 0.9), (1.5, 0.5)],
    &[(0.25, 1.0), (0.5, 0.8), (0.75, 0.6), (1.0, 0.45)],
    &[
        (0.2, 0.5),
        (0.45, 0.8),
        (0.6, 0.6),
        (0.85, 1.0),
        (1.3, 0.5),
        (1.7, 0.35),
    ],
    &[(0.4, 0.3), (0.7, 0.5), (1.0, 0.7), (1.3, 1.0)],
    &[(0.3, 1.0), (0.8, 0.7), (1.2, 0.45), (1.6, 0.3), (2.0, 0.2)],
];

/// The longest an input echo reaches, as a multiple of the Echo Time.
pub(super) const LONGEST_ECHO: f64 = 2.0;

/// ⛔ How many taps the shaped engine reads per side.
pub(super) const SHAPED_TAPS: usize = 32;

/// ⛔ The longest tail the shaped engine draws, in seconds.
pub(super) const SHAPED_LONGEST_S: f64 = 2.0;

/// ⛔⛔ **The shaped multitap** — the gated, reverse and two-slope tails of
/// the Shaped Tail mode.
///
/// ▶ **A run of taps across the tail's length, each at the level the shape
/// asks for at that moment**, then short diffusers per side to smear them into
/// a wash. The shape runs from a rising (reverse) envelope through a flat one
/// (gated) to a natural exponential decay; a break point lets the natural
/// decay fall in two slopes. ⚠ Unlike the tank, this is finite by design: the
/// tail ends where it is drawn to end, which is what a gated reverb is.
#[derive(Clone, Debug)]
pub(super) struct Shaped {
    /// What it reads from, per side.
    lines: [DelayLine; 2],
    /// Each tap: its delay as a fraction of the length, and its level.
    taps: [[(f64, f64); SHAPED_TAPS]; 2],
    /// What the taps were drawn for: shape, break time, break level.
    drawn: Option<[u64; 3]>,
    /// The short diffusers after, per side.
    diffusers: [[AllPass; 3]; 2],
}

impl Shaped {
    /// Sized for `sample_rate`. Allocates.
    pub(super) fn new(sample_rate: f64) -> Self {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let capacity = (SHAPED_LONGEST_S * 1.1 * sample_rate) as usize + 16;
        let scale = sample_rate / 48_000.0;
        let lengths = [113.0, 197.0, 283.0];
        Self {
            lines: [DelayLine::new(capacity), DelayLine::new(capacity)],
            taps: [[(0.0, 0.0); SHAPED_TAPS]; 2],
            drawn: None,
            diffusers: core::array::from_fn(|side| {
                core::array::from_fn(|index| {
                    #[allow(clippy::cast_precision_loss)]
                    let skew = 1.0 + 0.07 * side as f64;
                    AllPass::new((lengths[index] * scale * skew).round(), 0.6)
                })
            }),
        }
    }

    /// Empty.
    pub(super) fn reset(&mut self) {
        for line in &mut self.lines {
            line.reset();
        }
        for stage in self.diffusers.iter_mut().flatten() {
            stage.reset();
        }
    }

    /// ⛔ **The envelope at `at` (0 … 1 across the tail)**, linear.
    ///
    /// `shape` runs −1 (reverse) … 0 (gated) … +1 (natural); `break_at` and
    /// `break_db` place a natural decay's second slope (`break_at` of zero is
    /// one slope).
    pub(super) fn envelope(at: f64, shape: f64, break_at: f64, break_db: f64) -> f64 {
        let at = at.clamp(0.0, 1.0);
        let shape = shape.clamp(-1.0, 1.0);
        // ⚠ The natural decay reaches −60 dB at the end; with a break, it
        // reaches `break_db` at `break_at` first and −60 dB at the end.
        let natural_db = if break_at > 0.0 && break_at < 1.0 {
            if at <= break_at {
                break_db * at / break_at
            } else {
                break_db + (-60.0 - break_db) * (at - break_at) / (1.0 - break_at)
            }
        } else {
            -60.0 * at
        };
        let natural = crate::level::from_db(natural_db);
        let reverse = crate::level::from_db(-30.0 * (1.0 - at));
        if shape >= 0.0 {
            shape.mul_add(natural, 1.0 - shape).clamp(0.0, 1.0)
        } else {
            (1.0 + shape).mul_add(1.0, -shape * reverse)
        }
    }

    /// ⛔ **The taps, drawn** — only when the shape moved.
    pub(super) fn draw(&mut self, shape: f64, break_at: f64, break_db: f64) {
        let key = [shape.to_bits(), break_at.to_bits(), break_db.to_bits()];
        if self.drawn == Some(key) {
            return;
        }
        self.drawn = Some(key);
        let mut stream = rng::stream(11, "reverb/shaped");
        for side in 0..2 {
            let mut energy = 0.0;
            for index in 0..SHAPED_TAPS {
                #[allow(clippy::cast_precision_loss)]
                let at = ((index as f64 + 0.5 + 0.45 * stream.bipolar()) / SHAPED_TAPS as f64)
                    .clamp(0.0, 1.0);
                let level = Self::envelope(at, shape, break_at, break_db);
                let sign = if (index + side).is_multiple_of(2) {
                    1.0
                } else {
                    -1.0
                };
                self.taps[side][index] = (at, level * sign);
                energy += level * level;
            }
            let scale = 1.0 / energy.max(1e-12).sqrt();
            for tap in &mut self.taps[side] {
                tap.1 *= scale;
            }
        }
    }

    /// One frame: `input` in, the shaped tail `length` samples long out.
    pub(super) fn process(&mut self, input: [f64; 2], length: f64) -> [f64; 2] {
        let mut out = [0.0_f64; 2];
        for side in 0..2 {
            self.lines[side].write(input[side]);
            let line = &self.lines[side];
            let mut sum = 0.0;
            for (at, gain) in &self.taps[side] {
                sum = line.read((at * length).max(1.0)).mul_add(*gain, sum);
            }
            for stage in &mut self.diffusers[side] {
                sum = stage.process(sum);
            }
            out[side] = sum;
        }
        out
    }

    /// The longest tail it can draw, in samples.
    pub(super) fn capacity(&self) -> f64 {
        self.lines[0].max_delay()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_shape_draws_the_envelope_it_names() {
        // ⛔ Natural falls, gated holds, reverse rises.
        let natural = |at| Shaped::envelope(at, 1.0, 0.0, -20.0);
        let gated = |at| Shaped::envelope(at, 0.0, 0.0, -20.0);
        let reverse = |at| Shaped::envelope(at, -1.0, 0.0, -20.0);
        assert!(natural(0.1) > natural(0.9) * 100.0);
        assert!((gated(0.1) - gated(0.9)).abs() < 1e-9);
        assert!(reverse(0.9) > reverse(0.1) * 10.0);
        // ⚠ And a break point is two slopes: −20 dB at a quarter of the way,
        // not the −15 dB one slope would reach.
        let two = Shaped::envelope(0.25, 1.0, 0.25, -20.0);
        assert!((crate::level::to_db(two) - -20.0).abs() < 0.01);
    }

    #[test]
    fn every_pattern_is_unit_energy_and_spread_decorrelates() {
        for (pattern, shape) in PATTERNS.iter().enumerate() {
            let mut early = Early::new();
            early.design(pattern, 1);
            for side in 0..2 {
                let energy: f64 = early.taps[side]
                    .iter()
                    .take(early.count)
                    .map(|tap| tap.gain * tap.gain)
                    .sum();
                assert!((energy - 1.0).abs() < 1e-9, "{pattern}: {energy}");
            }
            // ⚠ At 1 both sides hear the same walls at the same times.
            for index in 0..early.count {
                assert!(
                    (early.taps[0][index].seconds - early.taps[1][index].seconds).abs() < 1e-12
                );
            }
            early.design(pattern, 7);
            let apart = (0..early.count)
                .filter(|index| {
                    (early.taps[0][*index].seconds - early.taps[1][*index].seconds).abs() > 1e-6
                })
                .count();
            assert!(apart > 0 || shape.jitter == 0.0, "{pattern}");
        }
    }
}
