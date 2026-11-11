//! ⛔⛔ **WAVELYNE SIREN'S MODULATION** — TASK-461: two ADSRs, three LFOs, the 16-step sequencer
//! and the 12-slot matrix that routes any of them to any of what moves.
//!
//! ⚠ **Every one per sample, every one from the sample count**: nothing here steps at a block
//! boundary, so the siren sounds the same whatever block the host hands it — the property
//! `instruments_hold_their_shape.rs` holds every instrument to.

use super::state::{SirenDestination, SirenSlot, DESTINATIONS, MATRIX_SLOTS, SOURCES};
use crate::rng;

/// ⚠ A release or a decay is "there" at 1 % of its distance — `ln 100` time constants.
const TIME_CONSTANTS: f64 = 4.605_170_185_988_091;
/// Below this an envelope in release has finished: −80 dB.
const FINISHED: f64 = 1e-4;

/// ⛔ **An ADSR's four settings, worked into per-sample steps** — once per block, off nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AdsrSteps {
    /// How far the attack climbs a sample.
    attack: f64,
    /// The decay's pole.
    decay: f64,
    /// The level it holds, `0.0 ..= 1.0`.
    sustain: f64,
    /// The release's pole.
    release: f64,
}

impl AdsrSteps {
    /// ⛔ Attack, decay and release in seconds (attack linear to full; decay and release to 1 %
    /// of their distance), sustain `0.0 ..= 1.0`, at `rate`.
    pub(crate) fn new(
        attack_s: f64,
        decay_s: f64,
        sustain: f64,
        release_s: f64,
        rate: f64,
    ) -> Self {
        let pole = |seconds: f64| (-TIME_CONSTANTS / (seconds.max(1e-4) * rate)).exp();
        Self {
            attack: 1.0 / (attack_s.max(0.0) * rate).max(1.0),
            decay: pole(decay_s),
            sustain: sustain.clamp(0.0, 1.0),
            release: pole(release_s),
        }
    }
}

/// Where an envelope is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stage {
    /// Silent, finished.
    #[default]
    Idle,
    /// Climbing.
    Attack,
    /// Falling to the sustain, and holding it.
    Decay,
    /// Let go.
    Release,
}

/// ⛔ **One ADSR** — linear attack, exponential decay and release.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Adsr {
    /// Where it is.
    stage: Stage,
    /// Its level, `0.0 ..= 1.0`.
    pub(crate) level: f64,
    /// ⛔ TASK-437T: **its release stretched by a note-off's velocity**, or `None` for a key
    /// let go at no particular speed — whose release is the control's, to the bit.
    stretched: Option<Stretched>,
}

/// ⛔ A release `by` times as long as the control's: its pole, and the control's pole it was
/// worked from — worked again only when the control moves, never a `powf` a sample.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stretched {
    by: f64,
    pole: f64,
    pole_for: f64,
}

impl Stretched {
    /// The release pole for the control's `release`: a one-pole `by` times as long is its
    /// `1 / by`-th power.
    fn pole(&mut self, release: f64) -> f64 {
        if self.pole_for.to_bits() != release.to_bits() {
            self.pole = release.powf(1.0 / self.by);
            self.pole_for = release;
        }
        self.pole
    }
}

impl Adsr {
    /// ⛔ **Struck** — from where it is, so a retrigger never clicks.
    pub(crate) fn trigger(&mut self) {
        self.stage = Stage::Attack;
        self.stretched = None;
    }

    /// ⛔ **Let go.**
    pub(crate) fn release(&mut self) {
        if self.stage != Stage::Idle {
            self.stage = Stage::Release;
        }
    }

    /// ⛔ **Let go, the release `stretch` times as long** — TASK-437T
    /// (`crate::device::release_stretch`). ⚠ At exactly 1.0 it is [`Self::release`].
    pub(crate) fn release_by(&mut self, stretch: f32) {
        if self.stage == Stage::Idle {
            return;
        }
        self.release();
        if stretch.is_finite() && stretch > 0.0 && stretch != 1.0 {
            self.stretched = Some(Stretched {
                by: f64::from(stretch),
                pole: 0.0,
                pole_for: f64::NAN,
            });
        }
    }

    /// Whether it has finished sounding.
    pub(crate) fn finished(&self) -> bool {
        self.stage == Stage::Idle
    }

    /// ⛔ **One sample.**
    #[inline]
    pub(crate) fn tick(&mut self, steps: &AdsrSteps) -> f64 {
        match self.stage {
            Stage::Idle => self.level = 0.0,
            Stage::Attack => {
                self.level += steps.attack;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                self.level = steps
                    .decay
                    .mul_add(self.level - steps.sustain, steps.sustain);
                // ⚠ A sustain of nothing is a struck sound: it finishes, rather than holding a
                // voice at −200 dB for ever.
                if steps.sustain <= 0.0 && self.level < FINISHED {
                    self.level = 0.0;
                    self.stage = Stage::Idle;
                }
            }
            Stage::Release => {
                let release = match self.stretched.as_mut() {
                    Some(stretched) => stretched.pole(steps.release),
                    None => steps.release,
                };
                self.level *= release;
                if self.level < FINISHED {
                    self.level = 0.0;
                    self.stage = Stage::Idle;
                }
            }
        }
        self.level
    }
}

/// The LFO shapes, in the LFO Shape controls' order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LfoShape {
    /// A sine.
    Sine,
    /// A triangle, from the bottom up.
    Triangle,
    /// A rising saw.
    Saw,
    /// A falling ramp.
    Ramp,
    /// A square, high for the first half.
    Square,
    /// A value drawn at the top of each cycle and held: sample and hold, seeded.
    Hold,
}

/// The LFO Shape controls' labels.
pub(crate) const LFO_SHAPES: [&str; 6] = ["Sine", "Triangle", "Saw", "Ramp", "Square", "S&H"];

impl LfoShape {
    /// The shape at a control's index.
    pub(crate) const fn at(index: usize) -> Self {
        match index {
            0 => Self::Sine,
            1 => Self::Triangle,
            2 => Self::Saw,
            3 => Self::Ramp,
            4 => Self::Square,
            _ => Self::Hold,
        }
    }
}

/// ⛔ **One LFO** — a phase, and the value S&H holds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Lfo {
    /// Where it is, `0.0 .. 1.0`.
    pub(crate) phase: f64,
    /// What S&H holds, `-1.0 ..= 1.0`.
    held: f64,
    /// How many cycles it has turned — what S&H draws its value from.
    cycles: u64,
}

impl Lfo {
    /// ⛔ **Its value now**, `-1.0 ..= 1.0`.
    #[inline]
    pub(crate) fn value(&self, shape: LfoShape) -> f64 {
        let p = self.phase;
        match shape {
            LfoShape::Sine => (core::f64::consts::TAU * p).sin(),
            LfoShape::Triangle => {
                if p < 0.5 {
                    p.mul_add(4.0, -1.0)
                } else {
                    p.mul_add(-4.0, 3.0)
                }
            }
            LfoShape::Saw => p.mul_add(2.0, -1.0),
            LfoShape::Ramp => p.mul_add(-2.0, 1.0),
            LfoShape::Square => {
                if p < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            LfoShape::Hold => self.held,
        }
    }

    /// ⛔ **One sample on, by `step` cycles** — and at the top of a cycle a new S&H value, drawn
    /// from `seed` and the cycle's own count, so the hundredth is the hundredth however it was
    /// reached (never a stream drawn in call order).
    #[inline]
    pub(crate) fn advance(&mut self, step: f64, seed: u64, domain: &str) {
        let next = self.phase + step.max(0.0);
        if next >= 1.0 {
            self.cycles = self.cycles.wrapping_add(next.floor() as u64);
            self.held = draw(seed, domain, self.cycles);
        }
        self.phase = next.fract();
    }

    /// ⛔ **Put at `phase`** — a synced LFO read from the transport. ⚠ A new cycle still draws.
    #[inline]
    pub(crate) fn place(&mut self, phase: f64, cycle: u64, seed: u64, domain: &str) {
        if cycle != self.cycles {
            self.cycles = cycle;
            self.held = draw(seed, domain, cycle);
        }
        self.phase = phase.rem_euclid(1.0);
    }

    /// From the top, holding nothing.
    pub(crate) fn restart(&mut self) {
        *self = Self::default();
    }
}

/// ⛔ A value `-1.0 ..= 1.0` for the `cycle`-th draw of `domain` under `seed`.
fn draw(seed: u64, domain: &str, cycle: u64) -> f64 {
    let mut stream = rng::stream(seed ^ cycle.wrapping_mul(0x9E37_79B9_7F4A_7C15), domain);
    stream.bipolar()
}

/// How many sources the matrix reads.
pub(crate) const SOURCE_COUNT: usize = SOURCES.len();
/// How many destinations it writes.
pub(crate) const DESTINATION_COUNT: usize = DESTINATIONS.len();

/// ⛔ **The matrix, once** — each slot's source times its depth, summed per destination.
///
/// ⚠ `sources` is in [`SOURCES`]' order; the answer is in [`DESTINATIONS`]' order.
#[inline]
pub(crate) fn route(
    matrix: &[SirenSlot; MATRIX_SLOTS],
    sources: &[f64; SOURCE_COUNT],
) -> [f64; DESTINATION_COUNT] {
    let mut out = [0.0; DESTINATION_COUNT];
    for slot in matrix {
        if slot.destination == SirenDestination::None {
            continue;
        }
        let value = sources[slot.source.index()];
        out[slot.destination.index()] += value * f64::from(slot.depth);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::state::{SirenSlot, SirenSource};
    use super::*;

    const RATE: f64 = 48_000.0;

    /// ⛔ The attack reaches full in its time, the decay falls to 1 % of its way to the sustain in
    /// its time, and the release to 1 % in its — within a sample or two.
    #[test]
    fn each_segment_takes_the_time_it_says() {
        let steps = AdsrSteps::new(0.010, 0.050, 0.5, 0.200, RATE);
        let mut env = Adsr::default();
        env.trigger();
        let mut n = 0;
        while env.tick(&steps) < 1.0 {
            n += 1;
        }
        assert!((n as f64 - 0.010 * RATE).abs() <= 2.0, "attack took {n}");
        let mut n = 0;
        while env.tick(&steps) > 0.5 + 0.5 * 0.01 {
            n += 1;
        }
        assert!((n as f64 - 0.050 * RATE).abs() <= 2.0, "decay took {n}");
        env.release();
        let from = env.level;
        let mut n = 0;
        while env.tick(&steps) > from * 0.01 {
            n += 1;
        }
        assert!((n as f64 - 0.200 * RATE).abs() <= 2.0, "release took {n}");
        while !env.finished() {
            env.tick(&steps);
        }
        assert_eq!(env.level, 0.0);
    }

    /// ⛔ A retrigger climbs from where it is: no step in the level.
    #[test]
    fn a_retrigger_never_jumps() {
        let steps = AdsrSteps::new(0.005, 0.1, 0.3, 0.5, RATE);
        let mut env = Adsr::default();
        env.trigger();
        for _ in 0..4_000 {
            env.tick(&steps);
        }
        env.release();
        for _ in 0..1_000 {
            env.tick(&steps);
        }
        let before = env.level;
        env.trigger();
        let after = env.tick(&steps);
        assert!((after - before).abs() < 0.01, "{before} → {after}");
    }

    /// ⛔ Each shape is what it says at its quarter points, and S&H holds a seeded value per cycle
    /// that two runs agree on and two seeds do not.
    #[test]
    fn the_lfo_shapes_and_the_seeded_hold() {
        let at = |phase: f64, shape: LfoShape| {
            let lfo = Lfo {
                phase,
                ..Lfo::default()
            };
            lfo.value(shape)
        };
        assert!((at(0.25, LfoShape::Sine) - 1.0).abs() < 1e-12);
        assert!((at(0.0, LfoShape::Triangle) + 1.0).abs() < 1e-12);
        assert!((at(0.5, LfoShape::Triangle) - 1.0).abs() < 1e-12);
        assert!((at(0.75, LfoShape::Saw) - 0.5).abs() < 1e-12);
        assert!((at(0.75, LfoShape::Ramp) + 0.5).abs() < 1e-12);
        assert_eq!(at(0.25, LfoShape::Square), 1.0);
        assert_eq!(at(0.75, LfoShape::Square), -1.0);
        let run = |seed: u64| {
            let mut lfo = Lfo::default();
            let mut held = Vec::new();
            for _ in 0..(RATE as usize) {
                lfo.advance(10.0 / RATE, seed, "siren/test");
                held.push(lfo.value(LfoShape::Hold));
            }
            held
        };
        let (a, b, c) = (run(7), run(7), run(8));
        assert_eq!(a, b);
        assert_ne!(a, c);
        let mut distinct: Vec<i64> = a.iter().map(|x| (x * 1e9) as i64).collect();
        distinct.dedup();
        assert!(
            distinct.len() >= 9,
            "ten cycles held {} values",
            distinct.len()
        );
    }

    /// ⛔ The matrix sums each slot's source times its depth into its destination, and nothing else.
    #[test]
    fn the_matrix_routes_what_it_is_told() {
        let mut matrix = [SirenSlot::default(); MATRIX_SLOTS];
        matrix[0] = SirenSlot {
            source: SirenSource::Lfo2,
            destination: SirenDestination::Pitch,
            depth: 0.5,
        };
        matrix[5] = SirenSlot {
            source: SirenSource::Velocity,
            destination: SirenDestination::Pitch,
            depth: -0.25,
        };
        matrix[11] = SirenSlot {
            source: SirenSource::Env2,
            destination: SirenDestination::Tone,
            depth: 1.0,
        };
        let mut sources = [0.0; SOURCE_COUNT];
        sources[SirenSource::Lfo2.index()] = 0.8;
        sources[SirenSource::Velocity.index()] = 1.0;
        sources[SirenSource::Env2.index()] = 0.3;
        let out = route(&matrix, &sources);
        assert!((out[SirenDestination::Pitch.index()] - (0.4 - 0.25)).abs() < 1e-7);
        assert!((out[SirenDestination::Tone.index()] - 0.3).abs() < 1e-7);
        let others: f64 = out
            .iter()
            .enumerate()
            .filter(|(at, _)| {
                *at != SirenDestination::Pitch.index() && *at != SirenDestination::Tone.index()
            })
            .map(|(_, value)| value.abs())
            .sum();
        assert_eq!(others, 0.0);
    }
}
