//! The amp's building blocks, all `f64` inside (a 100 Hz shelf at eight times
//! 48 kHz sits too close to the unit circle for `f32` coefficients):
//!
//! - [`Biquad`] — a transposed direct form II biquad, designed by the RBJ
//!   audio-EQ cookbook: low- and high-pass, peak, low and high shelf.
//! - [`OnePole`] — a first-order low-pass, or the high-pass left when it is
//!   taken away (a coupling capacitor).
//! - [`Shaper`] — the soft clip every tube stage is made of, anti-aliased by
//!   its antiderivative.
//!
//! ⛔ **Safe on the audio thread.** Plain `Copy` structs; a tick is a handful
//! of multiplies and adds (and one square root and one division in the
//! shaper) — no allocation, no lock and no transcendental function. Every
//! `sin`, `cos` and `exp` happens when a filter is designed, in `Amp::new`.
//! A state under [`TINY`] is flushed to exact zero every 256 samples (by
//! `Amp::process`), so nothing decays into the subnormal numbers.

use std::f64::consts::PI;

/// Far under hearing (−400 dB): a state this small is flushed to exact zero.
pub(crate) const TINY: f64 = 1e-20;

/// `x` under [`TINY`] as exact zero.
#[inline]
pub(crate) fn flush(x: &mut f64) {
    if x.abs() < TINY {
        *x = 0.0;
    }
}

/// `a / b`, complex (TASK-648); a vanishing `b` answers zero.
pub(crate) fn complex_div(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    let den = b.0 * b.0 + b.1 * b.1;
    if den < 1e-300 {
        return (0.0, 0.0);
    }
    ((a.0 * b.0 + a.1 * b.1) / den, (a.1 * b.0 - a.0 * b.1) / den)
}

/// `a · b`, complex (TASK-648).
pub(crate) fn complex_mul(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

/// ⛔ **An antiderivative-averaged bend's small-signal response** at `hz` at `rate`:
/// `(1 + z⁻¹) / 2`, complex (TASK-648) — the same filter [`mean_db`] gives the size of.
pub(crate) fn mean_response(rate: f64, hz: f64) -> (f64, f64) {
    let w = 2.0 * PI * hz / rate;
    (0.5 * (1.0 + w.cos()), -0.5 * w.sin())
}

/// A biquad's coefficients (normalised by `a0`) and its two states.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    s1: f64,
    s2: f64,
}

/// The cookbook's `cos(w0)` and `alpha` for `hz` at `rate` with quality `q`.
/// The frequency is held under 0.45 of the rate, so a filter designed for a
/// low host rate stays a filter.
fn angle(rate: f64, hz: f64, q: f64) -> (f64, f64) {
    let w0 = 2.0 * PI * hz.min(0.45 * rate) / rate;
    (w0.cos(), w0.sin() / (2.0 * q))
}

/// The cookbook's shelf gain `A` for `db`.
fn shelf_gain(db: f64) -> f64 {
    10f64.powf(db / 40.0)
}

/// A shelf's quality: the cookbook's slope `S = 1`, the steepest without a bump.
const SHELF_Q: f64 = std::f64::consts::FRAC_1_SQRT_2;

impl Biquad {
    fn normalised([b0, b1, b2]: [f64; 3], [a0, a1, a2]: [f64; 3]) -> Self {
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            s1: 0.0,
            s2: 0.0,
        }
    }

    /// 12 dB per octave above `hz` gone.
    pub(crate) fn lowpass(rate: f64, hz: f64, q: f64) -> Self {
        let (cos, alpha) = angle(rate, hz, q);
        let b = (1.0 - cos) / 2.0;
        Self::normalised([b, 1.0 - cos, b], [1.0 + alpha, -2.0 * cos, 1.0 - alpha])
    }

    /// 12 dB per octave below `hz` gone.
    pub(crate) fn highpass(rate: f64, hz: f64, q: f64) -> Self {
        let (cos, alpha) = angle(rate, hz, q);
        let b = (1.0 + cos) / 2.0;
        Self::normalised([b, -(1.0 + cos), b], [1.0 + alpha, -2.0 * cos, 1.0 - alpha])
    }

    /// `db` around `hz`, as wide as `q` says.
    pub(crate) fn peak(rate: f64, hz: f64, q: f64, db: f64) -> Self {
        let (cos, alpha) = angle(rate, hz, q);
        let a = shelf_gain(db);
        Self::normalised(
            [1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a],
            [1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a],
        )
    }

    /// `db` below `hz`.
    pub(crate) fn low_shelf(rate: f64, hz: f64, db: f64) -> Self {
        let (cos, alpha) = angle(rate, hz, SHELF_Q);
        let a = shelf_gain(db);
        let root = 2.0 * a.sqrt() * alpha;
        Self::normalised(
            [
                a * ((a + 1.0) - (a - 1.0) * cos + root),
                2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
                a * ((a + 1.0) - (a - 1.0) * cos - root),
            ],
            [
                (a + 1.0) + (a - 1.0) * cos + root,
                -2.0 * ((a - 1.0) + (a + 1.0) * cos),
                (a + 1.0) + (a - 1.0) * cos - root,
            ],
        )
    }

    /// `db` above `hz`.
    pub(crate) fn high_shelf(rate: f64, hz: f64, db: f64) -> Self {
        let (cos, alpha) = angle(rate, hz, SHELF_Q);
        let a = shelf_gain(db);
        let root = 2.0 * a.sqrt() * alpha;
        Self::normalised(
            [
                a * ((a + 1.0) + (a - 1.0) * cos + root),
                -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
                a * ((a + 1.0) + (a - 1.0) * cos - root),
            ],
            [
                (a + 1.0) - (a - 1.0) * cos + root,
                2.0 * ((a - 1.0) - (a + 1.0) * cos),
                (a + 1.0) - (a - 1.0) * cos - root,
            ],
        )
    }

    /// Its gain at `hz` at `rate`, dB: `|H(e^{jω})|` of its own coefficients,
    /// so the curve is the filter that runs (TASK-379).
    pub(crate) fn magnitude_db(&self, rate: f64, hz: f64) -> f64 {
        let w = 2.0 * PI * hz / rate;
        let (c1, s1) = (w.cos(), w.sin());
        let (c2, s2) = ((2.0 * w).cos(), (2.0 * w).sin());
        let num = (self.b0 + self.b1 * c1 + self.b2 * c2).hypot(self.b1 * s1 + self.b2 * s2);
        let den = (1.0 + self.a1 * c1 + self.a2 * c2).hypot(self.a1 * s1 + self.a2 * s2);
        20.0 * (num / den).log10()
    }

    /// ⛔ **Its complex gain at `hz` at `rate`** (TASK-648): the coefficients that run, on
    /// the unit circle — for a curve that multiplies filters with their phase.
    pub(crate) fn response(&self, rate: f64, hz: f64) -> (f64, f64) {
        let w = 2.0 * PI * hz / rate;
        let (c1, s1) = (w.cos(), -w.sin());
        let (c2, s2) = ((2.0 * w).cos(), -(2.0 * w).sin());
        let num = (
            self.b0 + self.b1 * c1 + self.b2 * c2,
            self.b1 * s1 + self.b2 * s2,
        );
        let den = (
            1.0 + self.a1 * c1 + self.a2 * c2,
            self.a1 * s1 + self.a2 * s2,
        );
        complex_div(num, den)
    }

    /// One sample through.
    #[inline]
    pub(crate) fn tick(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.s1;
        self.s1 = self.b1 * x - self.a1 * y + self.s2;
        self.s2 = self.b2 * x - self.a2 * y;
        y
    }

    pub(crate) fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
    }

    /// ⛔ These coefficients with `from`'s state (TASK-648): a knob that moves a filter mid-note
    /// re-designs it without emptying it.
    #[must_use]
    pub(crate) fn with_state(mut self, from: &Self) -> Self {
        self.s1 = from.s1;
        self.s2 = from.s2;
        self
    }

    pub(crate) fn flush(&mut self) {
        flush(&mut self.s1);
        flush(&mut self.s2);
    }
}

/// `buf` in place through `filters` in turn, a sample at a time through all
/// of them, so their recursions overlap rather than wait for each other.
pub(crate) fn cascade<const N: usize>(filters: &mut [Biquad; N], buf: &mut [f64]) {
    let mut local = *filters;
    for v in buf {
        let mut x = *v;
        for filter in &mut local {
            x = filter.tick(x);
        }
        *v = x;
    }
    *filters = local;
}

/// A first-order low-pass (`y += a·(x − y)`).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct OnePole {
    a: f64,
    z: f64,
}

impl OnePole {
    pub(crate) fn new(rate: f64, hz: f64) -> Self {
        Self {
            a: 1.0 - (-2.0 * PI * hz / rate).exp(),
            z: 0.0,
        }
    }

    #[inline]
    pub(crate) fn lowpass(&mut self, x: f64) -> f64 {
        self.z += self.a * (x - self.z);
        self.z
    }

    /// What the low-pass leaves: a coupling capacitor, so DC never builds up.
    #[inline]
    pub(crate) fn highpass(&mut self, x: f64) -> f64 {
        x - self.lowpass(x)
    }

    /// The low-pass's gain at `hz` at `rate`, dB — `a / (1 − (1 − a)·z⁻¹)`
    /// on the unit circle, from its own coefficient (TASK-387).
    pub(crate) fn lowpass_db(&self, rate: f64, hz: f64) -> f64 {
        let w = 2.0 * PI * hz / rate;
        let b = 1.0 - self.a;
        let den = (1.0 - b * w.cos()).hypot(b * w.sin());
        20.0 * (self.a / den).log10()
    }

    /// The high-pass's gain at `hz` at `rate`, dB: one minus the low-pass,
    /// `(1 − a)·(1 − z⁻¹) / (1 − (1 − a)·z⁻¹)` (TASK-387).
    pub(crate) fn highpass_db(&self, rate: f64, hz: f64) -> f64 {
        let w = 2.0 * PI * hz / rate;
        let b = 1.0 - self.a;
        let num = b * 2.0 * (w / 2.0).sin().abs();
        let den = (1.0 - b * w.cos()).hypot(b * w.sin());
        20.0 * (num / den).log10()
    }

    /// ⛔ The low-pass's complex gain at `hz` at `rate`, `a / (1 − (1 − a)·z⁻¹)` (TASK-648).
    pub(crate) fn lowpass_response(&self, rate: f64, hz: f64) -> (f64, f64) {
        let w = 2.0 * PI * hz / rate;
        let b = 1.0 - self.a;
        complex_div((self.a, 0.0), (1.0 - b * w.cos(), b * w.sin()))
    }

    /// The high-pass's complex gain: one minus the low-pass's.
    pub(crate) fn highpass_response(&self, rate: f64, hz: f64) -> (f64, f64) {
        let (re, im) = self.lowpass_response(rate, hz);
        (1.0 - re, -im)
    }

    pub(crate) fn reset(&mut self) {
        self.z = 0.0;
    }

    /// These coefficients with `from`'s state (TASK-648).
    #[must_use]
    pub(crate) fn with_state(mut self, from: &Self) -> Self {
        self.z = from.z;
        self
    }

    pub(crate) fn flush(&mut self) {
        flush(&mut self.z);
    }
}

/// ⛔⛔ **A bend the crate averages**: its curve and its antiderivative — all [`Mean`] needs
/// of it (TASK-648).
pub(crate) trait Bend {
    /// The curve at `x`.
    fn value(&self, x: f64) -> f64;
    /// Its antiderivative at `x`.
    fn area(&self, x: f64) -> f64;
}

/// Below this step between two inputs the mean is taken at their midpoint.
pub(crate) const STEP_FLOOR: f64 = 1e-9;

/// ⛔⛔ **THE ONE ANTIDERIVATIVE MEAN** (TASK-648): every bend the crate has besides the
/// [`Shaper`] — the pedals' clips, the dead zone, the power valves, the pentode's knee and the
/// triode stages' solved curves — is averaged here and nowhere else: `(F(x) − F(x₋₁)) /
/// (x − x₋₁)`, the bend's mean between the last input and this one, and the bend itself at
/// their midpoint when the step is too small to divide by ([`STEP_FLOOR`]). ⚠ The [`Shaper`]
/// keeps its own branch-free form, which the soft clip's square roots allow and no other
/// curve here does. ⚠ The crate's own and not `wavelyne-dsp`'s `shaper`: `wavelyne-amp`
/// has no dependencies at all, by its rule (`Cargo.toml`).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Mean {
    last_x: f64,
    last_area: f64,
}

impl Mean {
    /// At rest at `x` under `bend`.
    pub(crate) fn at(bend: &impl Bend, x: f64) -> Self {
        Self {
            last_x: x,
            last_area: bend.area(x),
        }
    }

    /// ⛔ `bend` changed its shape: the history is re-read under the new curve, so the next
    /// sample does not spike.
    pub(crate) fn reread(&mut self, bend: &impl Bend) {
        self.last_area = bend.area(self.last_x);
    }

    /// One sample through `bend`, averaged.
    #[inline]
    pub(crate) fn tick(&mut self, bend: &impl Bend, x: f64) -> f64 {
        let area = bend.area(x);
        let dx = x - self.last_x;
        let y = if dx.abs() > STEP_FLOOR {
            (area - self.last_area) / dx
        } else {
            bend.value(0.5 * (x + self.last_x))
        };
        self.last_x = x;
        self.last_area = area;
        y
    }
}

/// The soft clip `s(u) = u / √(1 + u²)` — smooth, odd and saturating at ±1 —
/// with first-order antiderivative anti-aliasing: each output is the clip's
/// mean between the last input and this one, `(F(u) − F(u₋₁)) / (u − u₋₁)`
/// with `F(u) = √(1 + u²)`. The difference of square roots folds into
/// `(u + u₋₁) / (√(1 + u²) + √(1 + u₋₁²))`, so there is no division by a
/// vanishing step and no branch: exact for equal inputs too. The mean's
/// one-sample window has its nulls at the oversampled rate's multiples, just
/// where the harmonics that would fold back into the audible band sit.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Shaper {
    u: f64,
    root: f64,
}

/// ⛔ **What a [`Shaper`]'s mean does to `hz` at a whisper**, at `rate`, dB
/// (TASK-387). ▶ Under a small signal the clip is a straight line, and the
/// mean of a straight line between the last input and this one is the two
/// averaged: `(1 + z⁻¹) / 2`, `|cos(ω/2)|` — a hair under nothing in the band
/// at eight times the host's rate.
pub(crate) fn mean_db(rate: f64, hz: f64) -> f64 {
    20.0 * (PI * hz / rate).cos().abs().log10()
}

impl Shaper {
    /// A shaper whose last input was `u`.
    pub(crate) fn at(u: f64) -> Self {
        Self {
            u,
            root: (1.0 + u * u).sqrt(),
        }
    }

    #[inline]
    pub(crate) fn tick(&mut self, u: f64) -> f64 {
        let root = (1.0 + u * u).sqrt();
        let y = (u + self.u) / (root + self.root);
        self.u = u;
        self.root = root;
        y
    }
}
