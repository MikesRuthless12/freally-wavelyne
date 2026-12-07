//! ⛔⛔ **The warps — each a small pure function** (TASK-662).
//!
//! Every oscillator has two warp slots, applied in order. A warp works at one of four places in
//! the read, and that is what [`Stage`] says:
//!
//! - **the phase** (`θ → θ'` before the table is read): the syncs, bends, pulse width, skews,
//!   quantize, phase distortion, and phase modulation from another source;
//! - **the rate** (the phase's step): the three FM flavours from another source;
//! - **a second read** combined with the first: mirror and odd/even;
//! - **the amplitude** (`y → y'` after the read): flip, the four remaps, amplitude and ring
//!   modulation, the two filters and the fourteen distortions.
//!
//! The amount is `0 ..= 1` throughout; zero is the plain table for every warp but the
//! distortions, which start at their gentlest drive.
//!
//! ## ⛔ D9 — sync is anti-aliased by oversampling, never by step corrections
//!
//! *Patents file, D9 (US 7,589,272, a precaution until the owner's attorney clears it):* the
//! synced read takes its mip level from the **synced** read rate ([`rate_factor`]), and an
//! oscillator with a sync warp runs at least 2× oversampled through the half-band decimator
//! ([`crate::halfband`]). ⛔ No band-limited step or ramp residual (BLEP, BLAMP) is ever added at a
//! reset — `the_sync_adds_nothing_at_its_reset` pins that the synced output is exactly the
//! table read at the synced phase.
//!
//! ⛔ The names are ours, plain English for what each does; none is another product's label.

/// ⛔ Every warp, in the selector's order. ⚠ Order is [`Warp`]'s; append, never insert.
pub const NAMES: &[&str] = &[
    "Off",
    "Hard Sync",
    "Soft Sync",
    "Bend In",
    "Bend Out",
    "Bend Both",
    "Pulse Width",
    "Skew Left",
    "Skew Right",
    "Skew Both",
    "Flip",
    "Mirror",
    "Curve Map",
    "Split Map",
    "Sine Map",
    "Fourfold Map",
    "Quantize",
    "Odd/Even",
    "Phase Distort",
    "FM Linear",
    "FM Exponential",
    "FM Through-Zero",
    "Phase Mod",
    "Amp Mod",
    "Ring Mod",
    "Low Pass",
    "High Pass",
    "Tube",
    "Soft Clip",
    "Hard Clip",
    "Diode",
    "Diode Hard",
    "Linear Fold",
    "Sine Fold",
    "Zero Square",
    "Lopsided",
    "Rectify",
    "Arc Shaper",
    "Pedal Drive",
    "Tape",
    "Soft Saturate",
];

/// Every warp. See [`NAMES`] for each one's label.
#[allow(missing_docs)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Warp {
    Off,
    HardSync,
    SoftSync,
    BendIn,
    BendOut,
    BendBoth,
    PulseWidth,
    SkewLeft,
    SkewRight,
    SkewBoth,
    Flip,
    Mirror,
    CurveMap,
    SplitMap,
    SineMap,
    FourfoldMap,
    Quantize,
    OddEven,
    PhaseDistort,
    FmLinear,
    FmExponential,
    FmThroughZero,
    PhaseMod,
    AmpMod,
    RingMod,
    LowPass,
    HighPass,
    Tube,
    SoftClip,
    HardClip,
    Diode,
    DiodeHard,
    LinearFold,
    SineFold,
    ZeroSquare,
    Lopsided,
    Rectify,
    ArcShaper,
    PedalDrive,
    Tape,
    SoftSaturate,
}

impl Warp {
    /// Every warp, in [`NAMES`]' order.
    pub const ALL: [Self; 41] = [
        Self::Off,
        Self::HardSync,
        Self::SoftSync,
        Self::BendIn,
        Self::BendOut,
        Self::BendBoth,
        Self::PulseWidth,
        Self::SkewLeft,
        Self::SkewRight,
        Self::SkewBoth,
        Self::Flip,
        Self::Mirror,
        Self::CurveMap,
        Self::SplitMap,
        Self::SineMap,
        Self::FourfoldMap,
        Self::Quantize,
        Self::OddEven,
        Self::PhaseDistort,
        Self::FmLinear,
        Self::FmExponential,
        Self::FmThroughZero,
        Self::PhaseMod,
        Self::AmpMod,
        Self::RingMod,
        Self::LowPass,
        Self::HighPass,
        Self::Tube,
        Self::SoftClip,
        Self::HardClip,
        Self::Diode,
        Self::DiodeHard,
        Self::LinearFold,
        Self::SineFold,
        Self::ZeroSquare,
        Self::Lopsided,
        Self::Rectify,
        Self::ArcShaper,
        Self::PedalDrive,
        Self::Tape,
        Self::SoftSaturate,
    ];

    /// The warp at a selector's index; past the end is [`Self::Off`].
    #[must_use]
    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or(Self::Off)
    }

    /// ⛔ **Where in the read it works.**
    #[must_use]
    pub const fn stage(self) -> Stage {
        match self {
            Self::Off => Stage::None,
            Self::HardSync
            | Self::SoftSync
            | Self::BendIn
            | Self::BendOut
            | Self::BendBoth
            | Self::PulseWidth
            | Self::SkewLeft
            | Self::SkewRight
            | Self::SkewBoth
            | Self::Quantize
            | Self::PhaseDistort
            | Self::PhaseMod => Stage::Phase,
            Self::FmLinear | Self::FmExponential | Self::FmThroughZero => Stage::Rate,
            Self::Mirror | Self::OddEven => Stage::SecondRead,
            Self::LowPass | Self::HighPass => Stage::Filter,
            Self::Flip
            | Self::CurveMap
            | Self::SplitMap
            | Self::SineMap
            | Self::FourfoldMap
            | Self::AmpMod
            | Self::RingMod
            | Self::Tube
            | Self::SoftClip
            | Self::HardClip
            | Self::Diode
            | Self::DiodeHard
            | Self::LinearFold
            | Self::SineFold
            | Self::ZeroSquare
            | Self::Lopsided
            | Self::Rectify
            | Self::ArcShaper
            | Self::PedalDrive
            | Self::Tape
            | Self::SoftSaturate => Stage::Amplitude,
        }
    }

    /// ⛔ Whether it reads another source's signal (FM, PM, AM and ring).
    #[must_use]
    pub const fn takes_source(self) -> bool {
        matches!(
            self,
            Self::FmLinear
                | Self::FmExponential
                | Self::FmThroughZero
                | Self::PhaseMod
                | Self::AmpMod
                | Self::RingMod
        )
    }

    /// ⛔ D9: whether the oscillator must run oversampled for it (the syncs).
    #[must_use]
    pub const fn wants_oversampling(self) -> bool {
        matches!(self, Self::HardSync | Self::SoftSync)
    }
}

/// Where a warp works. See the module header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Nowhere: [`Warp::Off`].
    None,
    /// The phase, before the read.
    Phase,
    /// The phase's step.
    Rate,
    /// A second read, combined with the first.
    SecondRead,
    /// The read, after.
    Amplitude,
    /// A filter on the read, with state.
    Filter,
}

/// ⛔ Where a source-taking warp's signal comes from. ⚠ Order is
/// `params::osc::WARP_SOURCES`'.
#[allow(missing_docs)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Osc1,
    Osc2,
    Osc3,
    Sub,
    Noise,
    Filter1,
    Filter2,
    /// The oscillator's own last output: feedback.
    Itself,
}

impl Source {
    /// Every source, in the selector's order.
    pub const ALL: [Self; 8] = [
        Self::Osc1,
        Self::Osc2,
        Self::Osc3,
        Self::Sub,
        Self::Noise,
        Self::Filter1,
        Self::Filter2,
        Self::Itself,
    ];

    /// The source at a selector's index; past the end is [`Self::Osc1`].
    #[must_use]
    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or(Self::Osc1)
    }
}

/// ⛔ **`floor`, by truncation** — `f64::floor` is a call into the C runtime on baseline
/// x86-64, and the warps take one a sample. Exact for every phase the engine holds.
#[inline]
#[must_use]
pub fn floor(x: f64) -> f64 {
    if !x.is_finite() || x.abs() >= 4.5e15 {
        return x.floor();
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    let whole = x as i64 as f64;
    if whole > x {
        whole - 1.0
    } else {
        whole
    }
}

/// `x − floor(x)`: where in its cycle a phase is.
#[inline]
#[must_use]
pub fn fraction(x: f64) -> f64 {
    x - floor(x)
}

// ── The phase stage ──────────────────────────────────────────────────────────────────

/// The sync ratio at `amount`: 1 to 16, in equal steps of ratio.
#[must_use]
pub fn sync_ratio(amount: f64) -> f64 {
    (4.0 * amount.clamp(0.0, 1.0)).exp2()
}

/// A bend's slope ratio at `amount`: 1 to 4.
fn bend_slope(amount: f64) -> f64 {
    3.0 * amount.clamp(0.0, 1.0) + 1.0
}

/// ⛔ **The bend curve**: `x / (x + k·(1 − x))` on `0 ..= 1` — slope `1/k` at the start and `k`
/// at the end, so a bend never sweeps the table faster than `k` times.
#[must_use]
pub fn bend_curve(x: f64, k: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    let denominator = k * (1.0 - x) + x;
    if denominator <= 0.0 {
        0.0
    } else {
        x / denominator
    }
}

/// The pulse-width warp's sounding share of the cycle at `amount`: 1 down to 0.05.
#[must_use]
pub fn pulse_share(amount: f64) -> f64 {
    1.0 - 0.95 * amount.clamp(0.0, 1.0)
}

/// The skew's knee at `amount`, leaning left: the half-way point moves from ½ to 0.05.
fn skew_knee(amount: f64) -> f64 {
    0.5 - 0.45 * amount.clamp(0.0, 1.0)
}

/// A piecewise-linear skew: `knee` maps to ½.
fn skew(theta: f64, knee: f64) -> f64 {
    if theta < knee {
        0.5 * theta / knee
    } else {
        0.5 * (theta - knee) / (1.0 - knee) + 0.5
    }
}

/// The steps per cycle the quantize warp keeps at `amount`: 2,048 down to 4.
#[must_use]
pub fn quantize_steps(amount: f64) -> f64 {
    (11.0 - 9.0 * amount.clamp(0.0, 1.0)).exp2().round()
}

/// How far the phase-modulation warps move the phase, in cycles, at full amount and a
/// full-scale source.
pub const PM_DEPTH: f64 = 2.0;

/// ⛔ **The phase stage**: `theta` (0 to 1) warped. `source` is the source's sample, for
/// [`Warp::PhaseMod`]. Every warp that is not a phase warp passes `theta` through.
#[must_use]
pub fn phase(warp: Warp, theta: f64, amount: f64, source: f64) -> f64 {
    let amount = amount.clamp(0.0, 1.0);
    match warp {
        Warp::HardSync | Warp::SoftSync => fraction(theta * sync_ratio(amount)),
        Warp::BendIn | Warp::BendOut => {
            let k = bend_slope(amount);
            let k = if warp == Warp::BendIn { 1.0 / k } else { k };
            let centred = 2.0 * theta - 1.0;
            let bent = bend_curve(centred.abs(), k).copysign(centred);
            0.5 * bent + 0.5
        }
        Warp::BendBoth => {
            let k = bend_slope(amount);
            if theta < 0.5 {
                0.5 * bend_curve(2.0 * theta, 1.0 / k)
            } else {
                0.5 * bend_curve(2.0 * theta - 1.0, k) + 0.5
            }
        }
        Warp::PulseWidth => {
            let share = pulse_share(amount);
            if theta < share {
                theta / share
            } else {
                0.0
            }
        }
        Warp::SkewLeft => skew(theta, skew_knee(amount)),
        Warp::SkewRight => skew(theta, 1.0 - skew_knee(amount)),
        Warp::SkewBoth => {
            let knee = skew_knee(amount);
            if theta < 0.5 {
                0.5 * skew(2.0 * theta, knee)
            } else {
                0.5 * skew(2.0 * theta - 1.0, 1.0 - knee) + 0.5
            }
        }
        Warp::Quantize => {
            let steps = quantize_steps(amount);
            floor(theta * steps) / steps
        }
        Warp::PhaseDistort => {
            // `θ − 0.9·a·sin(2πθ)/2π`: its slope stays between 0.1 and 1.9.
            let tau = core::f64::consts::TAU;
            theta - 0.9 * amount * (tau * theta).sin() / tau
        }
        Warp::PhaseMod => {
            let moved = PM_DEPTH * amount * sanitise(source) + theta;
            moved - floor(moved)
        }
        _ => theta,
    }
}

/// ⛔ **How much faster than the note the warp sweeps the table, at most** — what picks the mip
/// level (D9 for the syncs). `1` for every warp that leaves the phase's speed alone.
#[must_use]
pub fn rate_factor(warp: Warp, amount: f64) -> f64 {
    let amount = amount.clamp(0.0, 1.0);
    match warp {
        Warp::HardSync | Warp::SoftSync => sync_ratio(amount),
        Warp::BendIn | Warp::BendOut | Warp::BendBoth => bend_slope(amount),
        Warp::PulseWidth => 1.0 / pulse_share(amount),
        Warp::SkewLeft | Warp::SkewRight | Warp::SkewBoth => 0.5 / skew_knee(amount),
        Warp::PhaseDistort => 0.9 * amount + 1.0,
        Warp::Mirror => 2.0,
        // ⚠ FM and PM sweep as fast as their source drives them; this is the bound at a
        // full-scale source.
        Warp::FmLinear | Warp::FmThroughZero => FM_DEPTH * amount + 1.0,
        Warp::FmExponential => (FM_OCTAVES * amount).exp2(),
        Warp::PhaseMod => 8.0 * PM_DEPTH * amount + 1.0,
        _ => 1.0,
    }
}

// ── The rate stage ───────────────────────────────────────────────────────────────────

/// How far linear FM moves the frequency, in multiples of the carrier, at full amount.
pub const FM_DEPTH: f64 = 4.0;

/// How many octaves exponential FM reaches, either way, at full amount.
pub const FM_OCTAVES: f64 = 4.0;

/// ⛔ **The rate stage**: the phase step `increment` (cycles a sample) moved by the source's
/// sample. Linear stops at zero; through-zero runs the phase backwards past it; exponential moves
/// in octaves. Every other warp passes `increment` through.
#[must_use]
pub fn increment(warp: Warp, increment: f64, amount: f64, source: f64) -> f64 {
    let amount = amount.clamp(0.0, 1.0);
    let source = sanitise(source);
    match warp {
        Warp::FmLinear => (increment * (FM_DEPTH * amount * source + 1.0)).max(0.0),
        Warp::FmThroughZero => increment * (FM_DEPTH * amount * source + 1.0),
        Warp::FmExponential => increment * (FM_OCTAVES * amount * source).exp2(),
        _ => increment,
    }
}

// ── The second read ──────────────────────────────────────────────────────────────────

/// ⛔ Mirror's second phase: the table forwards in the first half of the cycle, backwards in the
/// second.
#[must_use]
pub fn mirrored(theta: f64) -> f64 {
    if theta < 0.5 {
        2.0 * theta
    } else {
        2.0 - 2.0 * theta
    }
}

/// ⛔ **The second-read stage**: `read` the table at the warp's phases and combine. Mirror
/// crossfades the plain read into the mirrored one; odd/even splits the read into its odd and
/// even harmonics (`y(θ) ∓ y(θ + ½)`, halved) and balances them — the evens fade first, then
/// the odds.
#[must_use]
pub fn second_read(warp: Warp, theta: f64, amount: f64, read: impl Fn(f64) -> f64) -> f64 {
    let amount = amount.clamp(0.0, 1.0);
    match warp {
        Warp::Mirror => {
            let plain = read(theta);
            if amount <= 0.0 {
                return plain;
            }
            (read(mirrored(theta)) - plain) * amount + plain
        }
        Warp::OddEven => {
            let here = read(theta);
            let half = read(fraction(theta + 0.5));
            let odd = 0.5 * (here - half);
            let even = 0.5 * (here + half);
            let (odd_gain, even_gain) = if amount <= 0.5 {
                (1.0, 1.0 - 2.0 * amount)
            } else {
                (2.0 - 2.0 * amount, 2.0 * amount - 1.0)
            };
            odd * odd_gain + even * even_gain
        }
        _ => read(theta),
    }
}

// ── The amplitude stage ──────────────────────────────────────────────────────────────

/// The distortions' drive at `amount`: 1 to 16.
#[must_use]
pub fn drive(amount: f64) -> f64 {
    15.0 * amount.clamp(0.0, 1.0) + 1.0
}

/// A non-finite source is silence, so one bad sample upstream cannot poison a voice.
fn sanitise(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(-4.0, 4.0)
    } else {
        0.0
    }
}

/// ⛔ **The amplitude stage**: the read `y` at the cycle's own phase `theta`, warped. `source`
/// is the source's sample for amplitude and ring modulation.
#[must_use]
pub fn amplitude(warp: Warp, y: f64, theta: f64, amount: f64, source: f64) -> f64 {
    let a = amount.clamp(0.0, 1.0);
    let g = drive(a);
    let pi = core::f64::consts::PI;
    match warp {
        Warp::SoftSync => y * (pi * theta).sin(),
        Warp::Flip => {
            if theta >= 1.0 - a {
                -y
            } else {
                y
            }
        }
        Warp::CurveMap => {
            let curved = 0.5 * y.clamp(-1.0, 1.0) * (3.0 - y * y).max(0.0);
            (curved - y) * a + y
        }
        Warp::SplitMap => {
            let k = bend_slope(a);
            if y >= 0.0 {
                y.powf(1.0 / k)
            } else {
                -(-y).powf(k)
            }
        }
        Warp::SineMap => ((pi * y).sin() - y) * a + y,
        Warp::FourfoldMap => ((2.0 * pi * y).sin() - y) * a + y,
        Warp::AmpMod => y * ((0.5 * sanitise(source) + 0.5 - 1.0) * a + 1.0),
        Warp::RingMod => y * ((sanitise(source) - 1.0) * a + 1.0),
        Warp::Tube => {
            let bias = 0.25_f64;
            ((g * y + bias).tanh() - bias.tanh()) / (1.0 - bias.tanh())
        }
        Warp::SoftClip => (g * y).tanh() / g.tanh(),
        Warp::HardClip => (g * y).clamp(-1.0, 1.0),
        Warp::Diode => {
            let x = g * y;
            let shaped = if x >= 0.0 {
                1.0 - (-x).exp()
            } else {
                0.25 * (x.exp() - 1.0)
            };
            shaped / (1.0 - (-g).exp())
        }
        Warp::DiodeHard => {
            let x = g * y;
            if x >= 0.0 {
                x.min(1.0)
            } else {
                (0.25 * x).max(-0.25)
            }
        }
        Warp::LinearFold => {
            let x = g * y;
            let folded = x + 1.0;
            1.0 - ((folded - 4.0 * floor(folded / 4.0)) - 2.0).abs()
        }
        Warp::SineFold => (0.5 * pi * g * y).sin(),
        Warp::ZeroSquare => (y * y.abs() - y) * a + y,
        Warp::Lopsided => {
            // ⚠ Levelled by its long side, the negative one: −1 at the bottom.
            let bias = 0.5_f64;
            ((g * y + bias).tanh() - bias.tanh()) / (1.0 + bias.tanh())
        }
        Warp::Rectify => (y.abs() - y) * a + y,
        Warp::ArcShaper => (g * y).atan() / g.atan(),
        Warp::PedalDrive => {
            let x = g * y;
            let shaped = if x >= 0.0 {
                x / (1.0 + x)
            } else {
                x / (1.0 - 2.0 * x)
            };
            shaped * (1.0 + g) / g
        }
        Warp::Tape => {
            let x = g * y;
            x / (x * x + 1.0).sqrt() * (g * g + 1.0).sqrt() / g
        }
        Warp::SoftSaturate => {
            let x = (g * y).clamp(-1.0, 1.0);
            1.5 * x * (1.0 - x * x / 3.0)
        }
        _ => y,
    }
}

// ── A drawn Curve Map ────────────────────────────────────────────────────────────────

/// ⛔ How many points a drawn Curve Map's table holds across `-1 ..= 1` (an odd count, so the
/// middle point is exactly zero in).
pub const CURVE_POINTS: usize = 257;

/// ⛔⛔ **A drawn Curve Map, as the audio thread reads it** (TASK-674) — the drawn shape's
/// transfer, `-1 ..= 1` in to `-1 ..= 1` out, worked out once off the audio thread into a fixed
/// table of [`CURVE_POINTS`] and read between its points. ⚠ Built whole in the patch's drawings
/// (`ModData::from_state`) and handed over with them, so the audio thread never makes or grows
/// one.
#[derive(Clone, Debug, PartialEq)]
pub struct CurveTable {
    /// The output at each of the inputs `-1 + 2k / (CURVE_POINTS − 1)`.
    values: [f32; CURVE_POINTS],
}

impl CurveTable {
    /// ⛔ **A drawn shape's table** — the input `y` read at the shape's `t = (y + 1) / 2`, as an
    /// open curve (before its first point its first value, past its last its last). `None` for
    /// a shape with nothing drawn: the warp stays the fixed S-curve.
    #[must_use]
    pub fn from_shape(shape: &crate::modulation::shape::Shape) -> Option<Self> {
        if shape.is_empty() {
            return None;
        }
        let mut values = [0.0_f32; CURVE_POINTS];
        for (at, value) in values.iter_mut().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let t = at as f64 / (CURVE_POINTS - 1) as f64;
            #[allow(clippy::cast_possible_truncation)]
            let out = shape.value(t, false).clamp(-1.0, 1.0) as f32;
            *value = out;
        }
        Some(Self { values })
    }

    /// ⛔ The curve's output for `y` (held to `-1 ..= 1`), read between its two nearest points.
    /// ⚠ Per sample: a truncation, never `floor`.
    #[inline]
    #[must_use]
    pub fn map(&self, y: f64) -> f64 {
        if !y.is_finite() {
            return 0.0;
        }
        #[allow(clippy::cast_precision_loss)]
        let last = (CURVE_POINTS - 1) as f64;
        let at = (y.clamp(-1.0, 1.0) + 1.0) * 0.5 * last;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let first = (at as usize).min(CURVE_POINTS - 2);
        #[allow(clippy::cast_precision_loss)]
        let mix = at - first as f64;
        let (a, b) = (
            f64::from(self.values[first]),
            f64::from(self.values[first + 1]),
        );
        (b - a) * mix + a
    }
}

/// ⛔⛔ **The amplitude stage, a drawn Curve Map in it** — `curve` (the oscillator's slot's
/// drawing) replaces the fixed S-curve, faded in by the amount as the fixed one is; every other
/// warp, and a Curve Map with nothing drawn, is [`amplitude`]'s.
#[inline]
#[must_use]
pub fn amplitude_drawn(
    warp: Warp,
    y: f64,
    theta: f64,
    amount: f64,
    source: f64,
    curve: Option<&CurveTable>,
) -> f64 {
    match (warp, curve) {
        (Warp::CurveMap, Some(curve)) => (curve.map(y) - y) * amount.clamp(0.0, 1.0) + y,
        _ => amplitude(warp, y, theta, amount, source),
    }
}

// ── The filter stage ─────────────────────────────────────────────────────────────────

/// ⛔ **The filter warps' one-pole coefficient** at `amount` and `rate`: the low pass closes
/// from 20 kHz to 20 Hz, the high pass opens from 20 Hz to 20 kHz.
#[must_use]
pub fn filter_coefficient(warp: Warp, amount: f64, rate: f64) -> f64 {
    let amount = amount.clamp(0.0, 1.0);
    let travel = if warp == Warp::LowPass {
        1.0 - amount
    } else {
        amount
    };
    let cutoff = 20.0 * 1_000.0_f64.powf(travel);
    let nyquist_safe = cutoff.min(0.45 * rate.max(1.0));
    1.0 - (-core::f64::consts::TAU * nyquist_safe / rate.max(1.0)).exp()
}

/// ⛔ **The filter stage**: one sample through a one-pole held in `state`.
#[must_use]
pub fn filter(warp: Warp, y: f64, coefficient: f64, state: &mut f64) -> f64 {
    let low = (y - *state) * coefficient + *state;
    *state = if low.is_finite() { low } else { 0.0 };
    match warp {
        Warp::LowPass => *state,
        Warp::HighPass => y - *state,
        _ => y,
    }
}

#[cfg(test)]
mod tests {
    //! ⛔ **Each warp against its definition on a sine table.** The table is built and read as
    //! a voice reads it; the expected value is the warp's definition written out again here,
    //! from first principles, not by calling the function under test.

    use super::*;
    use crate::table::{build, Harmonics, Normalise, Wavetable};
    use crate::testing::TestFourier;
    use core::f64::consts::{PI, TAU};

    fn sine_table() -> Wavetable {
        build(
            &[Harmonics::sines(|h| if h == 1 { 1.0 } else { 0.0 })],
            Normalise::None,
            &mut TestFourier,
        )
    }

    /// The table read through `warp` at `theta`, the way the oscillator does it.
    fn warped(table: &Wavetable, warp: Warp, amount: f64, theta: f64, source: f64) -> f64 {
        let read = |t: f64| table.read(0, 0, 0, 0.0, t);
        let moved = phase(warp, theta, amount, source);
        let y = second_read(warp, moved, amount, read);
        amplitude(warp, y, theta, amount, source)
    }

    fn holds(warp: Warp, amount: f64, source: f64, definition: impl Fn(f64) -> f64) {
        let table = sine_table();
        for step in 0..400 {
            let theta = (f64::from(step) + 0.37) / 400.0;
            let got = warped(&table, warp, amount, theta, source);
            let want = definition(theta);
            assert!(
                (got - want).abs() < 2e-5,
                "{warp:?} at {amount} θ={theta}: {got} against {want}"
            );
        }
    }

    fn s(x: f64) -> f64 {
        (TAU * x).sin()
    }

    #[test]
    fn every_warp_has_a_name_and_a_place() {
        assert_eq!(NAMES.len(), Warp::ALL.len());
        for (index, warp) in Warp::ALL.iter().enumerate() {
            assert_eq!(Warp::from_index(index), *warp);
        }
        assert_eq!(Warp::from_index(999), Warp::Off);
        assert_eq!(Source::ALL.len(), crate::params::osc::WARP_SOURCES.len());
    }

    #[test]
    fn off_and_zero_amount_leave_the_table_alone() {
        holds(Warp::Off, 1.0, 0.3, s);
        for warp in [
            Warp::HardSync,
            Warp::BendIn,
            Warp::BendOut,
            Warp::BendBoth,
            Warp::PulseWidth,
            Warp::SkewLeft,
            Warp::SkewRight,
            Warp::SkewBoth,
            Warp::Mirror,
            Warp::OddEven,
            Warp::PhaseDistort,
            Warp::PhaseMod,
            Warp::AmpMod,
            Warp::RingMod,
            Warp::CurveMap,
            Warp::SineMap,
            Warp::FourfoldMap,
            Warp::ZeroSquare,
            Warp::Rectify,
            Warp::Flip,
            Warp::SplitMap,
        ] {
            holds(warp, 0.0, 0.7, s);
        }
    }

    #[test]
    fn hard_sync_reads_the_synced_phase_and_nothing_else() {
        // ⛔ D9: the synced output IS the table at frac(θ·ratio), with no step correction.
        holds(Warp::HardSync, 0.5, 0.0, |t| s((t * 4.0).fract()));
        holds(Warp::HardSync, 1.0, 0.0, |t| s((t * 16.0).fract()));
        // Soft sync: the same read under one half-sine window per cycle.
        holds(Warp::SoftSync, 0.5, 0.0, |t| {
            s((t * 4.0).fract()) * (PI * t).sin()
        });
        assert!((rate_factor(Warp::HardSync, 0.75) - 8.0).abs() < 1e-12);
    }

    #[test]
    fn the_sync_adds_nothing_at_its_reset() {
        // ⛔ D9 (US 7,589,272, a precaution): just before and just after each reset the output
        // is the plain synced read — no residual is inserted around the discontinuity.
        let table = sine_table();
        let ratio = sync_ratio(0.3);
        for reset in 1..4 {
            let at = f64::from(reset) / ratio;
            for side in [-1e-4, 1e-4] {
                let theta = at + side;
                let got = warped(&table, Warp::HardSync, 0.3, theta, 0.0);
                assert!((got - s((theta * ratio).fract())).abs() < 2e-5);
            }
        }
    }

    #[test]
    fn the_bends_follow_their_curve() {
        let curve = |x: f64, k: f64| x / (x + k * (1.0 - x));
        // Bend Out at full amount: slope 4 at the edges, ¼ at the centre.
        holds(Warp::BendOut, 1.0, 0.0, |t| {
            let u = 2.0 * t - 1.0;
            s(0.5 + 0.5 * curve(u.abs(), 4.0).copysign(u))
        });
        holds(Warp::BendIn, 1.0, 0.0, |t| {
            let u = 2.0 * t - 1.0;
            s(0.5 + 0.5 * curve(u.abs(), 0.25).copysign(u))
        });
        holds(Warp::BendBoth, 0.5, 0.0, |t| {
            let k = 2.5;
            if t < 0.5 {
                s(0.5 * curve(2.0 * t, 1.0 / k))
            } else {
                s(0.5 + 0.5 * curve(2.0 * t - 1.0, k))
            }
        });
    }

    #[test]
    fn pulse_width_squeezes_the_cycle_and_holds_the_rest() {
        holds(Warp::PulseWidth, 0.5, 0.0, |t| {
            let share = 1.0 - 0.95 * 0.5;
            if t < share {
                s(t / share)
            } else {
                0.0
            }
        });
    }

    #[test]
    fn the_skews_move_the_half_way_point() {
        let knee = 0.5 - 0.45 * 0.8;
        let piece = |t: f64, k: f64| {
            if t < k {
                0.5 * t / k
            } else {
                0.5 + 0.5 * (t - k) / (1.0 - k)
            }
        };
        holds(Warp::SkewLeft, 0.8, 0.0, |t| s(piece(t, knee)));
        holds(Warp::SkewRight, 0.8, 0.0, |t| s(piece(t, 1.0 - knee)));
        holds(Warp::SkewBoth, 0.8, 0.0, |t| {
            if t < 0.5 {
                s(0.5 * piece(2.0 * t, knee))
            } else {
                s(0.5 + 0.5 * piece(2.0 * t - 1.0, 1.0 - knee))
            }
        });
    }

    #[test]
    fn flip_turns_the_end_of_the_cycle_over() {
        holds(
            Warp::Flip,
            0.3,
            0.0,
            |t| if t >= 0.7 { -s(t) } else { s(t) },
        );
    }

    #[test]
    fn mirror_plays_the_table_there_and_back() {
        holds(Warp::Mirror, 1.0, 0.0, |t| {
            if t < 0.5 {
                s(2.0 * t)
            } else {
                s(2.0 - 2.0 * t)
            }
        });
        holds(Warp::Mirror, 0.25, 0.0, |t| {
            let m = if t < 0.5 {
                s(2.0 * t)
            } else {
                s(2.0 - 2.0 * t)
            };
            0.75 * s(t) + 0.25 * m
        });
    }

    #[test]
    fn the_remaps_bend_the_values() {
        holds(Warp::CurveMap, 1.0, 0.0, |t| {
            let y = s(t);
            0.5 * y * (3.0 - y * y)
        });
        holds(Warp::SplitMap, 1.0, 0.0, |t| {
            let y = s(t);
            if y >= 0.0 {
                y.powf(0.25)
            } else {
                -(-y).powf(4.0)
            }
        });
        holds(Warp::SineMap, 1.0, 0.0, |t| (PI * s(t)).sin());
        holds(Warp::FourfoldMap, 0.5, 0.0, |t| {
            0.5 * s(t) + 0.5 * (TAU * s(t)).sin()
        });
    }

    #[test]
    fn quantize_holds_each_step() {
        holds(Warp::Quantize, 1.0, 0.0, |t| s((t * 4.0).floor() / 4.0));
    }

    #[test]
    fn odd_even_takes_the_evens_then_the_odds() {
        // A sine is all odd: half way, nothing moves; at the end, the evens alone are silence.
        holds(Warp::OddEven, 0.5, 0.0, s);
        holds(Warp::OddEven, 1.0, 0.0, |_| 0.0);
        // ⚠ And on a table with an even harmonic, half way takes it out exactly.
        let table = build(
            &[Harmonics::sines(|h| match h {
                1 => 1.0,
                2 => 0.5,
                _ => 0.0,
            })],
            Normalise::None,
            &mut TestFourier,
        );
        for step in 0..50 {
            let theta = f64::from(step) / 50.0;
            let read = |t: f64| table.read(0, 0, 0, 0.0, t);
            let got = second_read(Warp::OddEven, theta, 0.5, read);
            assert!((got - s(theta)).abs() < 1e-5);
        }
    }

    #[test]
    fn phase_distortion_follows_its_formula() {
        holds(Warp::PhaseDistort, 1.0, 0.0, |t| {
            s(t - 0.9 * (TAU * t).sin() / TAU)
        });
    }

    #[test]
    fn phase_and_frequency_modulation_follow_the_source() {
        // PM: the phase moved by two cycles a full-scale source.
        holds(Warp::PhaseMod, 0.5, 0.4, |t| s(t + 0.4));
        holds(Warp::PhaseMod, 1.0, -0.25, |t| s(t - 0.5));
        // FM changes the step, not the read.
        assert!((increment(Warp::FmLinear, 0.01, 0.5, 0.5) - 0.01 * 2.0).abs() < 1e-15);
        assert!(increment(Warp::FmLinear, 0.01, 1.0, -1.0) == 0.0);
        assert!((increment(Warp::FmThroughZero, 0.01, 1.0, -1.0) + 0.03).abs() < 1e-15);
        assert!((increment(Warp::FmExponential, 0.01, 0.5, 0.5) - 0.02).abs() < 1e-15);
        assert!((increment(Warp::HardSync, 0.01, 1.0, 1.0) - 0.01).abs() < 1e-15);
    }

    #[test]
    fn amplitude_and_ring_modulation_multiply() {
        holds(Warp::AmpMod, 1.0, 0.2, |t| s(t) * 0.6);
        holds(Warp::RingMod, 1.0, -0.5, |t| -0.5 * s(t));
        holds(Warp::RingMod, 0.5, 0.0, |t| 0.5 * s(t));
    }

    #[test]
    fn the_distortions_follow_their_curves() {
        let g = 1.0 + 15.0 * 0.4;
        holds(Warp::SoftClip, 0.4, 0.0, |t| (g * s(t)).tanh() / g.tanh());
        holds(Warp::HardClip, 0.4, 0.0, |t| (g * s(t)).clamp(-1.0, 1.0));
        holds(Warp::SineFold, 0.4, 0.0, |t| (0.5 * PI * g * s(t)).sin());
        holds(Warp::ArcShaper, 0.4, 0.0, |t| (g * s(t)).atan() / g.atan());
        holds(Warp::Rectify, 1.0, 0.0, |t| s(t).abs());
        holds(Warp::ZeroSquare, 1.0, 0.0, |t| s(t) * s(t).abs());
        holds(Warp::LinearFold, 0.4, 0.0, |t| {
            let x = g * s(t);
            1.0 - (((x + 1.0).rem_euclid(4.0)) - 2.0).abs()
        });
        // ⚠ Every distortion keeps a full-scale sine inside ±2, at every drive.
        for warp in Warp::ALL {
            if matches!(warp.stage(), Stage::Amplitude) && !warp.takes_source() {
                for amount in [0.0, 0.5, 1.0] {
                    for step in 0..100 {
                        let y = s(f64::from(step) / 100.0);
                        let out = amplitude(warp, y, 0.3, amount, 0.0);
                        assert!(
                            out.is_finite() && out.abs() <= 2.0,
                            "{warp:?} {amount} {out}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_filter_warps_pass_and_stop_where_they_say() {
        let rate = 48_000.0;
        let through = |warp: Warp, amount: f64, freq: f64| {
            let coefficient = filter_coefficient(warp, amount, rate);
            let mut state = 0.0;
            let mut peak = 0.0_f64;
            for n in 0..48_000 {
                let x = (TAU * freq * f64::from(n) / rate).sin();
                let y = filter(warp, x, coefficient, &mut state);
                if n > 24_000 {
                    peak = peak.max(y.abs());
                }
            }
            peak
        };
        assert!(through(Warp::LowPass, 0.0, 1_000.0) > 0.99);
        assert!(through(Warp::LowPass, 1.0, 5_000.0) < 0.01);
        assert!(through(Warp::HighPass, 0.0, 1_000.0) > 0.99);
        assert!(through(Warp::HighPass, 1.0, 200.0) < 0.05);
    }

    #[test]
    fn a_non_finite_source_is_silence_not_poison() {
        assert!(phase(Warp::PhaseMod, 0.3, 1.0, f64::NAN).is_finite());
        assert!(increment(Warp::FmExponential, 0.01, 1.0, f64::INFINITY).is_finite());
        assert!(amplitude(Warp::RingMod, 0.5, 0.2, 1.0, f64::NAN).is_finite());
    }

    /// ⛔⛔ **A drawn Curve Map is the drawing** (TASK-674): its table passes through the drawn
    /// points, the warp at full amount is the table and at none the plain read; with nothing
    /// drawn it is the fixed S-curve, bit for bit; every other warp ignores a drawing.
    #[test]
    fn a_drawn_curve_map_is_its_drawing() {
        use crate::modulation::shape::{Point, Shape};
        // A fold: −1 → 0.5, 0 → −1, 1 → 1 — nothing the S-curve could be.
        let shape = Shape::new(vec![
            Point::at(0.0, 0.5),
            Point::at(0.5, -1.0),
            Point::at(1.0, 1.0),
        ])
        .expect("sound");
        let curve = CurveTable::from_shape(&shape).expect("drawn");
        assert!(CurveTable::from_shape(&Shape::default()).is_none());
        for (y, want) in [
            (-1.0, 0.5),
            (0.0, -1.0),
            (1.0, 1.0),
            (0.5, 0.0),
            (-0.5, -0.25),
        ] {
            let got = amplitude_drawn(Warp::CurveMap, y, 0.3, 1.0, 0.0, Some(&curve));
            assert!((got - want).abs() < 1e-6, "{y}: {got} against {want}");
        }
        // Held past its ends, and silence for a sample that is no number.
        assert!((curve.map(4.0) - 1.0).abs() < 1e-9);
        assert!(curve.map(f64::NAN).abs() < 1e-12);
        // The amount fades it in.
        let half = amplitude_drawn(Warp::CurveMap, 0.0, 0.3, 0.5, 0.0, Some(&curve));
        assert!((half + 0.5).abs() < 1e-6);
        assert!(
            (amplitude_drawn(Warp::CurveMap, 0.3, 0.3, 0.0, 0.0, Some(&curve)) - 0.3).abs() < 1e-12
        );
        // Nothing drawn: the fixed S-curve, exactly.
        for step in 0..50 {
            let y = f64::from(step) / 25.0 - 1.0;
            assert_eq!(
                amplitude_drawn(Warp::CurveMap, y, 0.3, 0.7, 0.0, None).to_bits(),
                amplitude(Warp::CurveMap, y, 0.3, 0.7, 0.0).to_bits()
            );
            assert_eq!(
                amplitude_drawn(Warp::Tube, y, 0.3, 0.7, 0.0, Some(&curve)).to_bits(),
                amplitude(Warp::Tube, y, 0.3, 0.7, 0.0).to_bits()
            );
        }
    }
}
