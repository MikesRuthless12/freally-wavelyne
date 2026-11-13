//! ⛔⛔ **WHAT A GRAIN IS READ FROM, AND HOW** — the windows, the three interpolation tiers and
//! the mip levels (TASK-464; Freally Stratum's plan, FR-003–FR-005).
//!
//! - **Five windows** (Hann, Tukey, Gaussian, trapezoid, exponential decay), tabulated once
//!   per process and read linearly, each with its mean so a cloud's level holds as it thickens.
//! - **Three tiers**: *Draft* reads the sample linearly; *Normal* reads a 4-point Hermite and
//!   *High* a 16-tap windowed sinc (512 phases, Kaiser β 8, read linearly between two phases),
//!   both on the mip level at or above the transposition — so a level is never read faster
//!   than one of its frames a frame, and nothing above the output's band folds back. ⚠ What it
//!   costs, said: just above each octave up, up to that octave's top band is given up (the
//!   level holds only its own half of the spectrum). ▶ The first reading stretched the kernel on
//!   the level below instead — the top band kept, at many times the cost (TASK-470's
//!   measurement: 16.4 ms a 128-frame block at 512 grains).
//! - **The mip levels**: each the one above low-passed (63 taps, Kaiser β 9) and halved, four
//!   of them (to ×16). ⛔ **Built off the audio thread** (`load_sample`, `load_state`) and kept
//!   once per decoded file for the whole process (`prepared`), so a rack rebuilt fifty times
//!   builds them once.
//!
//! ⛔ Nothing here allocates once a [`LayerData`] exists: every read is a slice.
//!
//! ⛔⛔ **No `mul_add` on the reads.** The workspace builds for the baseline x86-64, which has no
//! fused multiply-add instruction, so `f32::mul_add` is a call into the C runtime's software
//! `fmaf` — measured (TASK-470): the High tier at 145 ns a grain-sample, most of it those calls.
//! A multiply and an add are what the processor does in one cycle each.

use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};

use crate::sample::SampleData;

/// How many window shapes.
pub const SHAPES: usize = 5;
/// How finely each window is tabulated.
const WINDOW_POINTS: usize = 1_024;

/// ⛔ **The mip levels above the sample's own** — to ×16, four octaves up.
pub const MIPS: usize = 4;

/// The sinc's taps: `x[i − 7] ..= x[i + 8]` around a read at `i + f`.
pub(crate) const SINC_TAPS: usize = 16;
/// The taps before the read's whole frame.
pub(crate) const SINC_BEFORE: usize = 7;
/// Phases a frame: the plan's 512.
const SINC_PHASES: usize = 512;
/// The kernel's cutoff, as a share of the level's Nyquist.
const SINC_CUTOFF: f64 = 0.94;
/// Its window's β.
const SINC_BETA: f64 = 8.0;

/// The decimating filter's half-length.
const HALVE_HALF: usize = 31;
/// Its cutoff, cycles a sample of the level it reads.
const HALVE_CUTOFF: f64 = 0.225;
/// Its window's β.
const HALVE_BETA: f64 = 9.0;

/// ⛔ **The interpolation tier** — `controls::QUALITIES`' order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tier {
    /// Linear, on the sample itself.
    Draft,
    /// 4-point Hermite, on the mip level at or above the ratio.
    #[default]
    Normal,
    /// The 16-tap polyphase sinc, on the mip level at or above the ratio.
    High,
}

impl Tier {
    /// The tier a selector's index names.
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::Draft,
            2 => Self::High,
            _ => Self::Normal,
        }
    }

    /// ⛔ **Which level to read at `ratio`** (source frames a frame of output), `0 ..= MIPS`.
    #[must_use]
    pub fn level_for(self, ratio: f64) -> usize {
        let ratio = ratio.abs();
        if ratio.is_nan() || ratio <= 1.0 || self == Self::Draft {
            return 0;
        }
        let octaves = ratio.log2();
        // ⚠ A ratio within a hair of a power of two reads the level for it, not the next.
        let octaves = if (octaves - octaves.round()).abs() < 1e-9 {
            octaves.round()
        } else {
            octaves
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let level = octaves.ceil().max(0.0) as usize;
        level.min(MIPS)
    }
}

/// ⛔ **Every window, tabulated, and each one's mean.**
pub struct Windows {
    /// `shape × (WINDOW_POINTS + 1)` points.
    table: Vec<f32>,
    /// Each window's mean over its life.
    means: [f64; SHAPES],
}

/// One window at `t` in `0.0 ..= 1.0`, solved.
fn window_solved(shape: usize, t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    match shape {
        // Tukey, α = ½: cosine shoulders a quarter of the life each.
        1 => {
            const SHOULDER: f64 = 0.25;
            if t < SHOULDER {
                0.5 * (1.0 - (core::f64::consts::PI * t / SHOULDER).cos())
            } else if t > 1.0 - SHOULDER {
                0.5 * (1.0 - (core::f64::consts::PI * (1.0 - t) / SHOULDER).cos())
            } else {
                1.0
            }
        }
        // A Gaussian, σ a fifth of the life, lowered to meet zero at both ends.
        2 => {
            let gauss = |x: f64| (-0.5 * ((x - 0.5) / 0.2).powi(2)).exp();
            let edge = gauss(0.0);
            ((gauss(t) - edge) / (1.0 - edge)).max(0.0)
        }
        // A trapezoid: a fifth up, flat, a fifth down.
        3 => (t / 0.2).min((1.0 - t) / 0.2).min(1.0),
        // Exponential decay: a 5 % linear rise, then a fall that meets zero at the end.
        4 => {
            if t < 0.05 {
                t / 0.05
            } else {
                let fall = |x: f64| (-5.0 * (x - 0.05) / 0.95).exp();
                let end = fall(1.0);
                ((fall(t) - end) / (1.0 - end)).max(0.0)
            }
        }
        // Hann.
        _ => 0.5 * (1.0 - (core::f64::consts::TAU * t).cos()),
    }
}

impl Windows {
    /// ⛔ **The process's one table** — built the first time a device is made, off the audio
    /// thread.
    pub fn get() -> &'static Self {
        static TABLE: OnceLock<Windows> = OnceLock::new();
        TABLE.get_or_init(|| {
            let mut table = Vec::with_capacity(SHAPES * (WINDOW_POINTS + 1));
            let mut means = [0.0; SHAPES];
            for (shape, mean) in means.iter_mut().enumerate() {
                let mut sum = 0.0;
                for point in 0..=WINDOW_POINTS {
                    #[allow(clippy::cast_precision_loss)]
                    let value = window_solved(shape, point as f64 / WINDOW_POINTS as f64);
                    #[allow(clippy::cast_possible_truncation)]
                    table.push(value as f32);
                    if point < WINDOW_POINTS {
                        sum += value;
                    }
                }
                #[allow(clippy::cast_precision_loss)]
                let points = WINDOW_POINTS as f64;
                *mean = sum / points;
            }
            Self { table, means }
        })
    }

    /// ⛔ **The window `shape` at `t`**, read linearly. ⚠ Past the end is zero. ⚠ The tests'
    /// reader: a grain's render reads [`Self::row`].
    #[cfg(test)]
    #[must_use]
    pub fn at(&self, shape: usize, t: f32) -> f32 {
        if !(0.0..1.0).contains(&t) {
            return 0.0;
        }
        #[allow(clippy::cast_precision_loss)]
        let x = t * WINDOW_POINTS as f32;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let i = x as usize;
        #[allow(clippy::cast_precision_loss)]
        let f = x - i as f32;
        let base = shape.min(SHAPES - 1) * (WINDOW_POINTS + 1) + i;
        let (a, b) = (self.table[base], self.table[base + 1]);
        (b - a) * f + a
    }

    /// ⛔ **The window `shape`, tabulated** — `WINDOW_POINTS + 1` points over its life, what a
    /// grain's render reads its envelope from.
    #[must_use]
    pub fn row(&self, shape: usize) -> &[f32] {
        let start = shape.min(SHAPES - 1) * (WINDOW_POINTS + 1);
        &self.table[start..start + WINDOW_POINTS + 1]
    }

    /// ⛔ A window's mean over its life — what keeps a cloud's level as it thickens.
    #[must_use]
    pub fn mean(&self, shape: usize) -> f64 {
        self.means[shape.min(SHAPES - 1)]
    }
}

/// The modified Bessel function of the first kind, order zero.
fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0;
    let mut term = 1.0;
    let half = x * 0.5;
    for k in 1..64 {
        let step = f64::from(k);
        term *= (half / step) * (half / step);
        sum += term;
        if term < sum * 1e-17 {
            break;
        }
    }
    sum
}

/// A Kaiser window at `position` in `-1.0 ..= 1.0`.
fn kaiser(position: f64, beta: f64) -> f64 {
    let inside = (1.0 - position * position).max(0.0);
    bessel_i0(beta * inside.sqrt()) / bessel_i0(beta)
}

/// `sin(πx)/(πx)`.
fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-12 {
        1.0
    } else {
        (core::f64::consts::PI * x).sin() / (core::f64::consts::PI * x)
    }
}

/// ⛔ **The High tier's kernel, as 512 phases of 16 taps** — row `p` is the kernel for a read
/// `p/512` of a frame past a whole one, its taps for `x[i − 7] ..= x[i + 8]`.
pub struct Sinc {
    /// `(SINC_PHASES + 1) × SINC_TAPS` weights.
    table: Vec<f32>,
}

impl Sinc {
    /// ⛔ **The process's one table**, built the first time a device is made.
    pub fn get() -> &'static Self {
        static TABLE: OnceLock<Sinc> = OnceLock::new();
        TABLE.get_or_init(|| {
            let mut table = Vec::with_capacity((SINC_PHASES + 1) * SINC_TAPS);
            #[allow(clippy::cast_precision_loss)]
            let half = SINC_TAPS as f64 / 2.0;
            for phase in 0..=SINC_PHASES {
                #[allow(clippy::cast_precision_loss)]
                let fraction = phase as f64 / SINC_PHASES as f64;
                let row: Vec<f64> = (0..SINC_TAPS)
                    .map(|tap| {
                        #[allow(clippy::cast_precision_loss)]
                        let distance = tap as f64 - SINC_BEFORE as f64 - fraction;
                        if distance.abs() >= half {
                            0.0
                        } else {
                            SINC_CUTOFF
                                * sinc(SINC_CUTOFF * distance)
                                * kaiser(distance / half, SINC_BETA)
                        }
                    })
                    .collect();
                // ⚠ Each row sums to one, so a constant passes at its own level.
                let sum: f64 = row.iter().sum();
                for weight in row {
                    #[allow(clippy::cast_possible_truncation)]
                    table.push((weight / sum) as f32);
                }
            }
            Self { table }
        })
    }

    /// ⛔ The weights for a read `fraction` of a frame past a whole one, two phases blended.
    #[inline]
    pub(crate) fn weights(&self, fraction: f32) -> [f32; SINC_TAPS] {
        #[allow(clippy::cast_precision_loss)]
        let x = fraction * SINC_PHASES as f32;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let phase = (x as usize).min(SINC_PHASES - 1);
        #[allow(clippy::cast_precision_loss)]
        let blend = x - phase as f32;
        let a = &self.table[phase * SINC_TAPS..(phase + 1) * SINC_TAPS];
        let b = &self.table[(phase + 1) * SINC_TAPS..(phase + 2) * SINC_TAPS];
        let mut out = [0.0; SINC_TAPS];
        for ((slot, a), b) in out.iter_mut().zip(a).zip(b) {
            *slot = (b - a) * blend + *a;
        }
        out
    }
}

/// ⛔ **A linear read** of a stereo pair at `position`. ⚠ Past either end is silence.
#[inline]
pub fn read_linear(left: &[f32], right: &[f32], position: f64) -> (f32, f32) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let i = position as usize;
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    let f = (position - i as f64) as f32;
    if i + 1 < left.len() && i + 1 < right.len() {
        let (l0, l1, r0, r1) = (left[i], left[i + 1], right[i], right[i + 1]);
        ((l1 - l0) * f + l0, (r1 - r0) * f + r0)
    } else {
        let at = |lane: &[f32], k: usize| lane.get(k).copied().unwrap_or(0.0);
        let (l0, l1, r0, r1) = (at(left, i), at(left, i + 1), at(right, i), at(right, i + 1));
        ((l1 - l0) * f + l0, (r1 - r0) * f + r0)
    }
}

/// The 4-point Hermite through `x₋₁, x₀, x₁, x₂` at `f`.
#[inline]
pub(crate) fn hermite(xm1: f32, x0: f32, x1: f32, x2: f32, f: f32) -> f32 {
    let c1 = 0.5 * (x1 - xm1);
    let c2 = xm1 - 2.5 * x0 + 2.0 * x1 - 0.5 * x2;
    let c3 = 0.5 * (x2 - xm1) + 1.5 * (x0 - x1);
    ((c3 * f + c2) * f + c1) * f + x0
}

/// ⛔ **A 4-point Hermite read** of a stereo pair at `position`. ⚠ Past either end is silence.
#[inline]
pub fn read_hermite(left: &[f32], right: &[f32], position: f64) -> (f32, f32) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let i = position as usize;
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    let f = (position - i as f64) as f32;
    if i >= 1 && i + 2 < left.len() && i + 2 < right.len() {
        (
            hermite(left[i - 1], left[i], left[i + 1], left[i + 2], f),
            hermite(right[i - 1], right[i], right[i + 1], right[i + 2], f),
        )
    } else {
        let at = |lane: &[f32], k: isize| {
            usize::try_from(k)
                .ok()
                .and_then(|k| lane.get(k))
                .copied()
                .unwrap_or(0.0)
        };
        #[allow(clippy::cast_possible_wrap)]
        let k = i as isize;
        (
            hermite(
                at(left, k - 1),
                at(left, k),
                at(left, k + 1),
                at(left, k + 2),
                f,
            ),
            hermite(
                at(right, k - 1),
                at(right, k),
                at(right, k + 1),
                at(right, k + 2),
                f,
            ),
        )
    }
}

/// ⛔ **A 16-tap polyphase sinc read** of a stereo pair at `position`. ⚠ Past either end is
/// silence.
#[inline]
pub fn read_sinc(sinc: &Sinc, left: &[f32], right: &[f32], position: f64) -> (f32, f32) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let i = position as usize;
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    let f = (position - i as f64) as f32;
    let weights = sinc.weights(f);
    let length = left.len().min(right.len());
    if i >= SINC_BEFORE && i + SINC_TAPS - SINC_BEFORE <= length {
        let from = i - SINC_BEFORE;
        let (lw, rw) = (
            &left[from..from + SINC_TAPS],
            &right[from..from + SINC_TAPS],
        );
        // ⚠ Four partial sums a lane, in a fixed order: the same answer every time, and not one
        // sixteen-long chain of dependent adds.
        let (mut l, mut r) = ([0.0f32; 4], [0.0f32; 4]);
        for ((w, a), b) in weights
            .chunks_exact(4)
            .zip(lw.chunks_exact(4))
            .zip(rw.chunks_exact(4))
        {
            for lane in 0..4 {
                l[lane] += a[lane] * w[lane];
                r[lane] += b[lane] * w[lane];
            }
        }
        ((l[0] + l[1]) + (l[2] + l[3]), (r[0] + r[1]) + (r[2] + r[3]))
    } else {
        let (mut l, mut r) = (0.0f32, 0.0f32);
        for (tap, weight) in weights.iter().enumerate() {
            #[allow(clippy::cast_possible_wrap)]
            let at = i as isize + tap as isize - SINC_BEFORE as isize;
            if let Ok(at) = usize::try_from(at) {
                if at < length {
                    l += left[at] * weight;
                    r += right[at] * weight;
                }
            }
        }
        (l, r)
    }
}

/// ⛔ **One decoded sample, ready to be read at any ratio**: its own lanes and four mip levels.
pub struct LayerData {
    /// ⛔ The decoded audio, shared with the app's cache — never copied.
    source: Arc<SampleData>,
    /// Levels 1 ..= MIPS, each `[left, right]`.
    mips: Vec<[Vec<f32>; 2]>,
}

/// One lane halved: every other sample of it low-passed.
fn halve(lane: &[f32], taps: &[f64]) -> Vec<f32> {
    let frames = lane.len().div_ceil(2);
    let mut out = Vec::with_capacity(frames);
    #[allow(clippy::cast_possible_wrap)]
    let length = lane.len() as isize;
    #[allow(clippy::cast_possible_wrap)]
    let half = HALVE_HALF as isize;
    for n in 0..frames {
        #[allow(clippy::cast_possible_wrap)]
        let centre = (2 * n) as isize;
        let mut sum = 0.0;
        for (k, tap) in taps.iter().enumerate() {
            #[allow(clippy::cast_possible_wrap)]
            let at = centre + k as isize - half;
            if (0..length).contains(&at) {
                #[allow(clippy::cast_sign_loss)]
                let sample = lane[at as usize];
                sum += f64::from(sample) * tap;
            }
        }
        #[allow(clippy::cast_possible_truncation)]
        out.push(sum as f32);
    }
    out
}

/// The decimating filter's taps, summing to one.
fn halving_taps() -> Vec<f64> {
    #[allow(clippy::cast_precision_loss)]
    let half = HALVE_HALF as f64;
    let mut taps: Vec<f64> = (0..=2 * HALVE_HALF)
        .map(|k| {
            #[allow(clippy::cast_precision_loss)]
            let at = k as f64 - half;
            2.0 * HALVE_CUTOFF
                * sinc(2.0 * HALVE_CUTOFF * at)
                * kaiser(at / (half + 1.0), HALVE_BETA)
        })
        .collect();
    let sum: f64 = taps.iter().sum();
    for tap in &mut taps {
        *tap /= sum;
    }
    taps
}

impl LayerData {
    /// ⛔ **The mip levels built** — the slow half, off the audio thread.
    #[must_use]
    pub fn build(source: Arc<SampleData>) -> Self {
        let taps = halving_taps();
        let mut mips: Vec<[Vec<f32>; 2]> = Vec::with_capacity(MIPS);
        for level in 0..MIPS {
            let next = if level == 0 {
                [halve(source.lane(0), &taps), halve(source.lane(1), &taps)]
            } else {
                let above = &mips[level - 1];
                [halve(&above[0], &taps), halve(&above[1], &taps)]
            };
            mips.push(next);
        }
        Self { source, mips }
    }

    /// ⛔⛔ **One decoded file's levels, built once for the whole process.**
    ///
    /// ▶ A rack is rebuilt whenever a file or a device's data changes, and each build would
    /// otherwise halve every layer four times again. ⚠ Held by `Weak` both ways, so a file no
    /// device plays any more is freed with its levels — this keeps nothing alive.
    #[must_use]
    pub fn prepared(source: &Arc<SampleData>) -> Arc<Self> {
        /// Each decoded file's levels, both held weakly.
        type Prepared = Mutex<Vec<(Weak<SampleData>, Weak<LayerData>)>>;
        static PREPARED: OnceLock<Prepared> = OnceLock::new();
        let cache = PREPARED.get_or_init(|| Mutex::new(Vec::new()));
        {
            let mut held = cache.lock().unwrap_or_else(PoisonError::into_inner);
            held.retain(|(file, levels)| file.strong_count() > 0 && levels.strong_count() > 0);
            for (file, levels) in held.iter() {
                if Weak::ptr_eq(file, &Arc::downgrade(source)) {
                    if let Some(levels) = levels.upgrade() {
                        return levels;
                    }
                }
            }
        }
        // ⚠ Built outside the lock: halving a long file takes a while, and a second device
        // asking for another file must not wait on it.
        let built = Arc::new(Self::build(Arc::clone(source)));
        cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((Arc::downgrade(source), Arc::downgrade(&built)));
        built
    }

    /// The decoded sample.
    #[must_use]
    pub const fn source(&self) -> &Arc<SampleData> {
        &self.source
    }

    /// How many frames the sample holds, at its own level.
    #[must_use]
    pub fn frames(&self) -> usize {
        self.source.frames()
    }

    /// ⛔ **What it holds, in bytes**: the sample's lanes and every level — what the budget
    /// counts.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        let lanes = self.source.frames() * 2;
        let levels: usize = self
            .mips
            .iter()
            .map(|level| level[0].len() + level[1].len())
            .sum();
        ((lanes + levels) * core::mem::size_of::<f32>()) as u64
    }

    /// ⛔ Level `level`'s two lanes — what a grain reads, a piece at a time.
    #[must_use]
    pub fn lanes(&self, level: usize) -> (&[f32], &[f32]) {
        if level == 0 {
            (self.source.lane(0), self.source.lane(1))
        } else {
            let level = &self.mips[level.min(MIPS) - 1];
            (&level[0], &level[1])
        }
    }

    /// ⛔⛔ **ONE STEREO READ** at `position` (in `level`'s own frames), in `tier`. ⚠ Past either
    /// end of the level is silence. The audio thread: nothing allocated.
    #[must_use]
    pub fn read(&self, sinc: &Sinc, level: usize, position: f64, tier: Tier) -> (f32, f32) {
        if !(position.is_finite() && position >= 0.0) {
            return (0.0, 0.0);
        }
        let (left, right) = self.lanes(level);
        match tier {
            Tier::Draft => read_linear(left, right, position),
            Tier::Normal => read_hermite(left, right, position),
            Tier::High => read_sinc(sinc, left, right, position),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(freq: f64, frames: usize, rate: f64) -> Arc<SampleData> {
        let lane: Vec<f32> = (0..frames)
            .map(|n| {
                #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
                let value = (core::f64::consts::TAU * freq * n as f64 / rate).sin() as f32;
                value
            })
            .collect();
        Arc::new(SampleData::from_lanes(lane.clone(), lane, rate))
    }

    #[test]
    fn every_window_starts_and_ends_at_rest_and_knows_its_mean() {
        let windows = Windows::get();
        for shape in 0..SHAPES {
            assert!(
                windows.at(shape, 0.0) < 0.06,
                "{shape} starts at {}",
                windows.at(shape, 0.0)
            );
            assert!(
                windows.at(shape, 0.999) < 0.06,
                "{shape} ends at {}",
                windows.at(shape, 0.999)
            );
            let peak = (0..100)
                .map(|i| windows.at(shape, i as f32 / 100.0))
                .fold(0.0f32, f32::max);
            assert!(peak > 0.95, "{shape} peaks at {peak}");
            let mean = windows.mean(shape);
            assert!((0.15..0.9).contains(&mean), "{shape}: {mean}");
        }
        // ⚠ Hann's mean is a half.
        assert!((windows.mean(0) - 0.5).abs() < 1e-3);
        assert_eq!(windows.at(0, 1.0), 0.0);
        assert_eq!(windows.at(0, -0.1), 0.0);
    }

    #[test]
    fn the_level_for_a_ratio_never_reads_above_the_output_band_in_normal() {
        assert_eq!(Tier::Normal.level_for(1.0), 0);
        assert_eq!(Tier::Normal.level_for(0.5), 0);
        assert_eq!(Tier::Normal.level_for(1.06), 1);
        assert_eq!(Tier::Normal.level_for(2.0), 1);
        assert_eq!(Tier::Normal.level_for(4.0), 2);
        assert_eq!(Tier::High.level_for(1.5), 1);
        assert_eq!(Tier::High.level_for(2.0), 1);
        assert_eq!(Tier::High.level_for(3.9), 2);
        assert_eq!(Tier::High.level_for(64.0), MIPS);
        assert_eq!(Tier::Draft.level_for(8.0), 0);
    }

    #[test]
    fn a_whole_frame_reads_as_itself_in_every_tier() {
        let data = LayerData::build(tone(440.0, 4_800, 48_000.0));
        let sinc = Sinc::get();
        let expected = data.source().lane(0)[1_000];
        for tier in [Tier::Draft, Tier::Normal, Tier::High] {
            let (left, right) = data.read(sinc, 0, 1_000.0, tier);
            assert!(
                (left - expected).abs() < 2e-3,
                "{tier:?}: {left} for {expected}"
            );
            assert_eq!(left, right);
        }
    }

    #[test]
    fn each_mip_level_halves_the_rate_and_keeps_a_tone_in_its_band() {
        // ⛔ A 1 kHz tone at level 2 (12 kHz) is still a 1 kHz tone at its old level; one at
        // 10 kHz, past level 2's band, is gone from it.
        let rate = 48_000.0;
        let low = LayerData::build(tone(1_000.0, 48_000, rate));
        let high = LayerData::build(tone(10_000.0, 48_000, rate));
        let level = 2;
        let (lane, _) = low.lanes(level);
        assert_eq!(lane.len(), 12_000);
        let rms = |lane: &[f32]| {
            let middle = &lane[lane.len() / 4..3 * lane.len() / 4];
            (middle.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / middle.len() as f64).sqrt()
        };
        assert!((rms(lane) - 0.707).abs() < 0.01, "{}", rms(lane));
        let (gone, _) = high.lanes(level);
        assert!(rms(gone) < 1e-3, "{}", rms(gone));
    }

    #[test]
    fn a_files_levels_are_built_once_and_freed_with_it() {
        let file = tone(220.0, 2_000, 48_000.0);
        let first = LayerData::prepared(&file);
        let again = LayerData::prepared(&file);
        assert!(Arc::ptr_eq(&first, &again));
        let other = LayerData::prepared(&tone(220.0, 2_000, 48_000.0));
        assert!(!Arc::ptr_eq(&first, &other));
        let weak = Arc::downgrade(&first);
        drop((first, again));
        assert!(
            weak.upgrade().is_none(),
            "the cache kept a file's levels alive"
        );
        assert!(file.frames() > 0);
    }
}
