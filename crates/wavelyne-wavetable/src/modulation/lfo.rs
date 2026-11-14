//! ⛔ **The ten LFOs** — six fixed shapes, a drawn one, a two-dimensional path, two chaotic
//! attractors and random steps (sample-and-hold of noise); free, retriggered, once through, looped
//! from a loop-back point while the key is held or for ever, or locked to the song's position;
//! poly or mono; forward, reverse or ping-pong; delay, rise, smooth, swing and phase.
//!
//! ▶ **An LFO's value is a pure function of time.** Its position is the time since its
//! reference (the engine's sample clock when free, the song's position when locked to it, the
//! voice's note in poly, the last note — or the phrase's first — in mono) times its rate, through
//! its mode, swing and direction; its value is its shape there. Nothing is integrated, so the LFO
//! is the same however the host splits the stream, the chaotic kinds included ([`super::chaos`]).
//! Its **smooth** rounds the shape's corners by averaging it across a window of its own cycle —
//! still a pure function of where it is, so a mono LFO stays one LFO.
//!
//! ▶ **Two outputs.** Every LFO is a source twice: its value (`SourceId::LFO1 …`) and its second
//! axis (`SourceId::LFO1_X …`) — a path's horizontal, a chaotic system's second variable, and
//! for every other shape the same shape a quarter cycle on (a sine's cosine), so two outputs of
//! one LFO can draw a circle.

use super::chaos;
use super::shape::{Shape, BUSES};
use crate::noise::Random;
use crate::warp::floor;

/// The shapes. ⚠ Order is `params::modulation::LFO_SHAPES`'.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LfoShape {
    /// A sine.
    Sine,
    /// A triangle.
    Triangle,
    /// A ramp up.
    SawUp,
    /// A ramp down.
    SawDown,
    /// A square.
    Square,
    /// A new random value each cycle, held — sample-and-hold of noise.
    RandomSteps,
    /// ⛔ Its drawn shape (the patch's `LFOS` data; a sine until something is drawn).
    Drawn,
    /// ⛔ Its two-dimensional path (the patch's `LFOS` data; a circle until something is drawn).
    Path,
    /// The two-lobed chaotic attractor.
    Butterfly,
    /// The spiralling chaotic attractor.
    Spiral,
}

impl LfoShape {
    /// Every shape, in the selector's order.
    pub const ALL: [Self; 10] = [
        Self::Sine,
        Self::Triangle,
        Self::SawUp,
        Self::SawDown,
        Self::Square,
        Self::RandomSteps,
        Self::Drawn,
        Self::Path,
        Self::Butterfly,
        Self::Spiral,
    ];

    /// The shape at a selector's index; past the end is a sine.
    #[must_use]
    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or(Self::Sine)
    }

    /// ⛔ **A fixed shape's value at `phase` cycles**, `-1 ..= 1`. `seed` picks the random
    /// steps. The drawn, path and chaotic kinds need their data: [`Lfo::value`] reads them.
    #[must_use]
    pub fn value(self, phase: f64, seed: u64) -> f64 {
        if !phase.is_finite() {
            return 0.0;
        }
        let cycle = floor(phase);
        let within = phase - cycle;
        match self {
            Self::Triangle => 1.0 - 4.0 * (within - 0.5).abs(),
            Self::SawUp => 2.0 * within - 1.0,
            Self::SawDown => 1.0 - 2.0 * within,
            Self::Square => {
                if within < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            Self::RandomSteps => {
                #[allow(clippy::cast_possible_truncation)]
                let index = cycle as i64 as u64;
                Random::new(seed ^ index.wrapping_mul(0x9E37_79B9_7F4A_7C15)).bipolar()
            }
            Self::Sine | Self::Drawn | Self::Path | Self::Butterfly | Self::Spiral => {
                (core::f64::consts::TAU * within).sin()
            }
        }
    }
}

/// How the LFO runs. ⚠ Order is `params::modulation::LFO_MODES`'.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LfoMode {
    /// One phase for every voice, from the engine's clock.
    Free,
    /// Restarted at each note.
    Retrigger,
    /// Restarted at each note, and held at its end after one cycle.
    OneShot,
    /// ⛔ Once through, then round from its loop start to its end while the key is held; let
    /// go, on to its end, where it stays — an envelope with a loop-back point.
    SustainLoop,
    /// Once through, then round from its loop start to its end for ever.
    LoopPoint,
    /// ⛔ Locked to the song's position: the same place in the bar every time it plays.
    SongPosition,
}

impl LfoMode {
    /// Every mode, in the selector's order.
    pub const ALL: [Self; 6] = [
        Self::Free,
        Self::Retrigger,
        Self::OneShot,
        Self::SustainLoop,
        Self::LoopPoint,
        Self::SongPosition,
    ];

    /// The mode at a selector's index; past the end is Free.
    #[must_use]
    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or(Self::Free)
    }

    /// Whether the mode counts from a note (rather than the clock or the song).
    #[must_use]
    pub const fn counts_from_note(self) -> bool {
        !matches!(self, Self::Free | Self::SongPosition)
    }
}

/// Which way it runs. ⚠ Order is `params::modulation::LFO_DIRECTIONS`'.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Direction {
    /// Forward.
    #[default]
    Forward,
    /// Backward.
    Reverse,
    /// Forward then backward, a cycle each way.
    PingPong,
}

impl Direction {
    /// The direction at a selector's index; past the end is forward.
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Reverse,
            2 => Self::PingPong,
            _ => Self::Forward,
        }
    }
}

/// ⛔ Where an LFO's time is measured from, now — what the voice works out each tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LfoTime {
    /// Seconds since its reference (the clock, the song's start, or the trigger).
    pub elapsed: f64,
    /// Seconds since the note that started it — what the delay and the rise count.
    pub age: f64,
    /// Seconds since the key was let go, once it is.
    pub released_ago: Option<f64>,
}

/// ⛔ What an LFO's controls say.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lfo {
    /// The shape.
    pub shape: LfoShape,
    /// Cycles a second.
    pub hz: f64,
    /// How it runs.
    pub mode: LfoMode,
    /// The start phase, in cycles.
    pub phase: f64,
    /// The delay before it rises, in seconds.
    pub delay: f64,
    /// The rise to full depth, in seconds.
    pub rise: f64,
    /// How much its corners are rounded, `0 ..= 1`.
    pub smooth: f64,
    /// Which way it runs.
    pub direction: Direction,
    /// How far every second cycle is pushed late, `0 ..= 1` (1 is a triplet feel).
    pub swing: f64,
    /// Where its loop starts, `0 ..= 1` of its cycle.
    pub loop_start: f64,
    /// ⛔ The shape buses' values, `-1 ..= 1` — what moves its drawn points.
    pub buses: [f64; BUSES],
}

impl Default for Lfo {
    fn default() -> Self {
        Self {
            shape: LfoShape::Sine,
            hz: 2.0,
            mode: LfoMode::Free,
            phase: 0.0,
            delay: 0.0,
            rise: 0.0,
            smooth: 0.0,
            direction: Direction::Forward,
            swing: 0.0,
            loop_start: 0.0,
            buses: [0.0; BUSES],
        }
    }
}

/// The furthest into its one cycle a held LFO sits.
const END: f64 = 0.999_999;

/// `u` cycles with every second cycle pushed late by `swing`.
fn swung(u: f64, swing: f64) -> f64 {
    if swing <= 0.0 {
        return u;
    }
    let first = 0.5 + swing.min(1.0) / 6.0;
    let pair = floor(u / 2.0);
    let within = u - 2.0 * pair;
    let moved = if within < 2.0 * first {
        within / (2.0 * first)
    } else {
        1.0 + (within - 2.0 * first) / (2.0 - 2.0 * first)
    };
    2.0 * pair + moved
}

/// `u` cycles, once through and then round from `start` to the end.
fn looped(u: f64, start: f64) -> f64 {
    if u < 1.0 {
        return u;
    }
    let span = 1.0 - start;
    if span < 1e-6 {
        return END;
    }
    let past = (u - 1.0) / span;
    start + (past - floor(past)) * span
}

impl Lfo {
    /// ⛔ **Where it is**, in cycles, before its start phase: rate, swing, mode and direction.
    #[must_use]
    pub fn position(&self, time: &LfoTime) -> f64 {
        let hz = if self.hz.is_finite() { self.hz } else { 0.0 };
        let elapsed = if time.elapsed.is_finite() {
            time.elapsed
        } else {
            0.0
        };
        let u = swung(hz * elapsed, self.swing);
        let start = self.loop_start.clamp(0.0, 1.0);
        let p = match self.mode {
            LfoMode::Free | LfoMode::Retrigger | LfoMode::SongPosition => u,
            LfoMode::OneShot => u.min(END),
            LfoMode::LoopPoint => looped(u, start),
            LfoMode::SustainLoop => match time.released_ago {
                Some(ago) if ago.is_finite() => {
                    let at_release = swung(hz * (elapsed - ago).max(0.0), self.swing);
                    (looped(at_release, start) + (u - at_release)).min(END)
                }
                _ => looped(u, start),
            },
        };
        match self.direction {
            Direction::Forward => p,
            Direction::Reverse => -p,
            Direction::PingPong => {
                let q = p - 2.0 * floor(p / 2.0);
                if q < 1.0 {
                    q
                } else {
                    2.0 - q
                }
            }
        }
    }

    /// The shape and its second axis at `phase` cycles.
    fn raw(&self, phase: f64, seed: u64, drawn: &Shape, path: &Shape) -> (f64, f64) {
        match self.shape {
            LfoShape::Drawn if !drawn.is_empty() => (
                drawn.at_moved(phase, true, &self.buses).0,
                drawn.at_moved(phase + 0.25, true, &self.buses).0,
            ),
            LfoShape::Path if !path.is_empty() => path.at_moved(phase, true, &self.buses),
            LfoShape::Path => {
                let angle = core::f64::consts::TAU * (phase - floor(phase));
                (angle.sin(), angle.cos())
            }
            LfoShape::Butterfly => chaos::at(0, phase, seed),
            LfoShape::Spiral => chaos::at(1, phase, seed),
            shape => (shape.value(phase, seed), shape.value(phase + 0.25, seed)),
        }
    }

    /// ⛔⛔ **Its value and its second axis, `-1 ..= 1`**, at `time`. `seed` picks its random
    /// steps and where in a chaotic loop it starts; `drawn` and `path` are its data.
    #[must_use]
    pub fn value(&self, time: &LfoTime, seed: u64, drawn: &Shape, path: &Shape) -> (f64, f64) {
        let phase = self.position(time) + self.phase;
        let width = self.smooth.clamp(0.0, 1.0) * 0.5;
        let (main, second) = if width > 0.0 {
            // ⚠ Eight readings across the window, averaged: corners rounded, still a pure
            // function of where it is.
            let mut sum = (0.0, 0.0);
            for step in 0..8 {
                let at = phase + width * ((f64::from(step) + 0.5) / 8.0 - 0.5);
                let (a, b) = self.raw(at, seed, drawn, path);
                sum = (sum.0 + a, sum.1 + b);
            }
            (sum.0 / 8.0, sum.1 / 8.0)
        } else {
            self.raw(phase, seed, drawn, path)
        };
        let age = if time.age.is_finite() { time.age } else { 0.0 };
        let depth = if age < self.delay {
            0.0
        } else if self.rise > 0.0 {
            ((age - self.delay) / self.rise).min(1.0)
        } else {
            1.0
        };
        (depth * main, depth * second)
    }
}

#[cfg(test)]
mod tests {
    use super::super::shape::Point;
    use super::*;

    fn lfo(shape: LfoShape, mode: LfoMode) -> Lfo {
        Lfo {
            shape,
            mode,
            ..Lfo::default()
        }
    }

    fn at(lfo: &Lfo, elapsed: f64) -> f64 {
        let time = LfoTime {
            elapsed,
            age: elapsed,
            released_ago: None,
        };
        lfo.value(&time, 0, &Shape::default(), &Shape::default()).0
    }

    #[test]
    fn every_shape_stays_in_range_and_the_sine_is_a_sine() {
        chaos::prepare();
        for shape in LfoShape::ALL {
            let lfo = lfo(shape, LfoMode::Free);
            for step in 0..400 {
                let (a, b) = lfo.value(
                    &LfoTime {
                        elapsed: f64::from(step) / 37.0,
                        ..LfoTime::default()
                    },
                    9,
                    &Shape::default(),
                    &Shape::default(),
                );
                assert!(
                    (-1.0..=1.0).contains(&a) && (-1.0..=1.0).contains(&b),
                    "{shape:?}"
                );
            }
        }
        let sine = lfo(LfoShape::Sine, LfoMode::Free);
        assert!((at(&sine, 0.125) - 1.0).abs() < 1e-12);
        // Its second axis is a quarter cycle on: the cosine.
        let (_, second) = sine.value(&LfoTime::default(), 0, &Shape::default(), &Shape::default());
        assert!((second - 1.0).abs() < 1e-12);
    }

    #[test]
    fn free_follows_the_clock_and_retrigger_the_note() {
        let free = lfo(LfoShape::SawUp, LfoMode::Free);
        let time = LfoTime {
            elapsed: 0.25,
            age: 0.0,
            released_ago: None,
        };
        let none = Shape::default();
        assert!(free.value(&time, 0, &none, &none).0.abs() < 1e-12);
        let retrigger = lfo(LfoShape::SawUp, LfoMode::Retrigger);
        assert!((at(&retrigger, 0.0) + 1.0).abs() < 1e-12);
        let once = lfo(LfoShape::SawUp, LfoMode::OneShot);
        assert!(at(&once, 9.0) > 0.99);
    }

    #[test]
    fn the_delay_and_rise_bring_it_in() {
        let mut slow = lfo(LfoShape::Square, LfoMode::Retrigger);
        slow.delay = 0.5;
        slow.rise = 1.0;
        let none = Shape::default();
        let when = |age: f64| LfoTime {
            elapsed: 0.0,
            age,
            released_ago: None,
        };
        assert_eq!(slow.value(&when(0.2), 0, &none, &none).0, 0.0);
        assert!((slow.value(&when(1.0), 0, &none, &none).0.abs() - 0.5).abs() < 1e-12);
        assert!((slow.value(&when(2.0), 0, &none, &none).0.abs() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn random_steps_hold_a_cycle_and_follow_the_seed() {
        let shape = LfoShape::RandomSteps;
        assert_eq!(shape.value(3.1, 5), shape.value(3.9, 5));
        assert_ne!(shape.value(3.1, 5), shape.value(4.1, 5));
        assert_ne!(shape.value(3.1, 5), shape.value(3.1, 6));
    }

    #[test]
    fn a_drawn_lfo_plays_its_drawing_exactly_and_a_path_moves_in_two() {
        // ⛔ TASK-669's Verify: the drawn shape read back exactly, through the LFO.
        let drawn = Shape::new(vec![
            Point::at(0.0, 0.3),
            Point::at(0.25, -0.8),
            Point {
                step: true,
                ..Point::at(0.5, 0.6)
            },
            Point::at(0.75, -0.1),
        ])
        .expect("sound");
        let mut lfo = lfo(LfoShape::Drawn, LfoMode::Retrigger);
        lfo.hz = 1.0;
        for point in drawn.points() {
            for cycle in 0..3 {
                let time = LfoTime {
                    elapsed: f64::from(point.t) + f64::from(cycle),
                    ..LfoTime::default()
                };
                let (value, _) = lfo.value(&time, 0, &drawn, &Shape::default());
                assert!(
                    (value - f64::from(point.y)).abs() < 1e-12,
                    "{point:?} {value}"
                );
            }
        }
        // A path: its value is its vertical, its second axis its horizontal.
        let path = Shape::new(vec![
            Point {
                x: 1.0,
                ..Point::at(0.0, 0.0)
            },
            Point {
                x: 0.0,
                ..Point::at(0.25, 1.0)
            },
            Point {
                x: -1.0,
                ..Point::at(0.5, 0.0)
            },
            Point {
                x: 0.0,
                ..Point::at(0.75, -1.0)
            },
        ])
        .expect("sound");
        let walker = Lfo {
            shape: LfoShape::Path,
            hz: 1.0,
            ..Lfo::default()
        };
        let place = |t: f64| {
            walker.value(
                &LfoTime {
                    elapsed: t,
                    ..LfoTime::default()
                },
                0,
                &Shape::default(),
                &path,
            )
        };
        assert_eq!(place(0.25), (1.0, 0.0));
        assert_eq!(place(0.5), (0.0, -1.0));
        assert_eq!(place(1.0), (0.0, 1.0));
    }

    #[test]
    fn the_loops_the_direction_and_the_swing_do_what_they_say() {
        let mut saw = lfo(LfoShape::SawUp, LfoMode::LoopPoint);
        saw.hz = 1.0;
        saw.loop_start = 0.5;
        // Once through, then round the second half: 1.25 cycles in is half way round it.
        assert!(
            (saw.position(&LfoTime {
                elapsed: 1.25,
                ..LfoTime::default()
            }) - 0.75)
                .abs()
                < 1e-12
        );
        // Held, a sustain loop loops; let go, it runs to its end and stays.
        saw.mode = LfoMode::SustainLoop;
        let held = saw.position(&LfoTime {
            elapsed: 3.1,
            ..LfoTime::default()
        });
        assert!((0.5..1.0).contains(&held));
        let gone = saw.position(&LfoTime {
            elapsed: 30.0,
            age: 30.0,
            released_ago: Some(20.0),
        });
        assert!((gone - END).abs() < 1e-12);
        let just = saw.position(&LfoTime {
            elapsed: 1.2,
            age: 1.2,
            released_ago: Some(0.1),
        });
        // Let go at 1.1 (0.6 of the cycle, inside the loop), 0.1 on: 0.7.
        assert!((just - 0.7).abs() < 1e-9, "{just}");
        // Reverse runs backward; ping-pong turns round each cycle.
        let back = Lfo {
            direction: Direction::Reverse,
            ..lfo(LfoShape::SawUp, LfoMode::Free)
        };
        assert!((at(&back, 0.1) - at(&lfo(LfoShape::SawDown, LfoMode::Free), 0.1)).abs() < 1e-9);
        let bounce = Lfo {
            direction: Direction::PingPong,
            hz: 1.0,
            ..lfo(LfoShape::SawUp, LfoMode::Free)
        };
        assert!(
            (bounce.position(&LfoTime {
                elapsed: 1.25,
                ..LfoTime::default()
            }) - 0.75)
                .abs()
                < 1e-12
        );
        // Full swing: the first of each pair of cycles takes two thirds of the pair.
        let swing = Lfo {
            swing: 1.0,
            hz: 1.0,
            ..lfo(LfoShape::SawUp, LfoMode::Free)
        };
        assert!(
            (swing.position(&LfoTime {
                elapsed: 4.0 / 3.0,
                ..LfoTime::default()
            }) - 1.0)
                .abs()
                < 1e-12
        );
        assert!(
            (swing.position(&LfoTime {
                elapsed: 2.0,
                ..LfoTime::default()
            }) - 2.0)
                .abs()
                < 1e-12
        );
    }

    #[test]
    fn smooth_rounds_the_corners_and_keeps_the_middle() {
        let square = lfo(LfoShape::Square, LfoMode::Retrigger);
        let soft = Lfo {
            smooth: 1.0,
            hz: 1.0,
            ..square
        };
        // At the edge, half way between; in the middle of a half, still the full value.
        assert!(at(&soft, 0.5).abs() < 1e-12);
        assert!((at(&soft, 0.25) - 1.0).abs() < 1e-12);
        assert!(at(&soft, 0.45) < 1.0 && at(&soft, 0.45) > 0.0);
    }
}
