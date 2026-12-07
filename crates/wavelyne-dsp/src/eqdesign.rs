//! ⛔⛔ **`Wavelyne EQ`'s filter design** — every band shape at every slope, as an analogue
//! prototype, and the two ways it is made digital (TASK-621).
//!
//! ## The shapes
//!
//! Ten, in the order the band's Shape control lists them ([`Shape`]): low cut, low shelf, bell,
//! high shelf, high cut, notch, band pass, tilt shelf, flat tilt and all pass. Every one is built
//! from two published prototypes and the classic frequency transformations:
//!
//! - **Butterworth** poles (the cuts, the all pass, and the band pass and notch through the
//!   band-pass and band-stop transformations);
//! - **Maximally flat shelves** (a published paper on parametric higher-order shelving filters,
//!   EUSIPCO 2006): the zeros on a circle of radius `G^(1/2N)` and the poles on one of
//!   `G^(-1/2N)`, both at the Butterworth angles, so a shelf of any order reaches exactly half its
//!   gain (in dB) at its corner — the low and high shelves, the tilt shelf, and the bell as that
//!   shelf moved to band pass (Orfanidis, *High-order digital parametric equalizer design*, JAES
//!   2005);
//! - **Chebyshev type I** for the brickwall cuts: sixteenth order, 0.05 dB of pass-band ripple.
//!
//! ## ⛔ The slope is the filter's order, and 12 dB/oct is the cookbook
//!
//! A band's Slope is six times its order: a cut of 24 dB/oct is a fourth-order Butterworth, a shelf
//! of 12 dB/oct a second-order one. ⛔⛔ **At 12 dB/oct every shape is the RBJ cookbook's section,
//! exactly** — the low and high shelves, the bell, the cuts and the notch — which is what every
//! `Wavelyne EQ` before this phase ran, so an old project draws and plays the curve it always did
//! (`the_cookbook_is_the_twelve_db_case`). A cut's slope is continuous: the whole orders are
//! Butterworth and the fraction left over is a run of first-order sections, a pole and a zero in
//! every two octaves, that adds that fraction of 6 dB/oct below the corner (after Oustaloup's
//! recursive approximation of a fractional order). The other shapes take the nearest whole order.
//!
//! ## ⛔ The two ways to digital — and ⛔ D2
//!
//! - [`Discretise::Classic`] — the bilinear transform, pre-warped at the band's frequency: the
//!   cookbook's own construction, and zero latency.
//! - [`Discretise::Matched`] — **matched second-order sections** (Vicanek, *Matched Second Order
//!   Digital Filters*, 2016): each section's poles mapped exactly by `z = e^(sT)`, so its phase
//!   follows the analogue prototype, and its zeros solved so its magnitude meets the prototype's at
//!   DC, at the section's own frequency and at Nyquist — so a bell near the top of the band keeps
//!   its width instead of being squeezed toward Nyquist. Zero latency too. A section that sits
//!   below about 380 Hz at 48 kHz (where the bilinear warp is under a part in five thousand) or too
//!   near Nyquist to map is made the classic way.
//!
//! ⛔⛔ **D2 (the M12–M14 patents check (its design-arounds in the roadmap's TASK-620; the write-up is in `freally-private-docs`)): every section is designed
//! from its own band's prototype, pole for pole.** Nothing here fits a target curve with weighted
//! basis functions, and no response is a sum of fixed basis functions recomputed as a target moves.
//! `the_matched_poles_are_the_prototypes_mapped` pins it.

use crate::complex::Complex;
use core::f64::consts::{FRAC_1_SQRT_2, PI, TAU};

/// The most second-order sections one band can need: a band pass at 96 dB/oct (sixteen).
pub const MAX_SECTIONS: usize = 16;

/// The band shapes, in the order the Shape control lists them. ⛔ The first six are the six every
/// `Wavelyne EQ` band always had, at the indices they always had.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Cuts below the frequency.
    LowCut,
    /// Lifts or cuts below the frequency.
    LowShelf,
    /// Lifts or cuts around the frequency.
    Bell,
    /// Lifts or cuts above the frequency.
    HighShelf,
    /// Cuts above the frequency.
    HighCut,
    /// Takes the frequency out.
    Notch,
    /// Keeps only the band around the frequency.
    BandPass,
    /// Tilts the spectrum about the frequency: half the gain below it cut, half above it lifted.
    TiltShelf,
    /// A constant tilt across 20 Hz–20 kHz about the frequency, flat past both ends.
    FlatTilt,
    /// Turns the phase about the frequency and leaves every level alone.
    AllPass,
}

/// How many shapes there are.
pub const SHAPES: usize = 10;

impl Shape {
    /// The shape at `index` of the Shape control's list. ⚠ One past the end is a bell.
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::LowCut,
            1 => Self::LowShelf,
            3 => Self::HighShelf,
            4 => Self::HighCut,
            5 => Self::Notch,
            6 => Self::BandPass,
            7 => Self::TiltShelf,
            8 => Self::FlatTilt,
            9 => Self::AllPass,
            _ => Self::Bell,
        }
    }

    /// Whether the band's Gain is its own: the bell, the shelves and the tilts.
    #[must_use]
    pub const fn has_gain(self) -> bool {
        matches!(
            self,
            Self::LowShelf | Self::Bell | Self::HighShelf | Self::TiltShelf | Self::FlatTilt
        )
    }

    /// Whether a band of this shape can be dynamic: the shapes with a gain to move.
    #[must_use]
    pub const fn takes_dynamics(self) -> bool {
        self.has_gain()
    }

    /// The gentlest slope the shape takes, dB/oct: 0 on the cuts and the band pass (flat), 12 on
    /// the bell and the notch (a second-order section), 6 elsewhere (first order).
    #[must_use]
    pub const fn slope_floor(self) -> f64 {
        match self {
            Self::LowCut | Self::HighCut | Self::BandPass => 0.0,
            Self::Bell | Self::Notch => 12.0,
            _ => 6.0,
        }
    }

    /// Whether the shape is a cut, which alone takes a fractional slope and the brickwall.
    #[must_use]
    pub const fn is_cut(self) -> bool {
        matches!(self, Self::LowCut | Self::HighCut)
    }
}

/// How an analogue prototype is made digital.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Discretise {
    /// The bilinear transform pre-warped at the band's frequency — the cookbook's.
    Classic,
    /// Matched sections: poles by `z = e^(sT)`, zeros by magnitude at three frequencies.
    Matched,
}

/// ⛔ **One band as the design reads it** — every value already final (the device has applied
/// its gain scale, its Q behaviour and any dynamic movement).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandShape {
    /// What it is.
    pub shape: Shape,
    /// Its centre or corner, Hz.
    pub freq_hz: f64,
    /// Its gain, dB (the shapes that have one).
    pub gain_db: f64,
    /// Its Q: a bell's, notch's or band pass's width, a cut's or shelf's resonance.
    pub q: f64,
    /// Its slope, dB/oct (its order × 6).
    pub slope: f64,
    /// A cut at the brickwall instead of its slope.
    pub brickwall: bool,
}

/// One digital section, `a0 = 1`. ⚠ A first-order section has `b2 = a2 = 0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    /// Input now.
    pub b0: f64,
    /// Input one sample ago.
    pub b1: f64,
    /// Input two samples ago.
    pub b2: f64,
    /// Output one sample ago (subtracted).
    pub a1: f64,
    /// Output two samples ago (subtracted).
    pub a2: f64,
}

impl Section {
    /// Passes everything unchanged.
    pub const IDENTITY: Self = Self {
        b0: 1.0,
        b1: 0.0,
        b2: 0.0,
        a1: 0.0,
        a2: 0.0,
    };

    /// Its response at `w` radians a sample.
    #[must_use]
    pub fn response(&self, w: f64) -> Complex {
        let z1 = Complex::from_angle(-w);
        let z2 = Complex::from_angle(-2.0 * w);
        let numerator = Complex::new(self.b0, 0.0) + z1 * self.b1 + z2 * self.b2;
        let denominator = Complex::ONE + z1 * self.a1 + z2 * self.a2;
        numerator / denominator
    }

    /// Its power `|H|²` at a frequency given by its [`phi_at`] — see [`Power`].
    #[must_use]
    pub fn power(&self, phi: [f64; 3]) -> f64 {
        self.power_terms().at(phi)
    }

    /// The section as [`Power`] terms, for a reader that asks at many frequencies.
    #[must_use]
    pub fn power_terms(&self) -> Power {
        let terms = |c0: f64, c1: f64, c2: f64| {
            [
                (c0 + c1 + c2) * (c0 + c1 + c2),
                (c0 - c1 + c2) * (c0 - c1 + c2),
                -4.0 * c0 * c2,
            ]
        };
        Power {
            top: terms(self.b0, self.b1, self.b2),
            bottom: terms(1.0, self.a1, self.a2),
        }
    }

    /// Whether every coefficient is a number.
    fn finite(&self) -> bool {
        [self.b0, self.b1, self.b2, self.a1, self.a2]
            .iter()
            .all(|value| value.is_finite())
    }
}

/// ⛔ **A section's power response in Vicanek's form**: `|H|² = (B0·φ0 + B1·φ1 + B2·φ2) /
/// (A0·φ0 + A1·φ1 + A2·φ2)` with `φ1 = sin²(w/2)`, `φ0 = 1 − φ1`, `φ2 = 4·φ0·φ1` — six
/// multiply-adds and a divide, what a linear-phase frame reads at every bin.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Power {
    /// `B0, B1, B2`.
    pub top: [f64; 3],
    /// `A0, A1, A2`.
    pub bottom: [f64; 3],
}

impl Power {
    /// `|H|²` at `phi` ([`phi_at`]).
    #[must_use]
    pub fn at(&self, phi: [f64; 3]) -> f64 {
        let top = self.top[0].mul_add(phi[0], self.top[1].mul_add(phi[1], self.top[2] * phi[2]));
        let bottom = self.bottom[0].mul_add(
            phi[0],
            self.bottom[1].mul_add(phi[1], self.bottom[2] * phi[2]),
        );
        if bottom > 0.0 {
            (top / bottom).max(0.0)
        } else {
            0.0
        }
    }
}

/// `[φ0, φ1, φ2]` at `w` radians a sample — see [`Power`].
#[must_use]
pub fn phi_at(w: f64) -> [f64; 3] {
    let half = (0.5 * w).sin();
    let phi1 = half * half;
    let phi0 = 1.0 - phi1;
    [phi0, phi1, 4.0 * phi0 * phi1]
}

/// ⛔ **A band's sections, digital** — what one band runs and what its curve is read from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sections {
    /// The sections, the first `count` in use.
    pub list: [Section; MAX_SECTIONS],
    /// How many.
    pub count: usize,
}

impl Default for Sections {
    fn default() -> Self {
        Self::NONE
    }
}

impl Sections {
    /// None: the identity.
    pub const NONE: Self = Self {
        list: [Section::IDENTITY; MAX_SECTIONS],
        count: 0,
    };

    /// The ones in use.
    #[must_use]
    pub fn as_slice(&self) -> &[Section] {
        &self.list[..self.count]
    }

    /// The response at `freq_hz`, complex, at `sample_rate`.
    #[must_use]
    pub fn response(&self, freq_hz: f64, sample_rate: f64) -> Complex {
        let w = TAU * freq_hz / sample_rate.max(1.0);
        self.as_slice()
            .iter()
            .fold(Complex::ONE, |total, section| total * section.response(w))
    }

    /// The magnitude at `freq_hz`, dB.
    #[must_use]
    pub fn db_at(&self, freq_hz: f64, sample_rate: f64) -> f64 {
        let w = TAU * freq_hz / sample_rate.max(1.0);
        power_db(self.power(phi_at(w)))
    }

    /// The power `|H|²` at a frequency given by its [`phi_at`].
    #[must_use]
    pub fn power(&self, phi: [f64; 3]) -> f64 {
        self.as_slice()
            .iter()
            .fold(1.0, |total, section| total * section.power(phi))
    }

    fn push(&mut self, section: Section) {
        if self.count < MAX_SECTIONS {
            self.list[self.count] = section;
            self.count += 1;
        }
    }

    /// Every coefficient a number. ⚠ A design that is not is the identity instead, never a NaN
    /// in a filter's state.
    fn sane(self) -> Self {
        if self.as_slice().iter().all(Section::finite) {
            self
        } else {
            Self::NONE
        }
    }
}

/// A power ratio in dB, floored at −300.
#[must_use]
pub fn power_db(power: f64) -> f64 {
    10.0 * power.max(1e-30).log10()
}

// ── The analogue side ─────────────────────────────────────────────────────────────────────────

/// One analogue section in `s` normalised to the band's frequency: `(n0 + n1·s + n2·s²) /
/// (d0 + d1·s + d2·s²)`, or first order when `n2 = d2 = 0`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Analog {
    n: [f64; 3],
    d: [f64; 3],
    /// An all-pass section: made digital with its zeros mirrored, never matched by magnitude.
    all_pass: bool,
}

impl Analog {
    const fn new(n: [f64; 3], d: [f64; 3]) -> Self {
        Self {
            n,
            d,
            all_pass: false,
        }
    }

    const fn first(n0: f64, n1: f64, d0: f64, d1: f64) -> Self {
        Self::new([n0, n1, 0.0], [d0, d1, 0.0])
    }

    fn is_first(&self) -> bool {
        self.n[2] == 0.0 && self.d[2] == 0.0
    }

    /// `s → 1/s`: a low-pass prototype made high-pass.
    fn reversed(self) -> Self {
        if self.is_first() {
            Self {
                n: [self.n[1], self.n[0], 0.0],
                d: [self.d[1], self.d[0], 0.0],
                ..self
            }
        } else {
            Self {
                n: [self.n[2], self.n[1], self.n[0]],
                d: [self.d[2], self.d[1], self.d[0]],
                ..self
            }
        }
    }

    /// Its power at normalised `s = j·x`.
    fn power_at(&self, x: f64) -> f64 {
        let poly = |c: [f64; 3]| {
            let re = c[0] - c[2] * x * x;
            let im = c[1] * x;
            re.mul_add(re, im * im)
        };
        let bottom = poly(self.d);
        if bottom > 0.0 {
            poly(self.n) / bottom
        } else {
            0.0
        }
    }
}

/// A band's analogue sections and a constant gain.
#[derive(Clone, Copy, Debug)]
struct Prototype {
    list: [Analog; MAX_SECTIONS],
    count: usize,
    gain: f64,
}

impl Prototype {
    const fn new() -> Self {
        Self {
            list: [Analog::new([1.0, 0.0, 0.0], [1.0, 0.0, 0.0]); MAX_SECTIONS],
            count: 0,
            gain: 1.0,
        }
    }

    fn push(&mut self, section: Analog) {
        if self.count < MAX_SECTIONS {
            self.list[self.count] = section;
            self.count += 1;
        }
    }

    fn as_slice(&self) -> &[Analog] {
        &self.list[..self.count]
    }

    fn reversed(mut self) -> Self {
        for section in &mut self.list[..self.count] {
            *section = section.reversed();
        }
        self
    }

    /// Its magnitude at normalised `x`, linear.
    fn magnitude_at(&self, x: f64) -> f64 {
        self.as_slice()
            .iter()
            .fold(1.0, |total, section| total * section.power_at(x))
            .sqrt()
            * self.gain.abs()
    }

    /// ⚠ Two first-order sections in a row are made one second-order section, so a fraction's
    /// or a flat tilt's run of them costs half.
    fn merge_firsts(mut self) -> Self {
        let mut out = Self::new();
        out.gain = self.gain;
        let mut waiting: Option<Analog> = None;
        for section in &mut self.list[..self.count] {
            if section.is_first() && !section.all_pass {
                match waiting.take() {
                    Some(first) => out.push(Analog::new(
                        product(first.n, section.n),
                        product(first.d, section.d),
                    )),
                    None => waiting = Some(*section),
                }
            } else {
                out.push(*section);
            }
        }
        if let Some(first) = waiting {
            out.push(first);
        }
        out
    }
}

/// Two first-order polynomials multiplied.
fn product(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] * b[0], a[0] * b[1] + a[1] * b[0], a[1] * b[1]]
}

/// `(s − r)(s − r̄)`, as `[c0, c1, c2]`.
fn quad(root: Complex) -> [f64; 3] {
    [root.norm_sqr(), -2.0 * root.re, 1.0]
}

/// The principal square root.
fn csqrt(z: Complex) -> Complex {
    let radius = z.abs().sqrt();
    let angle = 0.5 * z.arg();
    Complex::new(radius * angle.cos(), radius * angle.sin())
}

/// The two roots of `s² − b·s + 1 = 0`.
fn unit_roots(b: Complex) -> (Complex, Complex) {
    let discriminant = b * b - Complex::new(4.0, 0.0);
    let root = csqrt(discriminant);
    ((b + root) * 0.5, (b - root) * 0.5)
}

/// The Butterworth pole pairs of order `order`: each pair's angle cosine (its section is
/// `s² + 2·cos·s + 1`, Q `1/(2·cos)`), lowest Q first, and whether there is a real pole too.
fn butterworth(order: usize) -> ([f64; MAX_SECTIONS], usize, bool) {
    let mut cosines = [0.0; MAX_SECTIONS];
    let pairs = (order / 2).min(MAX_SECTIONS);
    for (k, slot) in cosines.iter_mut().enumerate().take(pairs) {
        // ⛔ A pole pair's angle from the negative real axis is π/2 − (2j+1)π/2N, so the cosine
        // that damps it is sin((2j+1)π/2N): third order's pair is s² + s + 1 (Q 1), fourth's
        // Q 0.541 and 1.307. ⚠ Taken from the last j down, so k = 0 is the LOWEST Q and the last
        // pair the highest — the one a Q above √½ narrows. (The first version took the cosine of
        // (2j+1)π/2N, right at every even order and wrong at every odd one — found by the
        // closed-form test's odd bell.)
        #[allow(clippy::cast_precision_loss)]
        let angle = (2 * (pairs - 1 - k) + 1) as f64 * PI / (2.0 * order as f64);
        *slot = angle.sin();
    }
    (cosines, pairs, order % 2 == 1)
}

/// The Butterworth pole pairs as poles in the left half plane (unit radius), with whether there
/// is a real one at −1.
fn butterworth_poles(order: usize) -> ([Complex; MAX_SECTIONS], usize, bool) {
    let (cosines, pairs, odd) = butterworth(order);
    let mut poles = [Complex::ZERO; MAX_SECTIONS];
    for (pole, cos) in poles.iter_mut().zip(&cosines).take(pairs) {
        *pole = Complex::new(-cos, (1.0 - cos * cos).max(0.0).sqrt());
    }
    (poles, pairs, odd)
}

/// How a Q above √½ narrows the highest-Q pair: Q × `q / √½`. ⚠ At order two this IS the
/// band's Q, which is the cookbook.
fn resonance(q: f64) -> f64 {
    q.max(0.01) / FRAC_1_SQRT_2
}

/// Round a slope to a whole order (`per` dB/oct an order), held to `[least, most]`.
fn order_of(slope: f64, per: f64, least: usize, most: usize) -> usize {
    let order = if slope.is_finite() {
        (slope / per).round().max(0.0)
    } else {
        0.0
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let order = order as usize;
    order.clamp(least, most)
}

/// ⛔ The Butterworth low pass of `order` with its last pair's Q scaled by `resonance`.
fn low_pass(order: usize, resonance: f64, out: &mut Prototype) {
    let (cosines, pairs, odd) = butterworth(order);
    for (k, cos) in cosines.iter().enumerate().take(pairs) {
        let mut q = 0.5 / cos.max(1e-12);
        if k + 1 == pairs {
            q *= resonance;
        }
        out.push(Analog::new([1.0, 0.0, 0.0], [1.0, 1.0 / q, 1.0]));
    }
    if odd {
        out.push(Analog::first(1.0, 0.0, 1.0, 1.0));
    }
}

/// ⛔ A fraction of an order on a low pass: a first-order pole and zero in every two octaves from
/// the corner up, ten octaves in all, each pair lowering the response by `4^-fraction` — a slope of
/// `6·fraction` dB/oct on average above the corner (Oustaloup's recursive placement).
fn fraction(fraction: f64, out: &mut Prototype) {
    const STEP: f64 = 4.0;
    const PAIRS: i32 = 5;
    let centre = (1.0 - fraction) * 0.5;
    for k in 0..PAIRS {
        let pole = STEP.powf(f64::from(k) + centre);
        let zero = pole * STEP.powf(fraction);
        // (s/zero + 1)/(s/pole + 1): one at DC, pole/zero far above.
        out.push(Analog::first(1.0, 1.0 / zero, 1.0, 1.0 / pole));
    }
}

/// ⛔ The brickwall low pass: a sixteenth-order Chebyshev type I, 0.05 dB of ripple, its pass band
/// ending at the corner.
fn brickwall(out: &mut Prototype) {
    const ORDER: usize = 16;
    const RIPPLE_DB: f64 = 0.05;
    let epsilon = (10f64.powf(RIPPLE_DB / 10.0) - 1.0).sqrt();
    #[allow(clippy::cast_precision_loss)]
    let a = (1.0 / epsilon).asinh() / ORDER as f64;
    for k in 0..ORDER / 2 {
        #[allow(clippy::cast_precision_loss)]
        let theta = (2 * k + 1) as f64 * PI / (2.0 * ORDER as f64);
        let pole = Complex::new(-a.sinh() * theta.sin(), a.cosh() * theta.cos());
        let d = quad(pole);
        out.push(Analog::new([d[0], 0.0, 0.0], d));
    }
    // ⚠ An even order sits at the bottom of its ripple at DC: the peak is held at 0 dB.
    out.gain = 1.0 / (1.0 + epsilon * epsilon).sqrt();
}

/// ⛔ The maximally flat low shelf of `order` (the published higher-order design): `gain` at DC, 1 far above, exactly
/// half of it in dB at the corner, its last pair's Q scaled by `resonance`.
fn low_shelf(order: usize, gain: f64, resonance: f64, out: &mut Prototype) {
    #[allow(clippy::cast_precision_loss)]
    let n = order.max(1) as f64;
    let zero = gain.powf(0.5 / n);
    let pole = gain.powf(-0.5 / n);
    let (cosines, pairs, odd) = butterworth(order.max(1));
    for (k, cos) in cosines.iter().enumerate().take(pairs) {
        let mut q = 0.5 / cos.max(1e-12);
        if k + 1 == pairs {
            q *= resonance;
        }
        out.push(Analog::new(
            [zero * zero, zero / q, 1.0],
            [pole * pole, pole / q, 1.0],
        ));
    }
    if odd {
        out.push(Analog::first(zero, 1.0, pole, 1.0));
    }
}

/// ⛔ The bell of order `2·half`: the Butterworth low shelf of order `half` moved to band pass
/// about 1 with bandwidth `1/q` (Orfanidis). ⚠ At `half = 1` this is the cookbook's peaking EQ.
fn bell(half: usize, gain: f64, q: f64, out: &mut Prototype) {
    let width = 1.0 / q.max(0.01);
    #[allow(clippy::cast_precision_loss)]
    let n = half.max(1) as f64;
    let zero_radius = gain.powf(0.5 / n);
    let pole_radius = gain.powf(-0.5 / n);
    let (poles, pairs, odd) = butterworth_poles(half.max(1));
    for direction in poles.iter().take(pairs) {
        let (z1, z2) = unit_roots(*direction * (zero_radius * width));
        let (p1, p2) = unit_roots(*direction * (pole_radius * width));
        out.push(Analog::new(quad(z1), quad(p1)));
        out.push(Analog::new(quad(z2), quad(p2)));
    }
    if odd {
        // A real root r = −radius: s² − r·B·s + 1, which needs no factoring.
        out.push(Analog::new(
            [1.0, zero_radius * width, 1.0],
            [1.0, pole_radius * width, 1.0],
        ));
    }
}

/// ⛔ The notch of order `2·half`: the Butterworth low pass of order `half` moved to band stop.
/// ⚠ At `half = 1` this is the cookbook's notch.
fn notch(half: usize, q: f64, out: &mut Prototype) {
    let width = 1.0 / q.max(0.01);
    let (poles, pairs, odd) = butterworth_poles(half.max(1));
    for pole in poles.iter().take(pairs) {
        // s² − (B/p)·s + 1 for p and its conjugate.
        let (p1, p2) = unit_roots(Complex::new(width, 0.0) / *pole);
        out.push(Analog::new([1.0, 0.0, 1.0], quad(p1)));
        out.push(Analog::new([1.0, 0.0, 1.0], quad(p2)));
    }
    if odd {
        out.push(Analog::new([1.0, 0.0, 1.0], [1.0, width, 1.0]));
    }
}

/// ⛔ The band pass of order `2·order`: the Butterworth low pass of `order` moved to band pass,
/// 0 dB at the centre. ⚠ At order one this is the cookbook's constant-peak band pass.
fn band_pass(order: usize, q: f64, out: &mut Prototype) {
    let width = 1.0 / q.max(0.01);
    let (poles, pairs, odd) = butterworth_poles(order);
    for pole in poles.iter().take(pairs) {
        let (p1, p2) = unit_roots(*pole * width);
        let top = pole.abs() * width;
        out.push(Analog::new([0.0, top, 0.0], quad(p1)));
        out.push(Analog::new([0.0, top, 0.0], quad(p2)));
    }
    if odd {
        out.push(Analog::new([0.0, width, 0.0], [1.0, width, 1.0]));
    }
}

/// ⛔ The all pass of `order`, its last pair's Q scaled by `resonance`.
fn all_pass(order: usize, resonance: f64, out: &mut Prototype) {
    let (cosines, pairs, odd) = butterworth(order.max(1));
    for (k, cos) in cosines.iter().enumerate().take(pairs) {
        let mut q = 0.5 / cos.max(1e-12);
        if k + 1 == pairs {
            q *= resonance;
        }
        let mut section = Analog::new([1.0, -1.0 / q, 1.0], [1.0, 1.0 / q, 1.0]);
        section.all_pass = true;
        out.push(section);
    }
    if odd {
        let mut section = Analog::first(1.0, -1.0, 1.0, 1.0);
        section.all_pass = true;
        out.push(section);
    }
}

/// The flat tilt's ten corners, Hz: one an octave apart across 20 Hz–20 kHz.
const FLAT_TILT_CORNERS: usize = 10;

/// ⛔ The flat tilt: ten first-order high shelves of a tenth of the gain each, their corners
/// spread evenly (in octaves) across 20 Hz–20 kHz, and the whole held at 0 dB at the frequency.
fn flat_tilt(freq_hz: f64, gain: f64, out: &mut Prototype) {
    #[allow(clippy::cast_precision_loss)]
    let step = gain.powf(1.0 / FLAT_TILT_CORNERS as f64);
    let zero = step.sqrt();
    let pole = 1.0 / zero;
    for k in 0..FLAT_TILT_CORNERS {
        #[allow(clippy::cast_precision_loss)]
        let travel = (k as f64 + 0.5) / FLAT_TILT_CORNERS as f64;
        let corner = 20.0 * 1_000f64.powf(travel) / freq_hz.max(1.0);
        // (zero·s/c + 1)/(pole·s/c + 1): 1 at DC, `step` far above.
        out.push(Analog::first(1.0, zero / corner, 1.0, pole / corner));
    }
    let at_pivot = out.magnitude_at(1.0);
    if at_pivot > 0.0 {
        out.gain = 1.0 / at_pivot;
    }
}

/// ⛔ **A band's analogue prototype**, in `s` normalised to its frequency.
fn prototype(band: &BandShape) -> Prototype {
    let mut out = Prototype::new();
    let gain = 10f64.powf(band.gain_db.clamp(-60.0, 60.0) / 20.0);
    let slope = band.slope.max(band.shape.slope_floor());
    match band.shape {
        Shape::LowCut | Shape::HighCut => {
            if band.brickwall {
                brickwall(&mut out);
            } else {
                let orders = (slope / 6.0).clamp(0.0, 16.0);
                let whole = orders.floor();
                let rest = orders - whole;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let whole = whole as usize;
                // ⛔ The band's Q shapes the corner from second order up; a first-order cut has
                // none to shape — Q is fixed at the gentlest slope.
                low_pass(whole, resonance(band.q), &mut out);
                if rest > 1e-6 && whole < 16 {
                    fraction(rest, &mut out);
                }
            }
            if band.shape == Shape::LowCut {
                out = out.reversed();
            }
        }
        Shape::LowShelf | Shape::HighShelf | Shape::TiltShelf => {
            low_shelf(
                order_of(slope, 6.0, 1, 16),
                gain,
                resonance(band.q),
                &mut out,
            );
            // ⚠ `s → 1/s` turns the low shelf into the high one of the same gain (1 at DC,
            // `gain` far above); the tilt is that high shelf lowered by half its gain, so it is
            // level at its frequency.
            if band.shape != Shape::LowShelf {
                out = out.reversed();
            }
            if band.shape == Shape::TiltShelf {
                out.gain = 1.0 / gain.sqrt();
            }
        }
        Shape::Bell => bell(order_of(slope, 12.0, 1, 8), gain, band.q, &mut out),
        Shape::Notch => notch(order_of(slope, 12.0, 1, 8), band.q, &mut out),
        Shape::BandPass => band_pass(order_of(slope, 6.0, 0, 16), band.q, &mut out),
        Shape::AllPass => all_pass(order_of(slope, 6.0, 1, 16), resonance(band.q), &mut out),
        Shape::FlatTilt => flat_tilt(band.freq_hz, gain, &mut out),
    }
    out.merge_firsts()
}

/// ⛔ **The band's own analogue magnitude** at `freq_hz`, dB — the prototype the digital sections
/// are made from.
#[must_use]
pub fn analog_db(band: &BandShape, freq_hz: f64) -> f64 {
    let proto = prototype(band);
    let magnitude = proto.magnitude_at(freq_hz / band.freq_hz.max(1e-6));
    20.0 * magnitude.max(1e-15).log10()
}

// ── To digital ────────────────────────────────────────────────────────────────────────────────

/// The highest frequency a band is designed at, as a share of the rate (the cookbook's 0.49).
const TOP_SHARE: f64 = 0.49;

/// Below this many radians a sample a section is made the classic way even when matched: the
/// bilinear warp is under a part in five thousand there.
const MATCH_FROM: f64 = 0.05;

/// Above this a section's poles are too near Nyquist to map, and it is made the classic way.
const MATCH_TO: f64 = 0.85 * PI;

/// ⛔⛔ **A band's digital sections** at `sample_rate`, made `how`.
#[must_use]
pub fn design(band: &BandShape, how: Discretise, sample_rate: f64) -> Sections {
    let rate = sample_rate.max(1.0);
    let freq = band.freq_hz.clamp(1.0, rate * TOP_SHARE);
    let mut band = *band;
    band.freq_hz = freq;
    let proto = prototype(&band);
    let mut out = Sections::NONE;
    let warp = 1.0 / (PI * freq / rate).tan();
    let omega = TAU * freq;
    let period = 1.0 / rate;
    for section in proto.as_slice() {
        let digital = match how {
            Discretise::Classic => bilinear(section, warp),
            Discretise::Matched => {
                matched(section, omega, period).unwrap_or_else(|| bilinear(section, warp))
            }
        };
        out.push(digital);
    }
    fold_gain(&mut out, proto.gain);
    out.sane()
}

/// A constant gain folded into the first section, or a section of its own.
fn fold_gain(sections: &mut Sections, gain: f64) {
    if (gain - 1.0).abs() < 1e-15 {
        return;
    }
    if sections.count == 0 {
        sections.push(Section {
            b0: gain,
            ..Section::IDENTITY
        });
    } else {
        let first = &mut sections.list[0];
        first.b0 *= gain;
        first.b1 *= gain;
        first.b2 *= gain;
    }
}

/// ⛔ The bilinear transform of `section`, `s = warp·(1 − z⁻¹)/(1 + z⁻¹)`.
fn bilinear(section: &Analog, warp: f64) -> Section {
    let c = warp;
    if section.is_first() {
        let [n0, n1, _] = section.n;
        let [d0, d1, _] = section.d;
        let a0 = d0 + d1 * c;
        return Section {
            b0: (n0 + n1 * c) / a0,
            b1: (n0 - n1 * c) / a0,
            b2: 0.0,
            a1: (d0 - d1 * c) / a0,
            a2: 0.0,
        };
    }
    let c2 = c * c;
    let [n0, n1, n2] = section.n;
    let [d0, d1, d2] = section.d;
    let a0 = d0 + d1 * c + d2 * c2;
    Section {
        b0: (n0 + n1 * c + n2 * c2) / a0,
        b1: 2.0 * (n0 - n2 * c2) / a0,
        b2: (n0 - n1 * c + n2 * c2) / a0,
        a1: 2.0 * (d0 - d2 * c2) / a0,
        a2: (d0 - d1 * c + d2 * c2) / a0,
    }
}

/// ⛔⛔ **A matched section** (a 2016 note on matched second-order filters): the poles by `z = e^(sT)` (`omega` is the band's
/// frequency in rad/s, the normalisation of `s`), the numerator solved so `|H|²` meets the
/// prototype's at DC, at the section's own frequency and at Nyquist. `None` where it cannot be:
/// a section too low, too near Nyquist, or one whose numerator has no real solution.
fn matched(section: &Analog, omega: f64, period: f64) -> Option<Section> {
    let nyquist = PI / period;
    if section.is_first() {
        let [d0, d1, _] = section.d;
        if d1.abs() < 1e-300 {
            return None;
        }
        let pole = -d0 / d1 * omega;
        let travel = pole.abs() * period;
        if !(MATCH_FROM..MATCH_TO).contains(&travel) || pole >= 0.0 {
            return None;
        }
        let a1 = -(pole * period).exp();
        if section.all_pass {
            return Some(Section {
                b0: a1,
                b1: 1.0,
                b2: 0.0,
                a1,
                a2: 0.0,
            });
        }
        let dc = section.power_at(0.0) * (1.0 + a1) * (1.0 + a1);
        let top = section.power_at(nyquist / omega) * (1.0 - a1) * (1.0 - a1);
        let (root_dc, root_top) = (dc.max(0.0).sqrt(), top.max(0.0).sqrt());
        return Some(Section {
            b0: 0.5 * (root_dc + root_top),
            b1: 0.5 * (root_dc - root_top),
            b2: 0.0,
            a1,
            a2: 0.0,
        });
    }
    let [d0, d1, d2] = section.d;
    if d2.abs() < 1e-300 || d0 <= 0.0 {
        return None;
    }
    let natural = (d0 / d2).sqrt() * omega;
    let travel = natural * period;
    if !(MATCH_FROM..MATCH_TO).contains(&travel) {
        return None;
    }
    let discriminant = d1 * d1 - 4.0 * d2 * d0;
    let (a1, a2) = if discriminant < 0.0 {
        let sigma = -d1 / (2.0 * d2) * omega;
        let damped = (-discriminant).sqrt() / (2.0 * d2) * omega;
        let radius = (sigma * period).exp();
        (-2.0 * radius * (damped * period).cos(), radius * radius)
    } else {
        let root = discriminant.sqrt();
        let p1 = (-d1 + root) / (2.0 * d2) * omega;
        let p2 = (-d1 - root) / (2.0 * d2) * omega;
        if p1 >= 0.0 || p2 >= 0.0 {
            return None;
        }
        (
            -((p1 * period).exp() + (p2 * period).exp()),
            ((p1 + p2) * period).exp(),
        )
    };
    if section.all_pass {
        return Some(Section {
            b0: a2,
            b1: a1,
            b2: 1.0,
            a1,
            a2,
        });
    }
    let denominator = Section {
        b0: 1.0,
        b1: a1,
        b2: a2,
        a1: 0.0,
        a2: 0.0,
    };
    // ⛔ A notch's zeros sit ON the axis (`s² + w²`): mapped there exactly, `z = e^(±jwT)`, and
    // only their level matched (at DC) — so the notch still takes its frequency out entirely,
    // which three magnitudes matched elsewhere would not promise.
    let [n0, n1, n2] = section.n;
    if n1 == 0.0 && n0 > 0.0 && n2 > 0.0 {
        let zero = (n0 / n2).sqrt() * omega * period;
        if zero < PI {
            let ring = 2.0 * (1.0 - zero.cos());
            let dc = (section.power_at(0.0) * denominator.power_terms().top[0]).sqrt();
            let k = dc / ring;
            return Some(Section {
                b0: k,
                b1: -2.0 * zero.cos() * k,
                b2: k,
                a1,
                a2,
            });
        }
    }
    let a_terms = denominator.power_terms().top;
    let at = |w: f64| {
        let phi = phi_at(w);
        a_terms[0] * phi[0] + a_terms[1] * phi[1] + a_terms[2] * phi[2]
    };
    let target = |radians_per_second: f64| section.power_at(radians_per_second / omega);
    let b_dc = target(0.0) * a_terms[0];
    let b_top = target(nyquist) * a_terms[1];
    let w_mid = travel;
    let phi = phi_at(w_mid);
    if phi[2] < 1e-12 {
        return None;
    }
    let b_mid = (target(natural) * at(w_mid) - b_dc * phi[0] - b_top * phi[1]) / phi[2];
    let (root_dc, root_top) = (b_dc.max(0.0).sqrt(), b_top.max(0.0).sqrt());
    let w = 0.5 * (root_dc + root_top);
    let mut inside = w * w + b_mid;
    if inside < 0.0 {
        if inside > -1e-9 * w.max(1e-12) * w.max(1e-12) {
            inside = 0.0;
        } else {
            return None;
        }
    }
    let b0 = 0.5 * (w + inside.sqrt());
    if b0.abs() < 1e-300 {
        return None;
    }
    let b1 = 0.5 * (root_dc - root_top);
    let b2 = -b_mid / (4.0 * b0);
    let made = Section { b0, b1, b2, a1, a2 };
    made.finite().then_some(made)
}

// ── Solo and detector filters ─────────────────────────────────────────────────────────────────

/// ⛔ **What a band's solo plays**: the part of the input the band acts on, as a filter at its
/// frequency — a 0 dB band pass at its Q for a bell, notch, band pass or all pass; a low pass for
/// a low shelf or tilt shelf (the region it lifts most); a high pass for a high shelf; for a cut,
/// what it REMOVES (a low cut solos as a low pass at its corner and slope, a high cut as a high
/// pass); everything for a flat tilt.
#[must_use]
pub fn solo_region(band: &BandShape, sample_rate: f64) -> Sections {
    let region = match band.shape {
        Shape::Bell | Shape::Notch | Shape::BandPass | Shape::AllPass => BandShape {
            shape: Shape::BandPass,
            slope: 6.0,
            ..*band
        },
        Shape::LowShelf => BandShape {
            shape: Shape::HighCut,
            slope: 12.0,
            q: FRAC_1_SQRT_2,
            brickwall: false,
            ..*band
        },
        Shape::HighShelf | Shape::TiltShelf => BandShape {
            shape: Shape::LowCut,
            slope: 12.0,
            q: FRAC_1_SQRT_2,
            brickwall: false,
            ..*band
        },
        Shape::LowCut => BandShape {
            shape: Shape::HighCut,
            slope: band.slope.max(6.0),
            ..*band
        },
        Shape::HighCut => BandShape {
            shape: Shape::LowCut,
            slope: band.slope.max(6.0),
            ..*band
        },
        Shape::FlatTilt => return Sections::NONE,
    };
    design(&region, Discretise::Classic, sample_rate)
}

/// Which part of its key a dynamic band listens to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Listen {
    /// The band's own range: a band pass at its frequency and Q (a shelf's: its side of the corner).
    Band,
    /// Everything.
    Wide,
    /// Between two corners of its own.
    Free {
        /// The low corner, Hz.
        low_hz: f64,
        /// The high corner, Hz.
        high_hz: f64,
    },
}

/// ⛔ **A dynamic band's detector filter**, made the classic way: what its level is read from.
#[must_use]
pub fn detector(band: &BandShape, listen: Listen, sample_rate: f64) -> Sections {
    match listen {
        Listen::Wide => Sections::NONE,
        Listen::Band => match band.shape {
            Shape::LowShelf => design(
                &BandShape {
                    shape: Shape::HighCut,
                    slope: 12.0,
                    q: FRAC_1_SQRT_2,
                    brickwall: false,
                    ..*band
                },
                Discretise::Classic,
                sample_rate,
            ),
            Shape::HighShelf | Shape::TiltShelf => design(
                &BandShape {
                    shape: Shape::LowCut,
                    slope: 12.0,
                    q: FRAC_1_SQRT_2,
                    brickwall: false,
                    ..*band
                },
                Discretise::Classic,
                sample_rate,
            ),
            Shape::FlatTilt => Sections::NONE,
            _ => design(
                &BandShape {
                    shape: Shape::BandPass,
                    slope: 6.0,
                    ..*band
                },
                Discretise::Classic,
                sample_rate,
            ),
        },
        Listen::Free { low_hz, high_hz } => {
            let (low, high) = if low_hz <= high_hz {
                (low_hz, high_hz)
            } else {
                (high_hz, low_hz)
            };
            let cut = |shape: Shape, freq_hz: f64| BandShape {
                shape,
                freq_hz,
                gain_db: 0.0,
                q: FRAC_1_SQRT_2,
                slope: 12.0,
                brickwall: false,
            };
            let mut out = design(&cut(Shape::LowCut, low), Discretise::Classic, sample_rate);
            let top = design(&cut(Shape::HighCut, high), Discretise::Classic, sample_rate);
            for section in top.as_slice() {
                out.push(*section);
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    fn band(shape: Shape, freq_hz: f64, gain_db: f64, q: f64, slope: f64) -> BandShape {
        BandShape {
            shape,
            freq_hz,
            gain_db,
            q,
            slope,
            brickwall: false,
        }
    }

    /// The RBJ cookbook's magnitude, written out from its own formulas (the analytic answer).
    fn rbj_db(shape: Shape, f0: f64, gain_db: f64, q: f64, hz: f64) -> f64 {
        let a = 10f64.powf(gain_db / 40.0);
        let w0 = TAU * f0 / RATE;
        let (sin, cos) = w0.sin_cos();
        let alpha = sin / (2.0 * q);
        let (b0, b1, b2, a0, a1, a2) = match shape {
            Shape::Bell => (
                1.0 + alpha * a,
                -2.0 * cos,
                1.0 - alpha * a,
                1.0 + alpha / a,
                -2.0 * cos,
                1.0 - alpha / a,
            ),
            Shape::LowShelf => {
                let s = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) - (a - 1.0) * cos + s),
                    2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
                    a * ((a + 1.0) - (a - 1.0) * cos - s),
                    (a + 1.0) + (a - 1.0) * cos + s,
                    -2.0 * ((a - 1.0) + (a + 1.0) * cos),
                    (a + 1.0) + (a - 1.0) * cos - s,
                )
            }
            Shape::HighShelf => {
                let s = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) + (a - 1.0) * cos + s),
                    -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
                    a * ((a + 1.0) + (a - 1.0) * cos - s),
                    (a + 1.0) - (a - 1.0) * cos + s,
                    2.0 * ((a - 1.0) - (a + 1.0) * cos),
                    (a + 1.0) - (a - 1.0) * cos - s,
                )
            }
            Shape::LowCut => (
                (1.0 + cos) / 2.0,
                -(1.0 + cos),
                (1.0 + cos) / 2.0,
                1.0 + alpha,
                -2.0 * cos,
                1.0 - alpha,
            ),
            Shape::HighCut => (
                (1.0 - cos) / 2.0,
                1.0 - cos,
                (1.0 - cos) / 2.0,
                1.0 + alpha,
                -2.0 * cos,
                1.0 - alpha,
            ),
            Shape::Notch => (1.0, -2.0 * cos, 1.0, 1.0 + alpha, -2.0 * cos, 1.0 - alpha),
            Shape::BandPass => (alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * cos, 1.0 - alpha),
            _ => unreachable!("not a cookbook shape"),
        };
        let section = Section {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        };
        20.0 * section.response(TAU * hz / RATE).abs().log10()
    }

    fn probes() -> impl Iterator<Item = f64> {
        (0..=120)
            .map(|k| 20.0 * 2f64.powf(f64::from(k) / 12.0))
            .filter(|hz| *hz < 20_000.0)
    }

    #[test]
    fn the_cookbook_is_the_twelve_db_case() {
        // ⛔ Every `Wavelyne EQ` before TASK-621 ran these sections; at 12 dB/oct the new design
        // must land on them, or an old project changes its sound.
        for (shape, f0, gain, q) in [
            (Shape::Bell, 1_000.0, 6.0, 1.0),
            (Shape::Bell, 100.0, -9.0, 2.0),
            (Shape::Bell, 12_000.0, 9.0, 0.7),
            (Shape::LowShelf, 200.0, 6.0, FRAC_1_SQRT_2),
            (Shape::LowShelf, 200.0, -8.0, 2.5),
            (Shape::HighShelf, 5_000.0, -6.0, FRAC_1_SQRT_2),
            (Shape::HighShelf, 3_000.0, 10.0, 0.4),
            (Shape::LowCut, 80.0, 0.0, FRAC_1_SQRT_2),
            (Shape::LowCut, 300.0, 0.0, 3.0),
            (Shape::HighCut, 10_000.0, 0.0, FRAC_1_SQRT_2),
            (Shape::Notch, 2_000.0, 0.0, 4.0),
        ] {
            let sections = design(&band(shape, f0, gain, q, 12.0), Discretise::Classic, RATE);
            for hz in probes() {
                let want = rbj_db(shape, f0, gain, q, hz);
                if want < -60.0 {
                    continue;
                }
                let got = sections.db_at(hz, RATE);
                assert!(
                    (got - want).abs() < 1e-6,
                    "{shape:?} at {f0} Hz: {got} dB against the cookbook's {want} at {hz} Hz"
                );
            }
        }
        // ⚠ The band pass's own floor is one order (6 dB/oct skirts), the cookbook's band pass.
        let bp = design(
            &band(Shape::BandPass, 700.0, 0.0, 2.0, 6.0),
            Discretise::Classic,
            RATE,
        );
        for hz in probes() {
            let want = rbj_db(Shape::BandPass, 700.0, 0.0, 2.0, hz);
            if want > -60.0 {
                assert!((bp.db_at(hz, RATE) - want).abs() < 1e-6);
            }
        }
    }

    /// The digital response the classic design SHOULD have: the analogue prototype's magnitude
    /// read at the bilinear transform's warped frequency — `Ω = tan(πf/fs)/tan(πf0/fs)`.
    fn warped_analog_db(shape_band: &BandShape, hz: f64) -> f64 {
        let x = (PI * hz / RATE).tan() / (PI * shape_band.freq_hz / RATE).tan();
        analog_db(shape_band, x * shape_band.freq_hz)
    }

    #[test]
    fn every_shape_at_every_slope_is_its_analytic_response() {
        // ⛔ TASK-621's Verify: every shape against its analytic response within 0.05 dB. ▶ The
        // classic design is the bilinear transform, so its response is EXACTLY the analogue
        // prototype's at the warped frequency — the analytic formula is the prototype's own
        // magnitude (the maximally flat and higher-order shelving closed forms checked separately below).
        for shape_index in 0..SHAPES {
            let shape = Shape::from_index(shape_index);
            for slope in [6.0, 12.0, 18.0, 24.0, 36.0, 48.0, 72.0, 96.0, 15.0, 3.5] {
                for (f0, gain, q) in [
                    (1_000.0, 9.0, 1.0),
                    (150.0, -12.0, 3.0),
                    (6_000.0, 6.0, 0.5),
                ] {
                    let b = band(shape, f0, gain, q, slope);
                    let sections = design(&b, Discretise::Classic, RATE);
                    for hz in probes() {
                        let want = warped_analog_db(&b, hz);
                        if want < -80.0 {
                            continue;
                        }
                        let got = sections.db_at(hz, RATE);
                        assert!(
                            (got - want).abs() < 0.05,
                            "{shape:?} {slope} dB/oct at {f0} Hz: {got:.4} against {want:.4} at {hz:.1} Hz"
                        );
                    }
                }
            }
        }
    }

    /// ⛔ **The closed forms**, written from the definitions and not from this module:
    /// - a Butterworth low pass of order `n`: `|H|² = 1 / (1 + x^2n)`;
    /// - a higher-order maximally flat low shelf of order `n` and gain `G` (zeros on radius `G^(1/2n)`, poles on
    ///   `G^(-1/2n)`, both at the Butterworth angles): `|H|² = (G + x^2n) / (1/G + x^2n)`;
    /// - the band-pass transformation `x' = (x² − 1)/(x/Q)` (a bell is the shelf there, a band
    ///   pass the low pass), the band-stop `x' = (x/Q)/(1 − x²)` (a notch is the low pass there);
    /// - high-pass and high-shelf by `x → 1/x`; the tilt shelf the high shelf over `√G`.
    fn closed_form_db(b: &BandShape, hz: f64) -> f64 {
        let x = hz / b.freq_hz;
        let g = 10f64.powf(b.gain_db / 20.0);
        let lp = |x: f64, n: i32| -10.0 * (1.0 + x.abs().powi(2 * n)).log10();
        let shelf = |x: f64, n: i32| {
            let x2n = x.abs().powi(2 * n);
            10.0 * ((g + x2n) / (1.0 / g + x2n)).log10()
        };
        #[allow(clippy::cast_possible_truncation)]
        let order = |per: f64| (b.slope / per).round() as i32;
        let to_band = |x: f64| (x * x - 1.0) / (x / b.q);
        match b.shape {
            Shape::HighCut => lp(x, order(6.0)),
            Shape::LowCut => lp(1.0 / x, order(6.0)),
            Shape::LowShelf => shelf(x, order(6.0)),
            Shape::HighShelf => shelf(1.0 / x, order(6.0)),
            Shape::TiltShelf => shelf(1.0 / x, order(6.0)) - b.gain_db / 2.0,
            Shape::Bell => shelf(to_band(x), order(12.0)),
            Shape::BandPass => lp(to_band(x), order(6.0)),
            Shape::Notch => lp((x / b.q) / (1.0 - x * x), order(12.0)),
            Shape::AllPass => 0.0,
            Shape::FlatTilt => unreachable!("no closed form; its own test"),
        }
    }

    #[test]
    fn the_prototypes_are_their_closed_forms() {
        // ⛔ The analytic formulas themselves, so the prototype is not checked only against
        // itself. ⚠ At Q √½ for the cuts and shelves (Butterworth); any Q for the band shapes.
        for shape in [
            Shape::LowCut,
            Shape::HighCut,
            Shape::LowShelf,
            Shape::HighShelf,
            Shape::TiltShelf,
            Shape::Bell,
            Shape::BandPass,
            Shape::Notch,
            Shape::AllPass,
        ] {
            // ⚠ Odd orders as well as even: the odd ones are where the pole angles went wrong.
            for slope in [6.0, 12.0, 18.0, 24.0, 30.0, 36.0, 48.0, 60.0, 90.0, 96.0] {
                if slope < shape.slope_floor()
                    || (slope % 12.0 != 0.0 && matches!(shape, Shape::Bell | Shape::Notch))
                {
                    continue;
                }
                let q = if matches!(shape, Shape::Bell | Shape::BandPass | Shape::Notch) {
                    2.5
                } else {
                    FRAC_1_SQRT_2
                };
                let b = band(shape, 1_000.0, -9.0, q, slope);
                for hz in [
                    31.0, 200.0, 700.0, 990.0, 1_000.0, 1_013.0, 1_500.0, 5_000.0, 60_000.0,
                ] {
                    let want = closed_form_db(&b, hz);
                    if want < -150.0 {
                        continue;
                    }
                    let got = analog_db(&b, hz);
                    assert!(
                        (got - want).abs() < 1e-6,
                        "{shape:?} {slope} dB/oct at {hz} Hz: prototype {got} against the closed form {want}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_bell_reaches_its_gain_and_a_notch_takes_its_frequency_out_at_every_order() {
        for slope in [12.0, 24.0, 48.0, 96.0] {
            for how in [Discretise::Classic, Discretise::Matched] {
                // ⚠ Matched sections meet the prototype at their own frequencies, so a bell built
                // of several reaches its gain within a few hundredths, not to the bit.
                let room = if how == Discretise::Classic {
                    0.01
                } else {
                    0.05
                };
                let bell = design(&band(Shape::Bell, 2_000.0, -10.0, 2.0, slope), how, RATE);
                let centre = bell.db_at(2_000.0, RATE);
                assert!((centre + 10.0).abs() < room, "{slope} {how:?}: {centre}");
                let notch = design(&band(Shape::Notch, 2_000.0, 0.0, 2.0, slope), how, RATE);
                assert!(notch.db_at(2_000.0, RATE) < -60.0, "{slope} {how:?}");
                let bp = design(&band(Shape::BandPass, 2_000.0, 0.0, 2.0, slope), how, RATE);
                assert!(bp.db_at(2_000.0, RATE).abs() < room, "{slope} {how:?}");
                let all = design(&band(Shape::AllPass, 2_000.0, 0.0, 2.0, slope), how, RATE);
                for hz in probes() {
                    assert!(
                        all.db_at(hz, RATE).abs() < 1e-6,
                        "all pass {slope} {how:?} at {hz}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_steeper_cut_falls_faster_and_a_fraction_falls_between() {
        let at = |slope: f64| {
            design(
                &band(Shape::LowCut, 1_000.0, 0.0, FRAC_1_SQRT_2, slope),
                Discretise::Classic,
                RATE,
            )
            .db_at(250.0, RATE)
        };
        // Two octaves under the corner: about 12 dB a 6 dB/oct.
        let mut last = 0.0;
        for slope in [6.0, 12.0, 18.0, 24.0, 48.0, 96.0] {
            let db = at(slope);
            assert!(db < last, "{slope} dB/oct did not fall further: {db}");
            last = db;
        }
        let (twelve, fifteen, eighteen) = (at(12.0), at(15.0), at(18.0));
        assert!(
            fifteen < twelve - 2.0 && fifteen > eighteen + 2.0,
            "{twelve} {fifteen} {eighteen}"
        );
        // ⚠ 0 dB/oct is flat.
        assert!(at(0.0).abs() < 1e-9);
    }

    #[test]
    fn the_brickwall_is_flat_to_its_corner_and_steep_past_it() {
        let wall = BandShape {
            brickwall: true,
            ..band(Shape::HighCut, 4_000.0, 0.0, FRAC_1_SQRT_2, 12.0)
        };
        for how in [Discretise::Classic, Discretise::Matched] {
            let sections = design(&wall, how, RATE);
            for hz in [100.0, 1_000.0, 3_000.0, 3_900.0] {
                let db = sections.db_at(hz, RATE);
                assert!(
                    (-0.06..=0.01).contains(&db),
                    "{how:?} pass band at {hz}: {db}"
                );
            }
            assert!(sections.db_at(5_000.0, RATE) < -60.0, "{how:?}");
        }
    }

    #[test]
    fn a_tilt_shelf_is_level_at_its_frequency_and_a_flat_tilt_is_flat_past_its_ends() {
        let tilt = design(
            &band(Shape::TiltShelf, 1_000.0, 12.0, FRAC_1_SQRT_2, 12.0),
            Discretise::Classic,
            RATE,
        );
        assert!(tilt.db_at(1_000.0, RATE).abs() < 1e-6);
        assert!((tilt.db_at(20.0, RATE) + 6.0).abs() < 0.1);
        assert!((tilt.db_at(19_000.0, RATE) - 6.0).abs() < 0.2);
        let flat = band(Shape::FlatTilt, 1_000.0, 10.0, 1.0, 6.0);
        // Analogue: 0 dB at the pivot, a steady rise, flat past both ends.
        assert!(analog_db(&flat, 1_000.0).abs() < 1e-9);
        let (low, high) = (analog_db(&flat, 0.01), analog_db(&flat, 4.0e7));
        assert!((high - low - 10.0).abs() < 1e-3, "{low} {high}");
        let octave = analog_db(&flat, 2_000.0) - analog_db(&flat, 1_000.0);
        assert!((octave - 1.0).abs() < 0.15, "{octave} dB an octave");
    }

    #[test]
    fn the_matched_poles_are_the_prototypes_mapped() {
        // ⛔⛔ D2's pin: the matched sections are the band's own prototype, pole for pole, mapped
        // by z = e^(sT) — never a fit of basis functions to a curve. A matched bell at 6 kHz: each
        // digital pole pair's radius is e^(σT) of an analogue pole pair of the same prototype.
        let b = band(Shape::Bell, 6_000.0, 9.0, 1.5, 24.0);
        let proto = prototype(&BandShape {
            freq_hz: 6_000.0,
            ..b
        });
        let sections = design(&b, Discretise::Matched, RATE);
        assert_eq!(sections.count, proto.count);
        let omega = TAU * 6_000.0;
        for (section, analog) in sections.as_slice().iter().zip(proto.as_slice()) {
            let [d0, d1, d2] = analog.d;
            let natural = (d0 / d2).sqrt() * omega / RATE;
            if !(MATCH_FROM..MATCH_TO).contains(&natural) {
                continue;
            }
            let sigma = -d1 / (2.0 * d2) * omega;
            let want = (2.0 * sigma / RATE).exp();
            assert!(
                (section.a2 - want).abs() < 1e-12,
                "{} against {want}",
                section.a2
            );
        }
    }

    #[test]
    fn the_matched_design_keeps_a_high_bell_wide_where_the_classic_squeezes_it() {
        // The reason the mode exists: a bell at 12 kHz and Q 1 drawn by its prototype.
        let b = band(Shape::Bell, 12_000.0, 12.0, 1.0, 12.0);
        let classic = design(&b, Discretise::Classic, RATE);
        let matched = design(&b, Discretise::Matched, RATE);
        let hz = 18_000.0;
        let want = analog_db(&b, hz);
        let (c, m) = (classic.db_at(hz, RATE), matched.db_at(hz, RATE));
        assert!(
            (m - want).abs() < (c - want).abs(),
            "matched {m} classic {c} analogue {want}"
        );
        assert!(
            (m - want).abs() < 1.0,
            "matched {m} against the prototype's {want}"
        );
        assert!((matched.db_at(12_000.0, RATE) - 12.0).abs() < 0.01);
    }

    #[test]
    fn no_setting_designs_a_number_that_is_not_one() {
        for shape_index in 0..SHAPES {
            for slope in [0.0, 6.0, 96.0, 50.5] {
                for freq in [20.0, 19_999.0] {
                    for gain in [-24.0, 0.0, 24.0] {
                        for q in [0.1, 18.0] {
                            for how in [Discretise::Classic, Discretise::Matched] {
                                let b = band(Shape::from_index(shape_index), freq, gain, q, slope);
                                let s = design(&b, how, 44_100.0);
                                for section in s.as_slice() {
                                    assert!(section.finite());
                                    // Stable: |a2| < 1 and |a1| < 1 + a2.
                                    assert!(
                                        section.a2.abs() < 1.0 + 1e-12,
                                        "{b:?} {how:?} {section:?}"
                                    );
                                    assert!(
                                        section.a1.abs() <= 1.0 + section.a2 + 1e-9,
                                        "{b:?} {how:?} {section:?}"
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
