//! ⛔ **The small spaces** — a tiny room, a pitched room and a diffuser, each a few short delays
//! per voice.
//!
//! - **Tiny Room** (`ShapeRole::None`): four delays at a **fixed** base of [`ROOM_BASE_S`] times 1,
//!   2^⅓, 1.498 and 1.782, mixed into each other through a Hadamard matrix (a feedback delay
//!   network, a 1991 feedback-delay-network paper), each damped by a low pass **the cutoff sets**;
//!   the resonance is how long it rings. ⛔⛔ **No control moves its lines** (2026-12-06,
//!   TASK-LEGAL5): US 10,559,295 B1 (active to 2038-12-07) claims a reverberation network whose
//!   delay lines a perceived-room-size control moves from their nominal lengths (claim 10), and the
//!   cutoff used to set this room's lengths — a room size in effect. By the owner's rule of
//!   2026-12-05 (*no live patent*) its lines are one nominal room now; the cutoff is its brightness.
//! - **Pitched Room** (`ShapeRole::Damping`): the same network at the cutoff's period's 1, ½, ⅓
//!   and ¼, so its modes gather on the cutoff's harmonics — a resonator tuned to the note, the
//!   cutoff a pitch (read as outside the room-size claim, `docs/legal/decisions-2026-12-05.md`).
//! - **Diffuser** (`ShapeRole::Stages`): one to four diffusion all-passes in a row at the
//!   period's 1, 0.71, 0.53 and 0.37 — every frequency at unity, the attack smeared; the
//!   resonance is their gain.
//!
//! ⚠ Whole-sample delays (a room needs no fractional tuning), the longest 25 ms; lines `f32`,
//! cleared only where a voice has used them. Every one is linear, and [`Room::response`] is its
//! transfer function exactly.

// ⚠ The feedback matrix and its solve read clearest indexed, row by column.
#![allow(clippy::needless_range_loop)]

use super::math::{self, Cx, Drive, OnePole};
use super::{FilterModel, FilterSettings};

/// How many delays.
const LINES: usize = 4;
/// The longest delay, in seconds.
pub const LONGEST_S: f64 = 0.025;

/// ⛔ The tiny room's one nominal base, in seconds: its lines are this times [`ROOM`], whatever the
/// cutoff (TASK-LEGAL5).
pub const ROOM_BASE_S: f64 = 0.004;
/// The tiny room's delays against its base.
const ROOM: [f64; LINES] = [1.0, 1.259_921, 1.498_307, 1.781_797];
/// The pitched room's.
const PITCHED: [f64; LINES] = [1.0, 0.5, 1.0 / 3.0, 0.25];
/// The diffuser's.
const DIFFUSER: [f64; LINES] = [1.0, 0.71, 0.53, 0.37];
/// Where each line's signal goes out (decorrelated).
const OUT: [f64; LINES] = [0.5, -0.5, 0.5, -0.5];

/// What a mode is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// The tiny room.
    Room,
    /// The pitched room.
    Pitched,
    /// The diffuser.
    Diffuser,
}

/// The modes, in the model's order.
const KINDS: [Kind; 3] = [Kind::Room, Kind::Pitched, Kind::Diffuser];

/// One channel's plan for a segment.
#[derive(Clone, Copy, Debug)]
struct Plan {
    /// Each line's delay, whole samples.
    delays: [usize; LINES],
    /// The feedback (a room) or the all-pass gain (the diffuser).
    g: f64,
    /// The damping low pass.
    damping: OnePole,
    /// Its cutoff.
    damping_hz: f64,
    /// How many stages the diffuser runs.
    stages: usize,
    /// The room's output level.
    norm: f64,
}

/// ⛔ The small spaces, for every voice of one unit.
#[derive(Clone, Debug, Default)]
pub struct Room {
    /// Every voice's eight lines (four a channel), end to end.
    lines: Vec<f32>,
    /// One line's length, a power of two.
    length: usize,
    /// Where each voice writes next.
    positions: Vec<usize>,
    /// Each voice's damping states, a line a channel.
    damping: Vec<[[f64; LINES]; 2]>,
    /// Whether a voice has written since it was last cleared.
    dirty: Vec<bool>,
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

/// A line long enough for [`LONGEST_S`] at `rate`, a power of two.
fn line_length(rate: f64) -> usize {
    let rate = if rate.is_finite() && rate > 1.0 {
        rate
    } else {
        48_000.0
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let samples = (rate * LONGEST_S).ceil() as usize + 4;
    samples.next_power_of_two()
}

/// The diffuser's stages at a shape: one to four.
fn diffuser_stages(shape: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let stages = (1.0 + (bipolar(shape) + 1.0) * 1.5).round() as usize;
    stages.clamp(1, LINES)
}

/// The Hadamard matrix of order four, scaled to be orthogonal.
const MIXING: [[f64; LINES]; LINES] = [
    [0.5, 0.5, 0.5, 0.5],
    [0.5, -0.5, 0.5, -0.5],
    [0.5, 0.5, -0.5, -0.5],
    [0.5, -0.5, -0.5, 0.5],
];

impl Room {
    /// The plan at a cutoff, for lines of `length`.
    fn plan(kind: Kind, cutoff: f64, settings: &FilterSettings, length: usize) -> Plan {
        let rate = settings.rate.max(1.0);
        let cutoff = if cutoff.is_finite() {
            cutoff.clamp(1.0 / LONGEST_S, 0.45 * rate)
        } else {
            1_000.0
        };
        // ⛔ The tiny room's lines never follow the cutoff (TASK-LEGAL5): one nominal room.
        let period = match kind {
            Kind::Room => ROOM_BASE_S * rate,
            Kind::Pitched | Kind::Diffuser => rate / cutoff,
        };
        let ratios = match kind {
            Kind::Room => ROOM,
            Kind::Pitched => PITCHED,
            Kind::Diffuser => DIFFUSER,
        };
        let longest = length.saturating_sub(2).max(1);
        let delays = ratios.map(|ratio| {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let samples = (period * ratio).round().max(1.0) as usize;
            samples.min(longest)
        });
        let r = settings.resonance.clamp(0.0, 1.0);
        let shape = bipolar(settings.shape);
        // ⛔ The tiny room's brightness is its cutoff; the others' damping is the shape's.
        let damping_hz = match kind {
            Kind::Room => cutoff.min(0.45 * rate),
            Kind::Pitched | Kind::Diffuser => {
                (20_000.0 * (2.0 * (shape - 1.0)).exp2()).min(0.45 * rate)
            }
        };
        let g = match kind {
            Kind::Diffuser => 0.3 + 0.6 * r,
            _ => 0.4 + 0.55 * r,
        };
        Plan {
            delays,
            g,
            damping: OnePole::new(math::warp(damping_hz, rate)),
            damping_hz,
            stages: diffuser_stages(shape),
            norm: (1.0 - g * g).sqrt(),
        }
    }

    /// ⛔ The response, as a complex number.
    #[must_use]
    pub fn response(&self, settings: &FilterSettings, freq: f64) -> Cx {
        let kind = kind(settings.mode);
        let rate = settings.rate.max(1.0);
        let plan = Self::plan(kind, settings.cutoff, settings, line_length(rate));
        let omega = core::f64::consts::TAU * freq.clamp(0.0, 0.5 * rate) / rate;
        let delay = |samples: usize| {
            #[allow(clippy::cast_precision_loss)]
            let samples = samples as f64;
            Cx::delay(omega * samples)
        };
        let one = Cx::real(1.0);
        let h = if kind == Kind::Diffuser {
            let mut h = one;
            for stage in 0..plan.stages {
                let z = delay(plan.delays[stage]);
                h = h * ((z - Cx::real(plan.g)) / (one - z.scale(plan.g)));
            }
            h
        } else {
            // v = L·(b·x + g·H·F·v):  (I − g·L·H·F)·v = L·b.
            let damping = math::one_pole_response(math::analog(
                freq,
                rate,
                math::warp(plan.damping_hz, rate),
            ));
            let mut a = [[Cx::default(); LINES]; LINES];
            let mut rhs = [Cx::default(); LINES];
            for i in 0..LINES {
                let li = delay(plan.delays[i]);
                for j in 0..LINES {
                    a[i][j] = (li * damping).scale(-plan.g * MIXING[i][j]);
                }
                a[i][i] = a[i][i] + one;
                rhs[i] = li.scale(0.5);
            }
            let v = solve(a, rhs);
            let mut y = Cx::default();
            for i in 0..LINES {
                y = y + v[i].scale(OUT[i]);
            }
            y.scale(plan.norm)
        };
        math::mixed(h, settings.mix)
    }
}

/// A 4×4 complex system, by Gaussian elimination with partial pivoting.
fn solve(mut a: [[Cx; LINES]; LINES], mut b: [Cx; LINES]) -> [Cx; LINES] {
    for col in 0..LINES {
        let mut pivot = col;
        for row in col + 1..LINES {
            if a[row][col].abs() > a[pivot][col].abs() {
                pivot = row;
            }
        }
        a.swap(col, pivot);
        b.swap(col, pivot);
        let inv = a[col][col].recip();
        for j in 0..LINES {
            a[col][j] = a[col][j] * inv;
        }
        b[col] = b[col] * inv;
        for row in 0..LINES {
            if row != col {
                let factor = a[row][col];
                for j in 0..LINES {
                    a[row][j] = a[row][j] - factor * a[col][j];
                }
                b[row] = b[row] - factor * b[col];
            }
        }
    }
    b
}

impl FilterModel for Room {
    fn prepare(&mut self, rate: f64, voices: usize) {
        self.length = line_length(rate);
        self.lines = vec![0.0; voices * 2 * LINES * self.length];
        self.positions = vec![0; voices];
        self.damping = vec![[[0.0; LINES]; 2]; voices];
        self.dirty = vec![false; voices];
    }

    fn reset(&mut self) {
        for voice in 0..self.dirty.len() {
            self.reset_voice(voice);
        }
    }

    fn reset_voice(&mut self, voice: usize) {
        if let Some(damping) = self.damping.get_mut(voice) {
            *damping = [[0.0; LINES]; 2];
        }
        if self.dirty.get(voice).copied().unwrap_or(false) {
            let size = 2 * LINES * self.length;
            if let Some(lines) = self.lines.get_mut(voice * size..(voice + 1) * size) {
                lines.fill(0.0);
            }
            self.dirty[voice] = false;
        }
    }

    fn process(
        &mut self,
        voice: usize,
        settings: &FilterSettings,
        left: &mut [f64],
        right: &mut [f64],
    ) {
        if voice >= self.positions.len() || self.length == 0 {
            return;
        }
        let kind = kind(settings.mode);
        let drive = Drive::new(settings.drive, settings.clean);
        let mix = settings.mix.clamp(0.0, 1.0);
        let mask = self.length - 1;
        let start = self.positions[voice];
        let frames = left.len().min(right.len());
        let length = self.length;
        for (channel, lane) in [left, right].into_iter().enumerate() {
            let plan = Self::plan(kind, settings.cutoff_of(channel), settings, length);
            let base = (voice * 2 + channel) * LINES * length;
            let Some(lines) = self.lines.get_mut(base..base + LINES * length) else {
                continue;
            };
            let damping = &mut self.damping[voice][channel];
            for (i, sample) in lane.iter_mut().enumerate() {
                let now = start + i;
                let dry = math::finite(*sample);
                let x = drive.input(dry);
                let wet = if kind == Kind::Diffuser {
                    // v[n] = x + a·v[n − d];  y = −a·v[n] + v[n − d]
                    let mut y = x;
                    for stage in 0..plan.stages {
                        let line = &mut lines[stage * length..(stage + 1) * length];
                        let back = f64::from(line[now.wrapping_sub(plan.delays[stage]) & mask]);
                        let v = y + plan.g * back;
                        let v = if v.abs() < 1e-15 || !v.is_finite() {
                            0.0
                        } else {
                            v
                        };
                        #[allow(clippy::cast_possible_truncation)]
                        {
                            line[now & mask] = v as f32;
                        }
                        y = back - plan.g * v;
                    }
                    y
                } else {
                    // What each line delivers now (`o`, heard), and the same damped (`q`, fed
                    // back).
                    let mut damped = [0.0; LINES];
                    let mut y = 0.0;
                    for line in 0..LINES {
                        let back = f64::from(
                            lines[line * length + (now.wrapping_sub(plan.delays[line]) & mask)],
                        );
                        damped[line] = plan.damping.low(&mut damping[line], back);
                        y += OUT[line] * back;
                    }
                    for (line, row) in MIXING.iter().enumerate() {
                        let mut fed = 0.0;
                        for (weight, q) in row.iter().zip(&damped) {
                            fed += weight * q;
                        }
                        let v = 0.5 * x + plan.g * fed;
                        let v = if v.abs() < 1e-15 || !v.is_finite() {
                            0.0
                        } else {
                            v
                        };
                        #[allow(clippy::cast_possible_truncation)]
                        {
                            lines[line * length + (now & mask)] = v as f32;
                        }
                    }
                    y * plan.norm
                };
                *sample = (wet * drive.pull - dry) * mix + dry;
            }
            for state in damping.iter_mut() {
                *state = math::clean(*state);
            }
        }
        self.positions[voice] = (start + frames) & mask;
        self.dirty[voice] = true;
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
    fn the_tiny_rooms_lines_never_follow_the_cutoff() {
        // ⛔ TASK-LEGAL5 (US 10,559,295 B1, claim 10): no control moves the room's lines.
        let at = |cutoff: f64| {
            let settings = FilterSettings {
                rate: 48_000.0,
                cutoff,
                ..FilterSettings::default()
            };
            Room::plan(Kind::Room, cutoff, &settings, line_length(48_000.0)).delays
        };
        assert_eq!(at(80.0), at(1_000.0));
        assert_eq!(at(1_000.0), at(12_000.0));
        assert_eq!(at(1_000.0)[0], 192, "4 ms at 48 kHz");
        // ⚠ The pitched room still follows its cutoff: it is a resonator tuned to the note.
        let pitched = |cutoff: f64| {
            let settings = FilterSettings {
                rate: 48_000.0,
                cutoff,
                ..FilterSettings::default()
            };
            Room::plan(Kind::Pitched, cutoff, &settings, line_length(48_000.0)).delays
        };
        assert_ne!(pitched(200.0), pitched(400.0));
    }

    #[test]
    fn the_diffuser_passes_every_frequency_at_unity() {
        let room = Room::default();
        for shape in [-1.0, 0.0, 1.0] {
            for freq in [40.0, 400.0, 4_000.0, 16_000.0] {
                let set = FilterSettings {
                    mode: 2,
                    cutoff: 300.0,
                    resonance: 0.7,
                    shape,
                    ..FilterSettings::default()
                };
                assert!(room.response_db(&set, freq).abs() < 1e-9);
            }
        }
    }
}
