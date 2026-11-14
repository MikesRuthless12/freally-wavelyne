//! ⛔⛔ **`Wavelyne Delay`'s six filters in the feedback** (TASK-642): low-, high- and
//! band-pass that saturate and self-oscillate in eleven styles (ten with a character, one
//! clean), or a clean bell, shelf or notch — each with its frequency, gain, Q, slope and a pan
//! that puts the left and right centres apart; run in series, in parallel, or odd filters on
//! line one and even on line two.
//!
//! ▶ **The resonant three are a state-variable filter with the saturation INSIDE it** — on the
//! band-pass integrator, the state the resonance goes round — so a style pushed past its
//! damping oscillates at a level the curve sets rather than blowing up, the way `Wavelyne
//! Filter` does it (its module note). A style is a curve, how hard the integrator is driven into
//! it, how far its resonance can be pushed past zero damping, and a bias for the even
//! harmonics. ⚠ Zavalishin's topology-preserving transform, published freely (the patents
//! check's prior art for every resonant filter in the crate).
//!
//! ⚠ **The clean four are the crate's own state-variable bands** (`filter::Svf`), so a bell here
//! is a bell anywhere in Wavelyne.

use crate::filter::{flush_denormal, Band, Coefficients, Shape, Svf};

/// How many filters.
pub(super) const FILTERS: usize = 6;

/// ⛔ The Filter Type choices.
pub(crate) const TYPES: &[&str] = &[
    "Off",
    "Low Pass",
    "High Pass",
    "Band Pass",
    "Bell",
    "Low Shelf",
    "High Shelf",
    "Notch",
];

/// ⛔ The Filter Style choices: one clean, then ten with a character, every name ours.
pub(crate) const STYLES: &[&str] = &[
    "Clean", "Smooth", "Warm", "Sharp", "Hollow", "Thick", "Gritty", "Biting", "Round", "Scream",
    "Glass",
];

/// ⛔ The Filter Slope choices.
pub(crate) const SLOPES: &[&str] = &["6 dB/oct", "12 dB/oct", "24 dB/oct"];

/// ⛔ The Filter Routing choices.
pub(crate) const ROUTINGS: &[&str] = &["Serial", "Parallel", "Per Channel"];

/// How a style's curve bends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Curve {
    /// No curve: the linear filter.
    Linear,
    /// `tanh`.
    Tanh,
    /// `x / (1 + |x|)`: a softer knee, a longer tail of harmonics.
    Soft,
    /// A hard clip.
    Hard,
    /// A cubic, `x − x³/3` to its peak, then flat.
    Cubic,
}

impl Curve {
    /// ⛔ The curve at `x`, unity slope at zero.
    fn at(self, x: f64) -> f64 {
        match self {
            Self::Linear => x,
            Self::Tanh => x.tanh(),
            Self::Soft => x / (1.0 + x.abs()),
            Self::Hard => x.clamp(-1.0, 1.0),
            Self::Cubic => {
                let x = x.clamp(-1.5, 1.5);
                x - x * x * x * 4.0 / 27.0
            }
        }
    }
}

/// ⛔ **One style**: its curve, how hard the band-pass integrator is driven into it, how far the
/// resonance is pushed past zero damping at the top of Q, a bias (even harmonics), and how
/// hard the input is driven.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Style {
    /// The curve.
    curve: Curve,
    /// The integrator's drive into the curve.
    drive: f64,
    /// The damping taken off at the top of the Q control (past zero: self-oscillation).
    push: f64,
    /// The curve's bias.
    bias: f64,
    /// The input's drive into the curve (one is none).
    input: f64,
}

/// ⛔ **The eleven styles**, the Filter Style selector's order.
const STYLE_TABLE: [Style; 11] = [
    // Clean: linear, never past its damping.
    Style {
        curve: Curve::Linear,
        drive: 1.0,
        push: 0.0,
        bias: 0.0,
        input: 1.0,
    },
    // Smooth: a gentle tanh, a slow self-oscillation.
    Style {
        curve: Curve::Tanh,
        drive: 0.5,
        push: 0.03,
        bias: 0.0,
        input: 1.0,
    },
    // Warm: tanh with a bias, its even harmonics.
    Style {
        curve: Curve::Tanh,
        drive: 1.0,
        push: 0.04,
        bias: 0.2,
        input: 1.5,
    },
    // Sharp: a hard clip on the resonance.
    Style {
        curve: Curve::Hard,
        drive: 1.0,
        push: 0.05,
        bias: 0.0,
        input: 1.0,
    },
    // Hollow: a soft knee, little push: a thin, nasal peak.
    Style {
        curve: Curve::Soft,
        drive: 2.0,
        push: 0.01,
        bias: 0.0,
        input: 1.0,
    },
    // Thick: the input driven hard, a round resonance.
    Style {
        curve: Curve::Tanh,
        drive: 0.8,
        push: 0.03,
        bias: 0.05,
        input: 3.0,
    },
    // Gritty: a biased hard clip.
    Style {
        curve: Curve::Hard,
        drive: 1.5,
        push: 0.06,
        bias: 0.3,
        input: 2.0,
    },
    // Biting: tanh driven hard, pushed far: a screaming peak.
    Style {
        curve: Curve::Tanh,
        drive: 2.5,
        push: 0.1,
        bias: 0.0,
        input: 1.0,
    },
    // Round: the cubic, a smooth top.
    Style {
        curve: Curve::Cubic,
        drive: 1.0,
        push: 0.04,
        bias: 0.0,
        input: 1.2,
    },
    // Scream: everything up.
    Style {
        curve: Curve::Hard,
        drive: 3.0,
        push: 0.15,
        bias: 0.1,
        input: 4.0,
    },
    // Glass: the soft knee pushed: a bright, glassy ring.
    Style {
        curve: Curve::Soft,
        drive: 0.7,
        push: 0.08,
        bias: 0.0,
        input: 1.0,
    },
];

/// ⛔ **A style's curve on `x`** (its bias taken back out, unity slope at zero, scaled so the
/// integrator's level is what the curve bends).
fn bend(style: &Style, x: f64) -> f64 {
    if style.curve == Curve::Linear {
        return x;
    }
    let drive = style.drive.max(1e-6);
    let bias = style.bias;
    let slope = match style.curve {
        Curve::Tanh => 1.0 - bias.tanh().powi(2),
        Curve::Soft => 1.0 / (1.0 + bias.abs()).powi(2),
        _ => 1.0,
    };
    (style.curve.at(x * drive + bias) - style.curve.at(bias)) / (drive * slope.max(1e-6))
}

/// The kind of filter a slot runs this block.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// Nothing.
    Off,
    /// A resonant pass: 0 low, 1 high, 2 band.
    Pass(usize),
    /// A clean band through the crate's state-variable filter.
    Clean,
}

/// ⛔ **What one filter does this block, for one line.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct FilterSet {
    /// What it is.
    kind: Kind,
    /// Its style.
    style: Style,
    /// The prewarped frequency.
    g: f64,
    /// The damping (may go under zero: self-oscillation).
    r: f64,
    /// How many state-variable sections (one is 12 dB/oct, two 24) — zero is a 6 dB one-pole.
    sections: usize,
    /// A clean band's coefficients.
    clean: Coefficients,
}

impl Default for FilterSet {
    fn default() -> Self {
        Self {
            kind: Kind::Off,
            style: STYLE_TABLE[0],
            g: 0.0,
            r: 1.0,
            sections: 1,
            clean: Coefficients::default(),
        }
    }
}

/// ⛔ **One filter's controls as read this block.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct FilterControls {
    /// The Type choice.
    pub(super) kind: usize,
    /// The Style choice.
    pub(super) style: usize,
    /// Hertz.
    pub(super) frequency: f64,
    /// Decibels.
    pub(super) gain_db: f64,
    /// Q.
    pub(super) q: f64,
    /// The Slope choice.
    pub(super) slope: usize,
    /// The Stereo, semitones: line one's centre half of it down, line two's half up.
    pub(super) stereo: f64,
}

/// The Q control's top: where a style's push is all there.
pub(crate) const MAX_Q: f64 = 40.0;

impl FilterSet {
    /// ⛔ **Solved for `line` (0 or 1) at `rate`.** `muted`: the self-oscillation held back
    /// (the input has gone quiet and Oscillation Mute is on).
    pub(super) fn solve(controls: &FilterControls, line: usize, rate: f64, muted: bool) -> Self {
        let kind = match controls.kind {
            1 => Kind::Pass(0),
            2 => Kind::Pass(1),
            3 => Kind::Pass(2),
            4..=7 => Kind::Clean,
            _ => Kind::Off,
        };
        if kind == Kind::Off {
            return Self::default();
        }
        // ⛔ The Stereo: the two lines' centres moved apart, half the interval each way.
        let side = if line == 0 { -1.0 } else { 1.0 };
        let frequency =
            (controls.frequency * (side * controls.stereo / 24.0).exp2()).clamp(10.0, rate * 0.45);
        let q = controls.q.clamp(0.1, MAX_Q);
        let style = STYLE_TABLE
            .get(controls.style)
            .copied()
            .unwrap_or(STYLE_TABLE[0]);
        let g = (core::f64::consts::PI * frequency / rate).tan();
        // ⛔ The damping, pushed past zero by the style as Q nears its top.
        let push = if muted {
            0.0
        } else {
            style.push * (q / MAX_Q).powi(2)
        };
        let r = (0.5 / q - push).max(if muted { 0.05 } else { -0.2 });
        let clean = match controls.kind {
            4 => Band::bell(frequency, q, controls.gain_db).coefficients(rate),
            5 => Band::low_shelf(frequency, q.min(2.0), controls.gain_db).coefficients(rate),
            6 => Band::high_shelf(frequency, q.min(2.0), controls.gain_db).coefficients(rate),
            7 => Band {
                shape: Shape::Notch,
                freq_hz: frequency,
                q,
                gain_db: 0.0,
            }
            .coefficients(rate),
            _ => Coefficients::default(),
        };
        Self {
            kind,
            style,
            g,
            r,
            sections: controls.slope.min(2),
            clean,
        }
    }

    /// Whether it does anything.
    pub(super) fn active(&self) -> bool {
        self.kind != Kind::Off
    }
}

/// ⛔ **One filter's memory, one line.**
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct FilterState {
    /// Two state-variable sections' integrators.
    svf: [[f64; 2]; 2],
    /// The one-pole's state.
    pole: f64,
    /// The clean band.
    clean: Svf,
    /// The coefficients the clean band was last given.
    given: Option<Coefficients>,
}

impl FilterState {
    /// Empty it.
    pub(super) fn reset(&mut self) {
        self.svf = [[0.0; 2]; 2];
        self.pole = 0.0;
        self.clean.reset();
    }

    /// ⛔ **One section of the resonant state-variable filter**: `(low, band, high)`.
    fn section(state: &mut [f64; 2], x: f64, g: f64, r: f64, style: &Style) -> (f64, f64, f64) {
        let [s1, s2] = *state;
        let h = 1.0 / (2.0 * r).mul_add(g, g.mul_add(g, 1.0)).max(1e-9);
        let high = (x - 2.0f64.mul_add(r, g) * s1 - s2) * h;
        let v1 = g * high;
        let band = v1 + s1;
        let v2 = g * band;
        let low = v2 + s2;
        // ⛔ The saturation on the band-pass integrator: the state the resonance goes round.
        let next1 = bend(style, band + v1);
        let next2 = low + v2;
        let held = |value: f64| {
            if value.is_finite() {
                flush_denormal(value.clamp(-8.0, 8.0))
            } else {
                0.0
            }
        };
        *state = [held(next1), held(next2)];
        (low, band, high)
    }

    /// ⛔ **One sample through.**
    pub(super) fn process(&mut self, x: f64, set: &FilterSet) -> f64 {
        match set.kind {
            Kind::Off => x,
            Kind::Clean => {
                if self.given != Some(set.clean) {
                    self.clean.set_coefficients(set.clean);
                    self.given = Some(set.clean);
                }
                self.clean.process(x)
            }
            Kind::Pass(which) => {
                let style = &set.style;
                let driven = if style.input > 1.0 && style.curve != Curve::Linear {
                    bend(
                        &Style {
                            drive: style.input,
                            ..*style
                        },
                        x,
                    )
                } else {
                    x
                };
                if set.sections == 0 && which != 2 {
                    // ⚠ 6 dB/oct: a one-pole (a band-pass is 6 dB/oct a side already, so it
                    // stays the second-order band).
                    let v = (driven - self.pole) * set.g / (1.0 + set.g);
                    let low = v + self.pole;
                    self.pole = flush_denormal(low + v);
                    return if which == 0 { low } else { driven - low };
                }
                let pick = |(low, band, high): (f64, f64, f64), r: f64| match which {
                    0 => low,
                    1 => high,
                    // ⚠ The band normalised to unity at its centre.
                    _ => band * 2.0 * r.max(0.05),
                };
                if set.sections < 2 {
                    return pick(
                        Self::section(&mut self.svf[0], driven, set.g, set.r, style),
                        set.r,
                    );
                }
                // ⚠ 24 dB/oct: a plain section first (a fourth-order Butterworth's low-Q half),
                // then the resonant one.
                let plain = Style {
                    curve: Curve::Linear,
                    ..*style
                };
                let first = Self::section(&mut self.svf[0], driven, set.g, 0.5 / 0.541, &plain);
                let into = pick(first, 0.5 / 0.541);
                pick(
                    Self::section(&mut self.svf[1], into, set.g, set.r, style),
                    set.r,
                )
            }
        }
    }
}
