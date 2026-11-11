//! ⛔⛔ **THE EIGHT SURFACES A DROP LANDS ON** — TASK-467 (PRD FR-143; the plan's FR-004).
//!
//! Each surface is a modal model struck by a Hertzian contact pulse: its modes (frequency
//! ratios over a base, how fast each dies), how much of the strike is a dry click, and how much a
//! drop's place on it changes which modes ring. ⚠ The ratios are physics, not samples:
//!
//! - **tin roof** — a thin rectangular plate's `m² + (k·n)²` series, the first 24;
//! - **window** — a square glass plate's `m² + n²`, high and long;
//! - **umbrella** — a circular membrane's Bessel ratios 1, 1.59, 2.14, 2.30, 2.65, 2.92, damped by
//!   the fabric;
//! - **wooden deck** — eight low, short modes; **leaf** — two soft ones and a rustle;
//!   **concrete** — a click and a tiny ring; **puddle** and **pond** — a splash, and bubbles.
//!
//! ⛔ **The far field is the same physics, cached** ([`Kernels`]): a drop too many to ring live
//! is one of these renders, struck as an event at its own time — never a loop, never a sample.

use core::f64::consts::TAU;

use super::map::Surface;
use super::physics;

/// The most modes a surface rings.
pub const MAX_MODES: usize = 24;

/// ⛔ **A surface's model.**
#[derive(Clone, Copy, Debug)]
pub struct Model {
    /// Its lowest mode, Hz.
    pub base_hz: f64,
    /// How long the lowest mode takes to fall 60 dB, seconds.
    pub t60: f64,
    /// How much faster each higher mode dies: `β_k = β₁·ratio^tilt`.
    pub tilt: f64,
    /// The dry click's share of the strike.
    pub click: f64,
    /// How long the click lasts, seconds.
    pub click_s: f64,
    /// How much one drop's place on it moves its pitch (a leaf is not the next leaf).
    pub jitter: f64,
    /// Its loudness.
    pub level: f64,
    /// How many of [`ratios`]'s modes it has.
    pub modes: usize,
}

/// ⛔ **The model for `surface`.**
#[must_use]
pub const fn model(surface: Surface) -> Model {
    match surface {
        Surface::Leaf => Model {
            base_hz: 950.0,
            t60: 0.035,
            tilt: 0.6,
            click: 0.55,
            click_s: 0.006,
            jitter: 0.18,
            level: 0.9,
            modes: 2,
        },
        Surface::TinRoof => Model {
            base_hz: 190.0,
            t60: 0.65,
            tilt: 0.35,
            click: 0.12,
            click_s: 0.0015,
            jitter: 0.006,
            level: 0.55,
            modes: 24,
        },
        Surface::Puddle => Model {
            base_hz: 1_250.0,
            t60: 0.012,
            tilt: 0.5,
            click: 0.6,
            click_s: 0.004,
            jitter: 0.12,
            level: 0.7,
            modes: 2,
        },
        Surface::Window => Model {
            base_hz: 1_750.0,
            t60: 0.16,
            tilt: 0.25,
            click: 0.25,
            click_s: 0.0008,
            jitter: 0.012,
            level: 0.45,
            modes: 12,
        },
        Surface::Umbrella => Model {
            base_hz: 380.0,
            t60: 0.07,
            tilt: 0.3,
            click: 0.18,
            click_s: 0.0012,
            jitter: 0.02,
            level: 0.8,
            modes: 6,
        },
        Surface::WoodDeck => Model {
            base_hz: 260.0,
            t60: 0.04,
            tilt: 0.45,
            click: 0.3,
            click_s: 0.0015,
            jitter: 0.04,
            level: 0.8,
            modes: 8,
        },
        Surface::Concrete => Model {
            base_hz: 2_600.0,
            t60: 0.006,
            tilt: 0.3,
            click: 0.85,
            click_s: 0.0012,
            jitter: 0.1,
            level: 0.75,
            modes: 2,
        },
        Surface::Pond => Model {
            base_hz: 900.0,
            t60: 0.01,
            tilt: 0.5,
            click: 0.35,
            click_s: 0.003,
            jitter: 0.15,
            level: 0.5,
            modes: 2,
        },
    }
}

/// The umbrella's membrane: the first six Bessel-zero ratios.
const MEMBRANE: [f64; 6] = [1.0, 1.59, 2.14, 2.30, 2.65, 2.92];

/// The deck's planks: eight low, nearly harmonic modes, stretched as wood stretches them.
const PLANKS: [f64; 8] = [1.0, 1.93, 2.71, 3.62, 4.40, 5.31, 6.12, 7.20];

/// ⛔ **The mode ratios of `surface`**, the lowest first, written into `out`; answers how many.
pub fn ratios(surface: Surface, out: &mut [f64; MAX_MODES]) -> usize {
    match surface {
        Surface::TinRoof => plate(1.37, 24, out),
        Surface::Window => plate(1.0, 12, out),
        Surface::Umbrella => copy(&MEMBRANE, out),
        Surface::WoodDeck => copy(&PLANKS, out),
        Surface::Leaf => copy(&[1.0, 1.72], out),
        Surface::Puddle => copy(&[1.0, 1.48], out),
        Surface::Concrete => copy(&[1.0, 2.37], out),
        Surface::Pond => copy(&[1.0, 1.61], out),
    }
}

/// `ratios`, copied.
fn copy(ratios: &[f64], out: &mut [f64; MAX_MODES]) -> usize {
    let n = ratios.len().min(MAX_MODES);
    out[..n].copy_from_slice(&ratios[..n]);
    n
}

/// ⛔ **A thin plate's modes** `m² + (aspect·n)²`, the first `count`, over the lowest.
fn plate(aspect: f64, count: usize, out: &mut [f64; MAX_MODES]) -> usize {
    let mut all = [0.0_f64; 64];
    let mut at = 0;
    for m in 1..=8_u32 {
        for n in 1..=8_u32 {
            all[at] = f64::from(m * m) + (aspect * f64::from(n)).powi(2);
            at += 1;
        }
    }
    all.sort_by(f64::total_cmp);
    let n = count.min(MAX_MODES);
    let lowest = all[0];
    for (slot, value) in out.iter_mut().zip(&all).take(n) {
        *slot = value / lowest;
    }
    n
}

/// ⛔ **One mode's pole**, `r·e^(iω)`, for `hz` dying at `beta` per second.
#[must_use]
pub fn pole(hz: f64, beta: f64, sample_rate: f64) -> (f64, f64) {
    let r = (-beta / sample_rate).exp();
    let w = TAU * hz.clamp(10.0, 0.45 * sample_rate) / sample_rate;
    (r * w.cos(), r * w.sin())
}

/// A mode's decay rate, per second, for a surface's `t60` and its ratio.
#[must_use]
pub fn beta(model: Model, ratio: f64) -> f64 {
    (1_000f64.ln() / model.t60.max(1e-4)) * ratio.powf(model.tilt)
}

/// ⛔ **How long a strike of this surface takes to fall 80 dB**, seconds — when its voice ends.
#[must_use]
pub fn lifetime(model: Model) -> f64 {
    let slowest = 1_000f64.ln() / model.t60.max(1e-4);
    (10_000f64.ln() / slowest).max(model.click_s) + 0.002
}

/// A counter-based noise sample, `-1 ..= 1`, for `key` at `t`.
#[must_use]
pub fn hashed(key: u64, t: u64) -> f64 {
    let mut z = key ^ t.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    #[allow(clippy::cast_precision_loss)]
    let unit = ((z >> 11) as f64) * (1.0 / 9_007_199_254_740_992.0);
    unit.mul_add(2.0, -1.0)
}

/// The size classes the far field is cached at, mm.
pub const KERNEL_SIZES_MM: [f64; 4] = [0.6, 1.2, 2.4, 4.0];
/// How many strikes of each class and surface are cached.
pub const KERNEL_VARIANTS: usize = 8;
/// The longest a cached strike lasts, seconds.
pub const KERNEL_MAX_S: f64 = 0.12;

/// ⛔⛔ **THE FAR FIELD'S CACHED STRIKES** — every surface, four drop sizes, eight places on it,
/// rendered once off the audio thread from the live model and struck as events.
#[derive(Clone, Debug, Default)]
pub struct Kernels {
    /// Every render, end to end.
    pub samples: Vec<f32>,
    /// Where each starts in [`Self::samples`].
    pub offsets: Vec<usize>,
    /// How long each is.
    pub lengths: Vec<usize>,
}

impl Kernels {
    /// The index of one cached strike.
    #[must_use]
    pub const fn index(surface: usize, size: usize, variant: usize) -> usize {
        (surface * KERNEL_SIZES_MM.len() + size) * KERNEL_VARIANTS + variant
    }

    /// ⛔ **Every surface's strikes at `sample_rate`** — off the audio thread, in `prepare`.
    #[must_use]
    pub fn build(sample_rate: f64) -> Self {
        let mut kernels = Self::default();
        let mut ratio = [0.0; MAX_MODES];
        for (s, surface) in Surface::ALL.iter().enumerate() {
            let model = model(*surface);
            let count = ratios(*surface, &mut ratio).min(model.modes);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let length = ((lifetime(model).min(KERNEL_MAX_S) * sample_rate) as usize).max(32);
            for (b, d_mm) in KERNEL_SIZES_MM.iter().enumerate() {
                for variant in 0..KERNEL_VARIANTS {
                    let key = 0xFA12_u64 ^ ((s as u64) << 32) ^ ((b as u64) << 16) ^ variant as u64;
                    #[allow(clippy::cast_precision_loss)]
                    let place = (variant as f64 + 0.5) / KERNEL_VARIANTS as f64;
                    let detune = 1.0 + model.jitter * hashed(key, 1);
                    let mut poles = [(0.0, 0.0); MAX_MODES];
                    let mut gains = [0.0; MAX_MODES];
                    let total: f64 = (0..count).map(|k| strike_gain(k, place)).sum();
                    for k in 0..count {
                        let hz = model.base_hz * ratio[k] * detune;
                        poles[k] = pole(hz, beta(model, ratio[k]), sample_rate);
                        gains[k] = strike_gain(k, place) / total.max(1e-9);
                    }
                    let start = kernels.samples.len();
                    let velocity = physics::terminal_velocity(*d_mm);
                    render_strike(
                        &mut kernels.samples,
                        length,
                        sample_rate,
                        model,
                        &poles[..count],
                        &gains[..count],
                        *d_mm,
                        velocity,
                        key,
                    );
                    kernels.offsets.push(start);
                    kernels.lengths.push(length);
                }
            }
        }
        kernels
    }
}

/// ⛔ **A mode's share of a strike at `place` across the surface** — the strike-position
/// weighting: `|sin(π·(k+1)·place)|`, over a gentle fall with the mode's number.
#[must_use]
pub fn strike_gain(k: usize, place: f64) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let order = (k + 1) as f64;
    (core::f64::consts::PI * order * place)
        .sin()
        .abs()
        .max(0.08)
        / order.powf(0.6)
}

/// ⛔ **One drop's strike, rendered offline** into `out` (`length` samples, unit size): the
/// contact pulse into the modes, and the click; faded over its last fifth, so a cut is never a
/// click of its own.
#[allow(clippy::too_many_arguments)]
fn render_strike(
    out: &mut Vec<f32>,
    length: usize,
    sample_rate: f64,
    model: Model,
    poles: &[(f64, f64)],
    gains: &[f64],
    d_mm: f64,
    velocity: f64,
    key: u64,
) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let pulse = ((physics::contact_seconds(d_mm, velocity) * sample_rate) as usize).max(1);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let click = ((model.click_s * sample_rate) as usize).max(1);
    let mut state = [(0.0_f64, 0.0_f64); MAX_MODES];
    let fade_from = length - length / 5;
    for t in 0..length {
        #[allow(clippy::cast_precision_loss)]
        let x = if t < pulse {
            let phase = physics::HALF_TURN * (t as f64 + 0.5) / pulse as f64;
            phase.sin() * core::f64::consts::FRAC_PI_2 / pulse as f64
        } else {
            0.0
        };
        #[allow(clippy::cast_precision_loss)]
        let mut sum = if t < click {
            model.click * hashed(key, t as u64) * (1.0 - t as f64 / click as f64) * 0.5
        } else {
            0.0
        };
        for (k, ((pr, pi), g)) in poles.iter().zip(gains).enumerate() {
            let (yr, yi) = state[k];
            let nr = pr * yr - pi * yi + g * x;
            let ni = pi * yr + pr * yi;
            state[k] = (nr, ni);
            sum += ni;
        }
        #[allow(clippy::cast_precision_loss)]
        let fade = if t >= fade_from {
            1.0 - (t - fade_from) as f64 / (length - fade_from).max(1) as f64
        } else {
            1.0
        };
        #[allow(clippy::cast_possible_truncation)]
        out.push((sum * fade * model.level) as f32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tin_roof_rings_a_plates_inharmonic_series() {
        let mut out = [0.0; MAX_MODES];
        let n = ratios(Surface::TinRoof, &mut out);
        assert_eq!(n, 24);
        assert_eq!(out[0], 1.0);
        // ⚠ Rising, and not a harmonic series.
        assert!(out[..n].windows(2).all(|pair| pair[1] >= pair[0]));
        let harmonic = out[..n]
            .iter()
            .filter(|r| (*r - r.round()).abs() < 0.01)
            .count();
        assert!(
            harmonic < n / 2,
            "{harmonic} of {n} modes sat on whole numbers"
        );
        let umbrella = ratios(Surface::Umbrella, &mut out);
        assert_eq!(&out[..umbrella], &MEMBRANE);
    }

    #[test]
    fn every_surface_has_its_own_signature() {
        // ⛔ FR-004: each surface's strike differs from every other's in where its energy sits
        // (the spectral centroid) or how long it lasts.
        let rate = 48_000.0;
        let kernels = Kernels::build(rate);
        let mut signatures = Vec::new();
        for s in 0..Surface::ALL.len() {
            let i = Kernels::index(s, 2, 0);
            let wave =
                &kernels.samples[kernels.offsets[i]..kernels.offsets[i] + kernels.lengths[i]];
            let energy: f64 = wave.iter().map(|x| f64::from(*x).powi(2)).sum();
            assert!(energy > 1e-9, "{:?} made no sound", Surface::ALL[s]);
            // Zero crossings a second: a centroid's stand-in.
            let crossings = wave
                .windows(2)
                .filter(|w| (w[0] >= 0.0) != (w[1] >= 0.0))
                .count();
            #[allow(clippy::cast_precision_loss)]
            let brightness = crossings as f64 / (wave.len() as f64 / rate);
            #[allow(clippy::cast_precision_loss)]
            let length = wave.len() as f64 / rate;
            signatures.push((Surface::ALL[s], brightness, length));
        }
        for (i, a) in signatures.iter().enumerate() {
            for b in signatures.iter().skip(i + 1) {
                let brighter = (a.1 - b.1).abs() / a.1.max(b.1) > 0.1;
                let longer = (a.2 - b.2).abs() / a.2.max(b.2) > 0.1;
                assert!(
                    brighter || longer,
                    "{:?} and {:?} sound alike: {a:?} {b:?}",
                    a.0,
                    b.0
                );
            }
        }
        // ⚠ The tin roof rings longest, concrete is the shortest.
        let roof = signatures[Surface::TinRoof.index()].2;
        let concrete = signatures[Surface::Concrete.index()].2;
        assert!(roof > 5.0 * concrete);
    }
}
