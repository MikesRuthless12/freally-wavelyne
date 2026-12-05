//! ⛔ **What every filter model shares**: the prewarped gain, the two trapezoidal (TPT) building
//! blocks every model is made of, the saturators, and the complex arithmetic the responses are
//! drawn with.
//!
//! ⚠ **Inside the filter seam on purpose.** The engine cannot name `wavelyne_dsp` (SEAMS.md), so
//! the per-voice filters keep their own small pieces here, once, for every model in this folder.
//! ⛔ No `mul_add`, `floor`, `fract`, `tanh` or `exp` in a per-sample path (SEAMS.md, *Speed*):
//! every saturator here is a rational function or a compare.

use core::f64::consts::PI;

/// ⛔ **The trapezoidal integrator's gain** for a cutoff: `tan(π·f/rate)`, the cutoff held between
/// 1 Hz and 0.49 of the rate, a non-finite cutoff read as 1 kHz.
#[must_use]
pub fn warp(cutoff: f64, rate: f64) -> f64 {
    let rate = if rate.is_finite() && rate > 1.0 {
        rate
    } else {
        48_000.0
    };
    let cutoff = if cutoff.is_finite() {
        cutoff.clamp(1.0, 0.49 * rate)
    } else {
        1_000.0
    };
    (PI * cutoff / rate).tan()
}

/// ⛔ **Where a frequency sits against a gain**, as the analog prototype sees it: `tan(π·f/rate)/g`.
/// Every model's response is its prototype evaluated at `s = j·w` with this `w` — the bilinear
/// transform with the cutoff prewarped, exactly what the trapezoidal integrators realise.
#[must_use]
pub fn analog(freq: f64, rate: f64, g: f64) -> f64 {
    let rate = if rate.is_finite() && rate > 1.0 {
        rate
    } else {
        48_000.0
    };
    let freq = freq.clamp(0.0, 0.499_999 * rate);
    (PI * freq / rate).tan() / g.max(1e-12)
}

/// A state cleaned at a segment's end: a non-finite value never poisons the filter, and nothing
/// decays into subnormals.
#[inline]
#[must_use]
pub fn clean(value: f64) -> f64 {
    if value.is_finite() && value.abs() > 1e-20 {
        value
    } else {
        0.0
    }
}

/// The loudest input a filter takes: ±10⁶ (240 dB above full scale), so nothing it holds can
/// overflow.
pub const LOUDEST: f64 = 1e6;

/// A sample cleaned on its way in: a non-finite input is silence, an absurd one held at
/// [`LOUDEST`].
#[inline]
#[must_use]
pub fn finite(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(-LOUDEST, LOUDEST)
    } else {
        0.0
    }
}

// ── The saturators ───────────────────────────────────────────────────────────────────────────

/// ⛔ **A soft clip** — `tanh`'s shape by a rational function: odd, monotone, `|y| ≤ 1`, unit
/// slope at zero, and flat where it meets ±1 at ±3. ⚠ Linear to −60 dB below 0.01, so a filter
/// saturating through it measures as its linear response at small levels.
#[inline]
#[must_use]
pub fn soft(x: f64) -> f64 {
    let x = x.clamp(-3.0, 3.0);
    let x2 = x * x;
    x * (27.0 + x2) / (27.0 + 9.0 * x2)
}

/// A hard clip at ±1.
#[inline]
#[must_use]
pub fn hard(x: f64) -> f64 {
    x.clamp(-1.0, 1.0)
}

/// A triangle fold: the identity inside ±1, folded back at each edge.
#[inline]
#[must_use]
pub fn fold(x: f64) -> f64 {
    if (-1.0..=1.0).contains(&x) {
        return x;
    }
    if !x.is_finite() {
        return 0.0;
    }
    let t = crate::warp::fraction((x + 1.0) * 0.25);
    1.0 - 4.0 * (t - 0.5).abs()
}

/// A lopsided soft clip: the positive side gives way sooner, which adds even harmonics. Unit
/// slope and zero at zero.
#[inline]
#[must_use]
pub fn lopsided(x: f64) -> f64 {
    (soft(x + LOPSIDED_BIAS) - LOPSIDED_ZERO) * LOPSIDED_GAIN
}

/// Where [`lopsided`] sits on [`soft`].
const LOPSIDED_BIAS: f64 = 0.35;
/// `soft(LOPSIDED_BIAS)`, so [`lopsided`] passes through zero (held by a test).
const LOPSIDED_ZERO: f64 = 0.337_794_680_188_595_3;
/// The reciprocal of [`soft`]'s slope at the bias, so [`lopsided`]'s slope at zero is one (held
/// by a test).
const LOPSIDED_GAIN: f64 = 1.113_438_006_484_106_7;

/// ⛔ **One of the saturators, by name** — what a network or a comb puts in its loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Curve {
    /// [`soft`].
    Soft,
    /// [`hard`].
    Hard,
    /// [`fold`].
    Fold,
    /// [`lopsided`].
    Lopsided,
    /// Quantised to steps (a crush): not linear at any level.
    Steps,
}

impl Curve {
    /// `curve(x·h)/h`: linear (unit slope) at small `x`, giving way near `1/h`. `h` is the
    /// hardness; `steps` is the crush's step count across ±1.
    #[inline]
    #[must_use]
    pub fn apply(self, x: f64, h: f64, steps: f64) -> f64 {
        let y = x * h;
        let shaped = match self {
            Self::Soft => soft(y),
            Self::Hard => hard(y),
            Self::Fold => fold(y),
            Self::Lopsided => lopsided(y),
            Self::Steps => {
                let clipped = soft(y);
                #[allow(clippy::cast_possible_truncation)]
                let step = (clipped * steps + if clipped < 0.0 { -0.5 } else { 0.5 }) as i64;
                // ⚠ A multiply by the reciprocal, which the compiler lifts out of the loop.
                #[allow(clippy::cast_precision_loss)]
                let quantised = step as f64 * (1.0 / steps);
                quantised
            }
        };
        shaped * (1.0 / h)
    }
}

// ── The two building blocks ──────────────────────────────────────────────────────────────────

/// ⛔ **A trapezoidal state-variable stage's coefficients** (a published book on *the art of VA filter
/// Design*, 2012, ch. 4): set once a segment, then [`Stage::tick`] once a sample. One stage gives
/// low pass (`v2`), band pass (`v1`), and high pass (`x − k·v1 − v2`) from one pair of
/// integrators.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stage {
    a1: f64,
    a2: f64,
    a3: f64,
    /// The damping, `2·ζ` (√2 is Butterworth).
    pub k: f64,
}

impl Stage {
    /// At gain `g` ([`warp`]) and damping `k`.
    #[must_use]
    pub fn new(g: f64, k: f64) -> Self {
        let a1 = 1.0 / (1.0 + g * (g + k));
        Self {
            a1,
            a2: g * a1,
            a3: g * g * a1,
            k,
        }
    }

    /// One sample: `(band, low)` — `v1` and `v2`. `state` is `[ic1, ic2]`.
    #[inline]
    pub fn tick(&self, state: &mut [f64; 2], x: f64) -> (f64, f64) {
        let v3 = x - state[1];
        let v1 = self.a1 * state[0] + self.a2 * v3;
        let v2 = self.a2 * state[0] + self.a3 * v3 + state[1];
        state[0] = 2.0 * v1 - state[0];
        state[1] = 2.0 * v2 - state[1];
        (v1, v2)
    }
}

/// ⛔ **A trapezoidal one-pole**: low pass `v + s`, high pass `x − low`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OnePole {
    /// `g / (1 + g)`.
    big_g: f64,
}

impl OnePole {
    /// At gain `g` ([`warp`]).
    #[must_use]
    pub fn new(g: f64) -> Self {
        Self {
            big_g: g / (1.0 + g),
        }
    }

    /// One sample's low pass; `state` is the integrator's.
    #[inline]
    pub fn low(&self, state: &mut f64, x: f64) -> f64 {
        let v = self.big_g * (x - *state);
        let low = v + *state;
        *state = low + v;
        low
    }
}

/// The damping `k` at a resonance `0 ..= 1` — the same law as the seeded state-variable filter:
/// √2 (no peak) down to 0.03 (about 30 dB).
#[must_use]
pub fn damping(resonance: f64) -> f64 {
    let resonance = resonance.clamp(0.0, 1.0);
    core::f64::consts::SQRT_2 * (1.0 - resonance) + 0.03 * resonance
}

// ── Complex arithmetic, for the responses ──────────────────────────────────────────────────

/// A complex number — only for drawing and measuring responses, never on the audio thread.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cx {
    /// Real part.
    pub re: f64,
    /// Imaginary part.
    pub im: f64,
}

impl Cx {
    /// `re + j·im`.
    #[must_use]
    pub const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    /// A real number.
    #[must_use]
    pub const fn real(re: f64) -> Self {
        Self { re, im: 0.0 }
    }

    /// `e^{−jθ}`.
    #[must_use]
    pub fn delay(theta: f64) -> Self {
        Self::new(theta.cos(), -theta.sin())
    }

    /// The modulus.
    #[must_use]
    pub fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }

    /// The argument.
    #[must_use]
    pub fn arg(self) -> f64 {
        self.im.atan2(self.re)
    }

    /// In decibels, floored at −240.
    #[must_use]
    pub fn db(self) -> f64 {
        20.0 * self.abs().max(1e-12).log10()
    }

    /// Times a real number.
    #[must_use]
    pub fn scale(self, by: f64) -> Self {
        Self::new(self.re * by, self.im * by)
    }

    /// The reciprocal.
    #[must_use]
    pub fn recip(self) -> Self {
        let d = (self.re * self.re + self.im * self.im).max(1e-300);
        Self::new(self.re / d, -self.im / d)
    }
}

impl core::ops::Add for Cx {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self::new(self.re + other.re, self.im + other.im)
    }
}

impl core::ops::Sub for Cx {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self::new(self.re - other.re, self.im - other.im)
    }
}

impl core::ops::Mul for Cx {
    type Output = Self;
    fn mul(self, other: Self) -> Self {
        Self::new(
            self.re * other.re - self.im * other.im,
            self.re * other.im + self.im * other.re,
        )
    }
}

impl core::ops::Div for Cx {
    type Output = Self;
    fn div(self, other: Self) -> Self {
        let d = (other.re * other.re + other.im * other.im).max(1e-300);
        Self::new(
            (self.re * other.re + self.im * other.im) / d,
            (self.im * other.re - self.re * other.im) / d,
        )
    }
}

/// The state-variable stage's three responses at `s = j·w`: `(low, band, high)`, band
/// un-normalised (`v1`).
#[must_use]
pub fn stage_response(w: f64, k: f64) -> (Cx, Cx, Cx) {
    let den = Cx::new(1.0 - w * w, k * w);
    let low = den.recip();
    let band = Cx::new(0.0, w) / den;
    let high = Cx::real(-w * w) / den;
    (low, band, high)
}

/// The one-pole's low pass at `s = j·w`.
#[must_use]
pub fn one_pole_response(w: f64) -> Cx {
    Cx::new(1.0, w).recip()
}

/// A dry/wet mix of a response: `1 − mix + mix·h`.
#[must_use]
pub fn mixed(h: Cx, mix: f64) -> Cx {
    let mix = mix.clamp(0.0, 1.0);
    Cx::real(1.0 - mix) + h.scale(mix)
}

/// ⛔ **The input drive every model shares**: `push = 1 + 9·drive`; the input is pushed by it,
/// soft-clipped unless the drive is clean, and the model's output brought back down by it. A
/// linear model in clean mode is unchanged by drive; a saturating one is pushed harder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drive {
    /// The gain in.
    pub push: f64,
    /// Its reciprocal, out.
    pub pull: f64,
    /// Whether the input clips.
    pub clips: bool,
}

impl Drive {
    /// From the settings' drive and clean flag.
    #[must_use]
    pub fn new(drive: f64, clean: bool) -> Self {
        let drive = if drive.is_finite() {
            drive.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let push = 1.0 + 9.0 * drive;
        Self {
            push,
            pull: 1.0 / push,
            clips: drive > 0.0 && !clean,
        }
    }

    /// One sample in.
    #[inline]
    #[must_use]
    pub fn input(&self, x: f64) -> f64 {
        let x = finite(x) * self.push;
        if self.clips {
            soft(x)
        } else {
            x
        }
    }
}

/// The Lagrange four-point weights for a fractional position `mu` in `0 ..= 1` between the
/// second and third of four points (at −1, 0, 1, 2).
#[must_use]
pub fn lagrange(mu: f64) -> [f64; 4] {
    let (a, b, c, d) = (mu + 1.0, mu, mu - 1.0, mu - 2.0);
    [
        -b * c * d / 6.0,
        a * c * d / 2.0,
        -a * b * d / 2.0,
        a * b * c / 6.0,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_soft_clip_is_tanh_like_and_bounded() {
        for i in -400..=400 {
            let x = f64::from(i) / 50.0;
            let y = soft(x);
            assert!(y.abs() <= 1.0 + 1e-12);
            assert!((y - x.tanh()).abs() < 0.03, "{x}: {y} against {}", x.tanh());
        }
        assert!((soft(0.001) - 0.001).abs() < 1e-9);
        assert!((soft(LOPSIDED_BIAS) - LOPSIDED_ZERO).abs() < 1e-15);
        assert!(lopsided(0.0).abs() < 1e-15);
        assert!(((lopsided(1e-4) - lopsided(-1e-4)) / 2e-4 - 1.0).abs() < 1e-3);
        assert_eq!(fold(0.5), 0.5);
        assert!((fold(1.5) - 0.5).abs() < 1e-12);
        assert!((fold(-1.5) + 0.5).abs() < 1e-12);
        assert!((Curve::Steps.apply(0.26, 1.0, 4.0) - 0.25).abs() < 0.01);
    }

    #[test]
    fn lagrange_weights_sum_to_one_and_hit_their_points() {
        for mu in [0.0, 0.25, 0.5, 0.9] {
            let w = lagrange(mu);
            assert!((w.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        }
        assert_eq!(lagrange(0.0), [0.0, 1.0, 0.0, 0.0]);
    }
}
