//! The acoustic kit's microphones (PRD FR-151): the same dry hit heard from
//! the **overheads** — a spaced pair above the kit, so each piece sits where
//! it stands (the snare a touch left, the hats left, the floor toms and the
//! ride right) — and from the **room** — a pair three metres out, later and
//! darker, mostly the room's own sound.
//!
//! The kit's setup is the PRD's table (metres; the floor under the throne's
//! centre the origin, `+x` the drummer's right, `+y` away from the drummer,
//! `+z` up), seen from the drummer's seat. Each microphone is a cardioid; it
//! hears the piece directly, its first reflections (the image sources of a
//! 7 × 8.5 × 3.2 m live room's floor, ceiling and walls) and the room's
//! reverberation — a fixed eight-line feedback delay network, the same every
//! time.
//!
//! The delays are real: an overhead hears the snare about 3.5 ms after the
//! close microphone, the room about 10 ms, so the three faders mix as a
//! miked kit does.

use crate::dsp::{Mode, Svf};
use crate::synth::SR;

/// The speed of sound, metres per second.
const SPEED: f64 = 343.0;

/// The live room's walls: `x` from −3.5 to 3.5 m, `y` from −2.5 to 6 m, the
/// ceiling at 3.2 m.
const ROOM_X: f64 = 3.5;
const ROOM_FRONT: f64 = -2.5;
const ROOM_BACK: f64 = 6.0;
const ROOM_HEIGHT: f64 = 3.2;

/// The room's reverberation time (seconds to fall 60 dB) and how much each
/// pass through its lines darkens it.
const RT60: f64 = 0.85;
const DAMPING: f64 = 0.42;

type Vec3 = [f64; 3];

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn length(a: Vec3) -> f64 {
    libm::sqrt(a[0] * a[0] + a[1] * a[1] + a[2] * a[2])
}

/// A cardioid at `at`, aimed at `aim` (a point).
struct Mic {
    at: Vec3,
    aim: Vec3,
}

impl Mic {
    /// The microphone's gain for sound from `from`: the cardioid's
    /// `½ + ½·cos θ` over the distance.
    fn hears(&self, from: Vec3) -> (f64, f64) {
        let to = sub(from, self.at);
        let d = length(to).max(0.05);
        let axis = sub(self.aim, self.at);
        let cos = (to[0] * axis[0] + to[1] * axis[1] + to[2] * axis[2]) / (d * length(axis));
        (d, (0.5 + 0.5 * cos) / d)
    }
}

/// The overheads: a spaced pair 0.9 m apart, 1.85 m up over the kit, each
/// aimed down and a little out over its side.
const OVERHEADS: [Mic; 2] = [
    Mic {
        at: [-0.45, 0.42, 1.85],
        aim: [-0.6, 0.55, 0.6],
    },
    Mic {
        at: [0.45, 0.42, 1.85],
        aim: [0.6, 0.55, 0.6],
    },
];

/// The room pair: 2.8 m apart, 3.2 m out in front of the kit, 1.3 m up,
/// aimed at its middle.
const ROOM: [Mic; 2] = [
    Mic {
        at: [-1.4, 3.2, 1.3],
        aim: [0.0, 0.45, 0.8],
    },
    Mic {
        at: [1.4, 3.2, 1.3],
        aim: [0.0, 0.45, 0.8],
    },
];

/// `x` added into `out` from sample `at`, times `gain` (whatever falls past
/// the end is dropped).
#[inline]
pub fn tap(out: &mut [f64], x: &[f64], at: usize, gain: f64) {
    if let Some(dst) = out.get_mut(at..) {
        for (y, s) in dst.iter_mut().zip(x) {
            *y += s * gain;
        }
    }
}

/// Seconds as samples, rounded.
fn samples(seconds: f64) -> usize {
    libm::round(seconds * SR) as usize
}

fn filter(x: &mut [f64], mode: Mode, cutoff: f64) {
    let mut f = Svf::new(mode);
    f.set_q(
        cutoff as f32,
        core::f64::consts::FRAC_1_SQRT_2 as f32,
        SR as f32,
    );
    for s in x.iter_mut() {
        *s = f64::from(f.tick(*s as f32));
    }
}

/// The image sources of a piece at `p`: its reflections in the room's floor,
/// ceiling and four walls, each with its wall's reflection coefficient.
fn images(p: Vec3) -> [(Vec3, f64); 6] {
    [
        ([p[0], p[1], -p[2]], 0.6),
        ([p[0], p[1], 2.0 * ROOM_HEIGHT - p[2]], 0.5),
        ([-2.0 * ROOM_X - p[0], p[1], p[2]], 0.55),
        ([2.0 * ROOM_X - p[0], p[1], p[2]], 0.55),
        ([p[0], 2.0 * ROOM_FRONT - p[1], p[2]], 0.5),
        ([p[0], 2.0 * ROOM_BACK - p[1], p[2]], 0.5),
    ]
}

fn energy(x: &[f64]) -> f64 {
    x.iter().map(|s| s * s).sum()
}

/// The overheads' pair: each microphone's direct sound and its floor and
/// ceiling reflections, the low end eased off (they are far from the
/// drums), and a breath of the room (`late`, the hit's [`reverb`]).
pub(crate) fn overheads(dry: &[f64], at: Vec3, late: &[Vec<f64>; 2]) -> Vec<Vec<f64>> {
    let delay = samples(0.012);
    let tail = delay + late[0].len();
    let mut out = Vec::with_capacity(2);
    for (c, mic) in OVERHEADS.iter().enumerate() {
        let mut ch = vec![0.0; tail];
        let (d, g) = mic.hears(at);
        tap(&mut ch, dry, samples(d / SPEED), g);
        for (image, coefficient) in images(at).into_iter().take(2) {
            let (d, g) = mic.hears(image);
            tap(&mut ch, dry, samples(d / SPEED), g * coefficient * 0.7);
        }
        // A low shelf about 6 dB down under 160 Hz, and nothing under 35 Hz.
        let mut lows = ch.clone();
        filter(&mut lows, Mode::Low, 160.0);
        for (y, l) in ch.iter_mut().zip(&lows) {
            *y -= 0.5 * l;
        }
        filter(&mut ch, Mode::High, 35.0);
        let wet = libm::sqrt(energy(&ch) / energy(&late[c]).max(1e-30)) * 0.2;
        tap(&mut ch, &late[c], delay, wet);
        out.push(ch);
    }
    out
}

/// The room's pair: the direct sound and the first reflections, darkened,
/// under the room's reverberation (`late`, the hit's [`reverb`]) — a little
/// louder than they are.
pub(crate) fn room(dry: &[f64], at: Vec3, late: &[Vec<f64>; 2]) -> Vec<Vec<f64>> {
    let nearest = ROOM.iter().map(|m| m.hears(at).0).fold(f64::MAX, f64::min);
    let delay = samples(nearest / SPEED + 0.012);
    let tail = delay + late[0].len();
    let mut out = Vec::with_capacity(2);
    for (c, mic) in ROOM.iter().enumerate() {
        let mut ch = vec![0.0; tail];
        let (d, g) = mic.hears(at);
        tap(&mut ch, dry, samples(d / SPEED), g);
        for (image, coefficient) in images(at) {
            let (d, g) = mic.hears(image);
            tap(&mut ch, dry, samples(d / SPEED), g * coefficient);
        }
        filter(&mut ch, Mode::Low, 6_500.0);
        let wet = libm::sqrt(energy(&ch) / energy(&late[c]).max(1e-30)) * 1.4;
        tap(&mut ch, &late[c], delay, wet);
        filter(&mut ch, Mode::High, 30.0);
        out.push(ch);
    }
    out
}

/// The live room's reverberation of `dry` (both the overheads and the room
/// hear it, each at its own delay): four all-passes to diffuse it, then
/// eight delay lines (25 to 50 ms) mixed by a Hadamard matrix, each line's
/// loop gain set for [`RT60`] and darkened by [`DAMPING`]. Two outputs, from
/// orthogonal sign patterns: left and right decorrelated. As long as `dry`
/// plus the time to fall 70 dB.
pub(crate) fn reverb(dry: &[f64]) -> [Vec<f64>; 2] {
    const LINES: [usize; 8] = [1201, 1373, 1531, 1709, 1871, 2053, 2237, 2399];
    const IN: [f64; 8] = [1.0, -1.0, 1.0, 1.0, -1.0, 1.0, -1.0, -1.0];
    const LEFT: [f64; 8] = [1.0, 1.0, -1.0, 1.0, -1.0, -1.0, 1.0, -1.0];
    const RIGHT: [f64; 8] = [1.0, -1.0, 1.0, 1.0, 1.0, -1.0, -1.0, -1.0];
    const DIFFUSERS: [(usize, f64); 4] = [(142, 0.62), (107, 0.62), (379, 0.55), (277, 0.55)];

    let len = dry.len() + samples(RT60 * 70.0 / 60.0 + 0.1);
    let mut x = vec![0.0; len];
    tap(&mut x, dry, 0, 1.0);
    filter(&mut x, Mode::Low, 7_000.0);
    for (d, g) in DIFFUSERS {
        let mut buf = vec![0.0; d];
        let mut at = 0;
        for s in x.iter_mut() {
            let delayed = buf[at];
            let v = *s + g * delayed;
            *s = delayed - g * v;
            buf[at] = v;
            at += 1;
            if at == d {
                at = 0;
            }
        }
    }
    let mut lines: [Vec<f64>; 8] = LINES.map(|n| vec![0.0; n]);
    let gains = LINES.map(|n| libm::pow(10.0, -3.0 * n as f64 / (RT60 * SR)));
    let mut lows = [0.0f64; 8];
    let mut at = [0usize; 8];
    let norm = 1.0 / libm::sqrt(8.0);
    let mut left = vec![0.0; len];
    let mut right = vec![0.0; len];
    for ((input, l), r) in x.iter().zip(left.iter_mut()).zip(right.iter_mut()) {
        let mut v = [0.0f64; 8];
        let (mut sum_l, mut sum_r) = (0.0, 0.0);
        for i in 0..8 {
            let o = lines[i][at[i]];
            sum_l += LEFT[i] * o;
            sum_r += RIGHT[i] * o;
            lows[i] = (1.0 - DAMPING) * o + DAMPING * lows[i];
            v[i] = lows[i] * gains[i];
        }
        *l = sum_l;
        *r = sum_r;
        hadamard(&mut v);
        for i in 0..8 {
            lines[i][at[i]] = v[i] * norm + IN[i] * input;
            at[i] += 1;
            if at[i] == LINES[i] {
                at[i] = 0;
            }
        }
    }
    // The lows in the middle: below about 250 Hz the two sides' difference
    // is taken out, so a kick's room boom never leans to one side.
    let mut side: Vec<f64> = left
        .iter()
        .zip(&right)
        .map(|(l, r)| 0.5 * (l - r))
        .collect();
    filter(&mut side, Mode::High, 250.0);
    for ((l, r), s) in left.iter_mut().zip(right.iter_mut()).zip(&side) {
        let mid = 0.5 * (*l + *r);
        *l = mid + s;
        *r = mid - s;
    }
    [left, right]
}

/// The fast Walsh–Hadamard transform of eight: an orthogonal mix (lossless
/// once scaled by 1/√8), every line feeding every other.
#[inline]
pub fn hadamard(v: &mut [f64; 8]) {
    for h in [1, 2, 4] {
        for i in (0..8).step_by(h * 2) {
            for j in i..i + h {
                let (a, b) = (v[j], v[j + h]);
                v[j] = a + b;
                v[j + h] = a - b;
            }
        }
    }
}
