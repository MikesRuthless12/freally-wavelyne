//! ⛔⛔ **The zero-delay-feedback solver every circuit model is built on** — the transistor
//! ladder, the diode cascade, the Sallen-Key pair and the saturating state-variable filter are
//! each one [`Topology`] of it.
//!
//! ▶ **What it is.** A circuit filter is a few integrators (capacitors) wired to each other, fed
//! by an input that the output is fed back into, through something that saturates. Normalised to
//! its cutoff it is
//!
//! ```text
//!   v̇ = A·v + b·u          (N integrators)
//!   u = (1 + k·c)·x − k·F(f·v)   or   u = F((1 + k·c)·x − k·f·v)
//!   y = d·u + cᵀ·v          (any mix of the taps: the pole mixing)
//! ```
//!
//! with `k` the resonance and `c` a bass compensation. Each integrator is trapezoidal (TPT), so a
//! sample solves `(I − g·A)·v = s + g·b·u` with `s` the integrators' states (a published book on *the art
//! of VA Filter Design*, 2012, ch. 3 and 5). The matrix `(I − g·A)⁻¹` is inverted **once a
//! segment** (≤ 32 samples); the instantaneous feedback is then solved exactly for its linear part
//! and the saturator applied to that estimate — the published "one step" ZDF solution, which
//! keeps the delay-free loop (so the resonance sits on the cutoff at every rate) and costs one
//! matrix-vector product a sample.
//!
//! ⛔ **Its response is exact for small signals**: [`Topology::response`] evaluates the same
//! network's transfer function at `s = j·tan(πf/rate)/g`, which is precisely what the trapezoidal
//! integrators realise. The saturator is unit slope at zero, so a quiet signal measures as the
//! response says, and a loud one or a self-oscillating loop is held by it.
//!
//! ⚠ **Stability**: every topology here is stable with its loop open (its `A` alone), and the
//! saturated feedback is bounded, so whatever the resonance the states stay bounded.

// ⚠ Matrix algebra reads clearest indexed, row by column.
#![allow(clippy::needless_range_loop)]

use super::math::{Curve, Cx};

/// The most integrators a topology has.
pub const MAX: usize = 5;

/// Where the saturator sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// On the fed-back signal alone: `u = gain·x − k·F(φ)`.
    Feedback,
    /// On the whole sum into the first integrator: `u = F(gain·x − k·φ)`.
    Sum,
}

/// ⛔ **One circuit, normalised to its cutoff.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Topology {
    /// How many integrators.
    pub n: usize,
    /// The integrators' couplings.
    pub a: [[f64; MAX]; MAX],
    /// Where `u` enters.
    pub b: [f64; MAX],
    /// The fed-back mix `φ = f·v`.
    pub f: [f64; MAX],
    /// The saturator.
    pub curve: Curve,
    /// Where it sits.
    pub place: Place,
    /// ⛔ Its frequency scale: `g = tan(πf/rate)·scale`, chosen so the loop's −180° falls on the
    /// cutoff (1 for a ladder; a diode cascade's own).
    pub scale: f64,
}

/// One output: `y = d·u + c·v`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tap {
    /// The share of `u`.
    pub d: f64,
    /// The share of each integrator.
    pub c: [f64; MAX],
}

impl Tap {
    /// Integrator `i` alone.
    #[must_use]
    pub const fn integrator(i: usize) -> Self {
        let mut c = [0.0; MAX];
        c[i] = 1.0;
        Self { d: 0.0, c }
    }

    /// `d·u + c·v`, `c` given for the first integrators.
    #[must_use]
    pub const fn mix(d: f64, first: [f64; 4]) -> Self {
        Self {
            d,
            c: [first[0], first[1], first[2], first[3], 0.0],
        }
    }
}

/// ⛔ **One channel's coefficients for one segment.**
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Solved {
    /// `(I − g·A)⁻¹`.
    m: [[f64; MAX]; MAX],
    /// `g·M·b`.
    mb: [f64; MAX],
    /// `f·M`.
    fm: [f64; MAX],
    /// `1 / (1 + k·f·M·g·b)`: the instantaneous loop solved.
    loop_inverse: f64,
    /// `f·M·g·b`.
    gf: f64,
    /// The resonance.
    k: f64,
    /// The input's gain, `1 + k·c`.
    gain: f64,
    /// The saturator's hardness.
    h: f64,
    /// Steps, for a crushing saturator.
    steps: f64,
    /// How many integrators.
    n: usize,
    /// The saturator.
    curve: Option<Curve>,
    /// Where.
    place: Option<Place>,
}

impl Topology {
    /// ⛔ The coefficients at gain `g` (already scaled), resonance `k`, bass compensation `comp`
    /// and saturator hardness `h`. Off the per-sample path: once a segment.
    #[must_use]
    pub fn solve(&self, g: f64, k: f64, comp: f64, h: f64, steps: f64) -> Solved {
        let n = self.n.min(MAX);
        // I − g·A, then its inverse by Gauss–Jordan with partial pivoting.
        let mut left = [[0.0; MAX]; MAX];
        let mut m = [[0.0; MAX]; MAX];
        for i in 0..n {
            for j in 0..n {
                left[i][j] = if i == j { 1.0 } else { 0.0 } - g * self.a[i][j];
            }
            m[i][i] = 1.0;
        }
        for col in 0..n {
            let mut pivot = col;
            for row in col + 1..n {
                if left[row][col].abs() > left[pivot][col].abs() {
                    pivot = row;
                }
            }
            left.swap(col, pivot);
            m.swap(col, pivot);
            let p = left[col][col];
            let p = if p.abs() < 1e-300 { 1e-300 } else { p };
            for j in 0..n {
                left[col][j] /= p;
                m[col][j] /= p;
            }
            for row in 0..n {
                if row != col {
                    let factor = left[row][col];
                    if factor != 0.0 {
                        for j in 0..n {
                            left[row][j] -= factor * left[col][j];
                            m[row][j] -= factor * m[col][j];
                        }
                    }
                }
            }
        }
        let mut mb = [0.0; MAX];
        let mut fm = [0.0; MAX];
        for i in 0..n {
            for j in 0..n {
                mb[i] += m[i][j] * self.b[j] * g;
                fm[j] += self.f[i] * m[i][j];
            }
        }
        let gf: f64 = (0..n).map(|i| self.f[i] * mb[i]).sum();
        let den = 1.0 + k * gf;
        let den = if den.abs() < 1e-9 { 1e-9 } else { den };
        Solved {
            m,
            mb,
            fm,
            loop_inverse: 1.0 / den,
            gf,
            k,
            gain: 1.0 + k * comp,
            h: h.max(1e-6),
            steps,
            n,
            curve: Some(self.curve),
            place: Some(self.place),
        }
    }

    /// ⛔ **The small-signal response** at normalised frequency `w` (`s = j·w`), resonance `k`,
    /// compensation `comp`, through `tap`.
    #[must_use]
    pub fn response(&self, w: f64, k: f64, comp: f64, tap: &Tap) -> Cx {
        let n = self.n.min(MAX);
        // (s·I − A)·P = b, solved by complex Gaussian elimination.
        let mut a = [[Cx::default(); MAX]; MAX];
        let mut p = [Cx::default(); MAX];
        for i in 0..n {
            for j in 0..n {
                a[i][j] = Cx::real(-self.a[i][j]);
            }
            a[i][i] = a[i][i] + Cx::new(0.0, w);
            p[i] = Cx::real(self.b[i]);
        }
        for col in 0..n {
            let mut pivot = col;
            for row in col + 1..n {
                if a[row][col].abs() > a[pivot][col].abs() {
                    pivot = row;
                }
            }
            a.swap(col, pivot);
            p.swap(col, pivot);
            let inv = a[col][col].recip();
            for j in 0..n {
                a[col][j] = a[col][j] * inv;
            }
            p[col] = p[col] * inv;
            for row in 0..n {
                if row != col {
                    let factor = a[row][col];
                    for j in 0..n {
                        a[row][j] = a[row][j] - factor * a[col][j];
                    }
                    p[row] = p[row] - factor * p[col];
                }
            }
        }
        let mut loop_gain = Cx::default();
        let mut out = Cx::real(tap.d);
        for i in 0..n {
            loop_gain = loop_gain + p[i].scale(self.f[i]);
            out = out + p[i].scale(tap.c[i]);
        }
        let u = Cx::real(1.0 + k * comp) / (Cx::real(1.0) + loop_gain.scale(k));
        out * u
    }

    /// ⛔ **Where its loop turns through −180°** (`w`) and the resonance that just sustains there
    /// (`k`), by bisection on the open loop's phase. For a diode cascade, whose resonance does
    /// not sit at `w = 1`; its [`Topology::scale`] is `1 / w`.
    #[must_use]
    pub fn crossing(&self) -> (f64, f64) {
        let open = |w: f64| {
            let mut copy = *self;
            copy.scale = 1.0;
            // The loop gain alone: φ for u = 1, with k = 0.
            copy.response(w, 0.0, 0.0, &Tap { d: 0.0, c: self.f })
        };
        // The phase falls from 0 at DC; find where its imaginary part crosses zero with a
        // negative real part.
        let (mut lo, mut hi) = (1e-3, 1e3);
        // Walk up until the real part turns negative and the imaginary part changes sign.
        let mut w = lo;
        let mut last = open(w);
        while w < hi {
            let next_w = w * 1.05;
            let next = open(next_w);
            if last.im.signum() != next.im.signum() && next.re < 0.0 {
                lo = w;
                hi = next_w;
                break;
            }
            last = next;
            w = next_w;
        }
        for _ in 0..80 {
            let mid = (lo * hi).sqrt();
            let value = open(mid);
            if value.im.signum() == open(lo).im.signum() {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let w = (lo * hi).sqrt();
        (w, 1.0 / open(w).abs())
    }
}

impl Solved {
    /// ⛔ **One sample through**, the states `s` updated. Returns `(u, v)`.
    #[inline]
    pub fn step(&self, s: &mut [f64; MAX], x: f64) -> (f64, [f64; MAX]) {
        let n = self.n;
        let mut phi_s = 0.0;
        for i in 0..n {
            phi_s += self.fm[i] * s[i];
        }
        let input = self.gain * x;
        // The loop's linear solution, then the saturator on that estimate.
        let phi = (phi_s + self.gf * input) * self.loop_inverse;
        let curve = self.curve.unwrap_or(Curve::Soft);
        let u = match self.place.unwrap_or(Place::Feedback) {
            Place::Feedback => input - self.k * curve.apply(phi, self.h, self.steps),
            Place::Sum => curve.apply(input - self.k * phi, self.h, self.steps),
        };
        let mut v = [0.0; MAX];
        for i in 0..n {
            let mut acc = self.mb[i] * u;
            for j in 0..n {
                acc += self.m[i][j] * s[j];
            }
            v[i] = acc;
        }
        for i in 0..n {
            s[i] = 2.0 * v[i] - s[i];
        }
        (u, v)
    }
}

/// `d·u + c·v`.
#[inline]
#[must_use]
pub fn read(tap: &Tap, u: f64, v: &[f64; MAX], n: usize) -> f64 {
    let mut y = tap.d * u;
    for i in 0..n {
        y += tap.c[i] * v[i];
    }
    y
}
