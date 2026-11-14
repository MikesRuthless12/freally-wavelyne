//! ⛔⛔ **Triode gain stages from the tube's own equations** (TASK-648).
//!
//! ▶ A stage is a triode with a plate resistor to its supply and a resistor in its cathode,
//! and what it does to a grid voltage is found by solving that circuit: the plate current
//! from the published four-constant triode model (N. Koren, *Improved VT models for SPICE
//! simulations*, 1996, generic constants for a high-, medium- and low-µ dual triode), the
//! load line through the plate resistor, the cathode resistor's bias (held by its bypass
//! capacitor, or feeding back when it is unbypassed), and the grid drawing current once it
//! goes positive, through the grid stopper. Solved once per stage kind, the first time
//! anything asks ([`curve`]), into a table of the stage's transfer curve and its
//! antiderivative.
//!
//! ⛔ **No amplifier is measured, captured or matched** (the standing rule, D8's note): the
//! curves come from component values and the tube equation, and nothing else.
//!
//! ▶ **The audio** reads the table with first-order antiderivative anti-aliasing: each
//! output is the curve's mean between the last input and this one, `(F(x) − F(x₋₁)) /
//! (x − x₋₁)`, exact for the piecewise-linear curve the table holds (its antiderivative is
//! piecewise quadratic). ⚠ Never allocates: the tables are built off the audio thread, once
//! per process, and only read afterwards.

use std::sync::OnceLock;

/// A triode's four constants and its µ (Koren's model).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Triode {
    /// Amplification factor.
    pub(crate) mu: f64,
    /// The plate current's exponent.
    pub(crate) x: f64,
    /// Its scale.
    pub(crate) kg1: f64,
    /// The knee's sharpness.
    pub(crate) kp: f64,
    /// The plate voltage's weight in the knee.
    pub(crate) kvb: f64,
}

/// A high-µ dual triode, the preamp tube of nearly every guitar amplifier.
pub(crate) const HIGH_MU: Triode = Triode {
    mu: 100.0,
    x: 1.4,
    kg1: 1060.0,
    kp: 600.0,
    kvb: 300.0,
};

/// A medium-µ dual triode: less gain, more headroom.
pub(crate) const MEDIUM_MU: Triode = Triode {
    mu: 60.0,
    x: 1.35,
    kg1: 460.0,
    kp: 300.0,
    kvb: 300.0,
};

/// A low-µ dual triode: the clean, stiff one.
pub(crate) const LOW_MU: Triode = Triode {
    mu: 21.5,
    x: 1.3,
    kg1: 1180.0,
    kp: 84.0,
    kvb: 300.0,
};

impl Triode {
    /// ⛔ **The plate current**, amperes, for a grid `vgk` and a plate `vpk` volts above the
    /// cathode: `E₁ = (V_pk/K_p)·ln(1 + e^{K_p(1/µ + V_gk/√(K_vb + V_pk²))})`, `I_p =
    /// 2·E₁^X / K_g1` (zero once `E₁` is not positive).
    pub(crate) fn plate_current(&self, vgk: f64, vpk: f64) -> f64 {
        if vpk <= 0.0 {
            return 0.0;
        }
        let inner = self.kp * (1.0 / self.mu + vgk / (self.kvb + vpk * vpk).sqrt());
        // ⚠ ln(1 + eᵘ), without overflowing for a large u.
        let soft = if inner > 40.0 {
            inner
        } else {
            inner.exp().ln_1p()
        };
        let e1 = vpk / self.kp * soft;
        if e1 <= 0.0 {
            0.0
        } else {
            2.0 * e1.powf(self.x) / self.kg1
        }
    }
}

/// ⛔ **One kind of stage**: a tube and the parts round it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct StageKind {
    /// The tube.
    pub(crate) tube: Triode,
    /// The supply, volts.
    pub(crate) b_plus: f64,
    /// The plate resistor, ohms.
    pub(crate) plate_ohms: f64,
    /// The cathode resistor, ohms.
    pub(crate) cathode_ohms: f64,
    /// Whether a capacitor holds the cathode still (full gain); an unbypassed cathode
    /// feeds back, the cold clipper of a high-gain preamp.
    pub(crate) bypassed: bool,
    /// What the grid's current flows through once it conducts: the grid stopper and the
    /// stage before it, ohms.
    pub(crate) grid_ohms: f64,
    /// The stage's input capacitance with the Miller effect, farads.
    pub(crate) miller_farads: f64,
    /// The plate's output resistance, ohms (`r_p ∥ R_L`): what drives the next network.
    pub(crate) out_ohms: f64,
}

/// The grid's current once it is positive: `K·V_gk^1.5` amperes (a diode's three-halves
/// law).
const GRID_K: f64 = 2.5e-4;

/// The kinds of stage the models are built from, by index.
pub(crate) const KINDS: [StageKind; 6] = [
    // 0 — the standard gain stage: high-µ, 100 kΩ plate, 1.5 kΩ cathode, bypassed.
    StageKind {
        tube: HIGH_MU,
        b_plus: 300.0,
        plate_ohms: 100e3,
        cathode_ohms: 1.5e3,
        bypassed: true,
        grid_ohms: 100e3,
        miller_farads: 105e-12,
        out_ohms: 38e3,
    },
    // 1 — biased hot (a smaller cathode resistor): more gain, clips more evenly.
    StageKind {
        tube: HIGH_MU,
        b_plus: 300.0,
        plate_ohms: 100e3,
        cathode_ohms: 820.0,
        bypassed: true,
        grid_ohms: 100e3,
        miller_farads: 110e-12,
        out_ohms: 36e3,
    },
    // 2 — the cold clipper: a large, unbypassed cathode resistor; it cuts off early and
    // clips hard on one side.
    StageKind {
        tube: HIGH_MU,
        b_plus: 300.0,
        plate_ohms: 100e3,
        cathode_ohms: 10e3,
        bypassed: false,
        grid_ohms: 470e3,
        miller_farads: 40e-12,
        out_ohms: 60e3,
    },
    // 3 — starved: a low supply and a large plate resistor; it breaks up early.
    StageKind {
        tube: HIGH_MU,
        b_plus: 230.0,
        plate_ohms: 220e3,
        cathode_ohms: 2.7e3,
        bypassed: true,
        grid_ohms: 100e3,
        miller_farads: 115e-12,
        out_ohms: 58e3,
    },
    // 4 — medium-µ: less gain, a wider clean window.
    StageKind {
        tube: MEDIUM_MU,
        b_plus: 300.0,
        plate_ohms: 100e3,
        cathode_ohms: 1.0e3,
        bypassed: true,
        grid_ohms: 68e3,
        miller_farads: 60e-12,
        out_ohms: 13e3,
    },
    // 5 — low-µ: the stiff, clean stage.
    StageKind {
        tube: LOW_MU,
        b_plus: 300.0,
        plate_ohms: 47e3,
        cathode_ohms: 1.5e3,
        bypassed: true,
        grid_ohms: 68e3,
        miller_farads: 28e-12,
        out_ohms: 6.6e3,
    },
];

/// How many points each table holds.
const POINTS: usize = 4096;
/// The highest grid voltage a table reaches; past it the curve is carried on at its last
/// slope (the grid's own current has the stage nearly flat there).
const TOP_VOLTS: f64 = 60.0;
/// Bisection steps per solve: a 300 V bracket to under a nanovolt.
const STEPS: usize = 44;

/// ⛔ **One stage's transfer curve**, tabulated: the plate's swing from rest (volts,
/// inverting) for a grid voltage, and its antiderivative.
#[derive(Debug)]
pub(crate) struct Curve {
    lo: f64,
    step: f64,
    inv_step: f64,
    out: Vec<f64>,
    area: Vec<f64>,
    /// The table's own answer for a grid at rest — taken off every output, so silence in
    /// is exact silence out.
    rest: f64,
    /// The small-signal gain at rest (negative: the stage inverts).
    gain: f64,
}

/// Solve `f(x) = 0` for an increasing `f` on `[lo, hi]`.
fn rising_root(mut lo: f64, mut hi: f64, f: impl Fn(f64) -> f64) -> f64 {
    for _ in 0..STEPS {
        let mid = 0.5 * (lo + hi);
        if f(mid) > 0.0 {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    0.5 * (lo + hi)
}

impl Curve {
    /// ⛔ **Solve the stage** at every grid voltage the table holds. Off the audio thread.
    fn build(kind: &StageKind) -> Self {
        let tube = kind.tube;
        let (b, rl, rk) = (kind.b_plus, kind.plate_ohms, kind.cathode_ohms);
        // The operating point: the grid at 0 V, the cathode at I·R_k.
        let max_current = b / (rl + rk);
        let quiescent = rising_root(0.0, max_current, |i| {
            i - tube.plate_current(-i * rk, b - i * (rl + rk))
        });
        let vk_rest = quiescent * rk;
        let vp_rest = b - quiescent * rl;
        // The grid, once it conducts: v = v_g + R·K·(v_g − V_k)^1.5.
        let grid = |v: f64| -> f64 {
            if v <= vk_rest {
                return v;
            }
            rising_root(vk_rest, v, |vg| {
                vg + kind.grid_ohms * GRID_K * (vg - vk_rest).max(0.0).powf(1.5) - v
            })
        };
        let plate = |v: f64| -> f64 {
            let vg = grid(v);
            if kind.bypassed {
                let vgk = vg - vk_rest;
                rising_root(vk_rest, b, |vp| {
                    tube.plate_current(vgk, vp - vk_rest) - (b - vp) / rl
                })
            } else {
                let i = rising_root(0.0, max_current, |i| {
                    i - tube.plate_current(vg - i * rk, b - i * (rl + rk))
                });
                b - i * rl
            }
        };
        let cutoff = b / tube.mu + vk_rest;
        let lo = -2.0 * cutoff;
        #[allow(clippy::cast_precision_loss)]
        let step = (TOP_VOLTS - lo) / (POINTS - 1) as f64;
        #[allow(clippy::cast_precision_loss)]
        let out: Vec<f64> = (0..POINTS)
            .map(|i| plate(lo + step * i as f64) - vp_rest)
            .collect();
        let mut area = Vec::with_capacity(POINTS);
        let mut sum = 0.0;
        area.push(0.0);
        for pair in out.windows(2) {
            sum += 0.5 * (pair[0] + pair[1]) * step;
            area.push(sum);
        }
        let mut curve = Self {
            lo,
            step,
            inv_step: 1.0 / step,
            out,
            area,
            rest: 0.0,
            gain: 0.0,
        };
        // ⚠ The antiderivative measured from a grid at rest, so its numbers stay small
        // where the signal lives.
        let at_zero = curve.area_at(0.0);
        for a in &mut curve.area {
            *a -= at_zero;
        }
        curve.rest = curve.value(0.0);
        let h = 1e-3;
        curve.gain = (curve.value(h) - curve.value(-h)) / (2.0 * h);
        curve
    }

    /// Where `x` falls: the point below it and how far past.
    #[inline]
    fn locate(&self, x: f64) -> (usize, f64) {
        let position = (x - self.lo) * self.inv_step;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let index = (position as usize).min(POINTS - 2);
        #[allow(clippy::cast_precision_loss)]
        let past = x - (self.lo + self.step * index as f64);
        (index, past)
    }

    /// The curve at `x` (the plate's swing, volts): linear between points, flat below the
    /// table (cut off), carried on at its last slope above it.
    #[inline]
    pub(crate) fn value(&self, x: f64) -> f64 {
        if x <= self.lo {
            return self.out[0];
        }
        let (i, d) = self.locate(x);
        let slope = (self.out[i + 1] - self.out[i]) * self.inv_step;
        self.out[i] + slope * d
    }

    /// Its antiderivative at `x`: exact for the piecewise-linear curve.
    #[inline]
    fn area_at(&self, x: f64) -> f64 {
        if x <= self.lo {
            return self.area[0] + self.out[0] * (x - self.lo);
        }
        let (i, d) = self.locate(x);
        let slope = (self.out[i + 1] - self.out[i]) * self.inv_step;
        self.area[i] + self.out[i] * d + 0.5 * slope * d * d
    }

    /// The small-signal gain at rest.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn gain(&self) -> f64 {
        self.gain
    }

    /// The plate's swing when the grid is driven far negative: the tube cut off.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn cut_off(&self) -> f64 {
        self.out[0] - self.rest
    }
}

/// ⛔ **Every kind's curve**, solved the first time anything asks and shared after — never
/// on the audio thread (each [`crate::head::Head`] asks when it is built).
pub(crate) fn curve(kind: usize) -> &'static Curve {
    static CURVES: OnceLock<Vec<Curve>> = OnceLock::new();
    let curves = CURVES.get_or_init(|| KINDS.iter().map(Curve::build).collect());
    &curves[kind.min(KINDS.len() - 1)]
}

/// Below this step between two inputs the mean is taken at their midpoint.
const STEP_FLOOR: f64 = 1e-9;

/// ⛔ **A stage, running**: the curve read with antiderivative anti-aliasing.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stage {
    curve: &'static Curve,
    last_x: f64,
    last_area: f64,
}

impl Stage {
    /// A stage of `kind`, at rest.
    pub(crate) fn new(kind: usize) -> Self {
        let curve = curve(kind);
        Self {
            curve,
            last_x: 0.0,
            last_area: curve.area_at(0.0),
        }
    }

    /// Back to rest.
    pub(crate) fn reset(&mut self) {
        self.last_x = 0.0;
        self.last_area = self.curve.area_at(0.0);
    }

    /// One sample: the plate's swing from rest, in volts, for a grid at `x` volts.
    #[inline]
    pub(crate) fn tick(&mut self, x: f64) -> f64 {
        let area = self.curve.area_at(x);
        let dx = x - self.last_x;
        let y = if dx.abs() > STEP_FLOOR {
            (area - self.last_area) / dx
        } else {
            self.curve.value(0.5 * (x + self.last_x))
        };
        self.last_x = x;
        self.last_area = area;
        y - self.curve.rest
    }

    /// Its curve.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn curve(&self) -> &'static Curve {
        self.curve
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_operating_point_is_a_real_tubes() {
        // ⛔ The standard stage idles near a milliampere with its plate a little over half
        // the supply, as a high-µ triode on a 100 kΩ load does — computed, not assumed.
        let kind = KINDS[0];
        let tube = kind.tube;
        let i = rising_root(0.0, 300.0 / 101.5e3, |i| {
            i - tube.plate_current(-i * 1.5e3, 300.0 - i * 101.5e3)
        });
        assert!((0.5e-3..1.5e-3).contains(&i), "it idles at {} mA", i * 1e3);
        let vp = 300.0 - i * 100e3;
        assert!((150.0..250.0).contains(&vp), "its plate sits at {vp} V");
    }

    #[test]
    fn the_small_signal_gain_is_the_circuits() {
        // ⛔⛔ The table's slope at rest against the circuit's own small-signal gain,
        // `−g_m·(r_p ∥ R_L)`, with `g_m` and `r_p` taken from the tube equation by finite
        // differences at the operating point. Two computations, one answer, within 2 %.
        for (index, kind) in KINDS.iter().enumerate().filter(|(_, kind)| kind.bypassed) {
            let tube = kind.tube;
            let (b, rl, rk) = (kind.b_plus, kind.plate_ohms, kind.cathode_ohms);
            let i = rising_root(0.0, b / (rl + rk), |i| {
                i - tube.plate_current(-i * rk, b - i * (rl + rk))
            });
            let (vgk, vpk) = (-i * rk, b - i * rl - i * rk);
            let h = 1e-4;
            let gm = (tube.plate_current(vgk + h, vpk) - tube.plate_current(vgk - h, vpk)) / (2.0 * h);
            let gp = (tube.plate_current(vgk, vpk + h) - tube.plate_current(vgk, vpk - h)) / (2.0 * h);
            let rp = 1.0 / gp;
            let want = -gm * rp * rl / (rp + rl);
            let got = curve(index).gain();
            assert!(
                ((got - want) / want).abs() < 0.02,
                "kind {index}: the table's gain is {got:.2}, the circuit's {want:.2}"
            );
        }
        // ⚠ And it is a gain: the standard stage amplifies by tens.
        assert!(curve(0).gain() < -30.0);
    }

    #[test]
    fn a_stage_cuts_off_on_one_side_and_saturates_on_the_other() {
        // ⛔ The even harmonics of a tube amp come from here: driven negative, the tube
        // cuts off and its plate rises to the supply; driven positive, the grid conducts
        // and the plate bottoms out — two different limits, so the clip is asymmetric.
        let curve = curve(0);
        let up = curve.cut_off();
        let down = curve.value(40.0) - curve.value(0.0);
        assert!(up > 50.0, "cut off, the plate rose {up} V");
        assert!(down < -50.0, "driven hard, the plate fell {down} V");
        assert!((up + down).abs() > 5.0, "the two sides clip alike: {up} and {down}");
        // Flat past cutoff.
        assert!((curve.value(-30.0) - curve.value(-20.0)).abs() < 1e-9);
    }

    #[test]
    fn silence_in_is_exact_silence_out() {
        for kind in 0..KINDS.len() {
            let mut stage = Stage::new(kind);
            for _ in 0..64 {
                assert_eq!(stage.tick(0.0), 0.0, "kind {kind}");
            }
        }
    }

    #[test]
    fn the_mean_is_the_curves_mean() {
        // ⚠ Antiderivative anti-aliasing: one output is the curve's mean across the step,
        // so a ramp from 0 to 1 V answers the curve's integral over it.
        let mut stage = Stage::new(0);
        let _ = stage.tick(0.0);
        let y = stage.tick(1.0);
        let n = 10_000;
        #[allow(clippy::cast_precision_loss)]
        let mean = (0..n)
            .map(|i| stage.curve().value((i as f64 + 0.5) / n as f64) - stage.curve().rest)
            .sum::<f64>()
            / n as f64;
        assert!((y - mean).abs() < 1e-3 * mean.abs().max(1.0), "{y} against {mean}");
    }
}
