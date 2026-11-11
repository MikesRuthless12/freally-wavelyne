//! ⛔⛔ **THE DISPERSION CURVE, AND THE STAGES THAT DRAW IT** — TASK-462 (Freally Klaxon's plan, its
//! FR-006 and § 8).
//!
//! ## ⛔ Second-order stages, and why not first-order
//!
//! The plan's § 8 asks for first-order all-passes "distributed along the frequency axis, stage `k`
//! centred at `f_k`" — and a first-order all-pass cannot be centred anywhere: its pole is real,
//! so its delay sits at DC (`a < 0`) or at Nyquist (`a > 0`) and nowhere between. A **second-order**
//! all-pass, its poles at `r·e^{±jθ}`, puts its delay in a bump at `θ`:
//!
//! ```text
//! τ(ω) = g(ω − θ) + g(ω + θ),    g(x) = (1 − r²) / (1 − 2r·cos x + r²)
//! ```
//!
//! and each one's delay, over `0 ..= π`, adds up to exactly `2π` (its phase turns twice). So a
//! curve of `N` stages has `2πN` of delay to spend, and **[`design`] spends it where the curve
//! asks**: each stage's centre where the curve's running area reaches its share, its radius from
//! the distance to its neighbours (`1 − r = 0.9 × spacing`), so neighbouring bumps overlap into
//! the curve. ⚠ It costs the same as a first-order stage where it matters — one multiply-add on the
//! path from input to output — so 512 of them are 512 of the plan's.
//!
//! ## ⛔ What the face draws is what the stages do
//!
//! [`group_delay`] is the stages' own delay, from their own poles — the curve a producer sees, and
//! the one `tests` measure the audio against. The **shape** they were placed for (the producer's
//! choice: [`Shape::height`]) is followed as closely as `N` bumps can: at 512 stages within a couple
//! of percent of its peak; at eight, eight bumps.
//!
//! ⚠ **Nothing here allocates**: the curve's running area is a fixed array on the stack, so a
//! knob turned on the audio thread redesigns there.

use core::f64::consts::{PI, TAU};

/// The most stages a channel runs.
pub const MAX_STAGES: usize = 512;
/// The Curve selector's labels.
pub const CURVES: [&str; 3] = ["Linear", "Per Octave", "Bell"];
/// The Direction selector's labels.
pub const DIRECTIONS: [&str; 2] = ["Down", "Up"];
/// ⚠ How far past the band's late end the curve tapers to nothing, in octaves — a hard edge would
/// smear, and the stages would spend themselves on it.
const TAPER_OCTAVES: f64 = 0.5;
/// How many points the running area is taken over.
const GRID: usize = 1_024;
/// A stage's width against the spacing to its neighbours.
const WIDTH: f64 = 0.9;
/// ⛔ The widest a pole may go: under this, nothing rings for ever.
pub const MAX_RADIUS: f64 = 0.9995;

/// Which curve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Curve {
    /// Delay falls linearly in hertz across the band — a linear chirp.
    Linear,
    /// Delay falls linearly per octave — the same time for every octave.
    PerOctave,
    /// Delay in a bump at the band's middle (in octaves), none at its ends — the direction does
    /// not move it.
    Bell,
}

impl Curve {
    /// The curve at a control's index.
    #[must_use]
    pub const fn at(index: usize) -> Self {
        match index {
            0 => Self::Linear,
            1 => Self::PerOctave,
            _ => Self::Bell,
        }
    }
}

/// ⛔ **The shape a producer chose**: a curve across a band, which end late.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// The curve.
    pub curve: Curve,
    /// ⛔ Down: the LOW end is delayed most, so the highs arrive first and the pitch falls — the
    /// zap. Up: the high end late, the pitch rising.
    pub down: bool,
    /// The band's low edge, in hertz.
    pub low_hz: f64,
    /// Its high edge, in hertz.
    pub high_hz: f64,
}

impl Shape {
    /// ⚠ The band as it can be: a quarter-octave at least, under Nyquist.
    fn band(&self, rate: f64) -> (f64, f64) {
        let top = 0.45 * rate;
        let high = self.high_hz.clamp(10.0, top);
        let low = self.low_hz.clamp(5.0, high / 1.19);
        (low, high)
    }

    /// ⛔ **The shape's height at `hz`**, `0.0 ..= 1.0` — 1 where the delay is most.
    #[must_use]
    pub fn height(&self, hz: f64, rate: f64) -> f64 {
        let (low, high) = self.band(rate);
        let late = |at: f64| self.inside(at, low, high);
        if self.down && hz < low {
            let octaves = (low / hz.max(1e-3)).log2();
            return if octaves >= TAPER_OCTAVES {
                0.0
            } else {
                late(low) * 0.5 * (1.0 + (PI * octaves / TAPER_OCTAVES).cos())
            };
        }
        if !self.down && hz > high {
            let octaves = (hz / high).log2();
            return if octaves >= TAPER_OCTAVES {
                0.0
            } else {
                late(high) * 0.5 * (1.0 + (PI * octaves / TAPER_OCTAVES).cos())
            };
        }
        if hz < low || hz > high {
            return 0.0;
        }
        late(hz)
    }

    /// Inside the band.
    fn inside(&self, hz: f64, low: f64, high: f64) -> f64 {
        let linear = (hz - low) / (high - low);
        let octave = (hz / low).ln() / (high / low).ln();
        let (linear, octave) = if self.down {
            (1.0 - linear, 1.0 - octave)
        } else {
            (linear, octave)
        };
        match self.curve {
            Curve::Linear => linear.clamp(0.0, 1.0),
            Curve::PerOctave => octave.clamp(0.0, 1.0),
            Curve::Bell => {
                let across = (hz / low).ln() / (high / low).ln();
                (PI * across).sin().powi(2)
            }
        }
    }

    /// Where the curve has anything, in hertz: the band and its taper.
    fn reach(&self, rate: f64) -> (f64, f64) {
        let (low, high) = self.band(rate);
        let taper = TAPER_OCTAVES.exp2();
        if self.down {
            ((low / taper).max(1.0), high)
        } else {
            (low, (high * taper).min(0.49 * rate))
        }
    }
}

/// ⛔ **One stage**: its coefficients, and the pole they come from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Section {
    /// `−2r·cos θ`.
    pub a1: f64,
    /// `r²`.
    pub a2: f64,
}

impl Section {
    /// ⛔ A stage with its poles at `radius·e^{±j·theta}`.
    #[must_use]
    pub fn at(radius: f64, theta: f64) -> Self {
        let r = radius.clamp(0.0, MAX_RADIUS);
        Self {
            a1: -2.0 * r * theta.cos(),
            a2: r * r,
        }
    }

    /// ⛔ **A stage out of the way** — its delay at Nyquist, so it turns nothing a producer can
    /// hear: where a stage waits while the count is lower than it.
    #[must_use]
    pub fn parked() -> Self {
        Self::at(MAX_RADIUS, PI)
    }

    /// Its pole, back from its coefficients: `(r, θ)`.
    #[must_use]
    pub fn pole(&self) -> (f64, f64) {
        let r = self.a2.max(0.0).sqrt();
        if r < 1e-12 {
            return (0.0, 0.0);
        }
        let cosine = (-self.a1 / (2.0 * r)).clamp(-1.0, 1.0);
        (r, cosine.acos())
    }

    /// ⛔ **Its own group delay at `omega`** (radians a sample), in samples.
    #[must_use]
    pub fn delay(&self, omega: f64) -> f64 {
        let (r, theta) = self.pole();
        let bump = |x: f64| {
            let below = (2.0 * r).mul_add(-x.cos(), 1.0 + r * r);
            if below <= 0.0 {
                0.0
            } else {
                (1.0 - r * r) / below
            }
        };
        bump(omega - theta) + bump(omega + theta)
    }
}

/// ⛔⛔ **`count` stages for `shape` at `rate`, into `out`** — the rest of `out` parked. Answers the
/// peak delay the shape was scaled to, in samples.
///
/// ⚠ The audio thread may call this: a fixed array on the stack and arithmetic.
pub fn design(shape: &Shape, count: usize, rate: f64, out: &mut [Section; MAX_STAGES]) -> f64 {
    let count = count.clamp(1, MAX_STAGES);
    let (from_hz, to_hz) = shape.reach(rate);
    let (from, to) = (from_hz.ln(), to_hz.ln());
    // ⛔ The running area, `∫ height dω`, on a grid even in octaves (`dω = ω · d ln f`).
    let mut running = [0.0_f64; GRID + 1];
    #[allow(clippy::cast_precision_loss)]
    let step = (to - from) / GRID as f64;
    for at in 0..GRID {
        #[allow(clippy::cast_precision_loss)]
        let hz = ((at as f64 + 0.5) * step + from).exp();
        let omega = TAU * hz / rate;
        running[at + 1] = (shape.height(hz, rate) * omega).mul_add(step, running[at]);
    }
    let total = running[GRID].max(1e-12);
    #[allow(clippy::cast_precision_loss)]
    let peak = TAU * count as f64 / total;
    // ⛔ Each centre where the running area reaches its share.
    let mut cell = 0;
    for (k, slot) in out.iter_mut().enumerate().take(count) {
        #[allow(clippy::cast_precision_loss)]
        let wanted = (k as f64 + 0.5) / count as f64 * total;
        while cell + 1 < GRID && running[cell + 1] < wanted {
            cell += 1;
        }
        let span = running[cell + 1] - running[cell];
        let into = if span > 0.0 {
            ((wanted - running[cell]) / span).clamp(0.0, 1.0)
        } else {
            0.5
        };
        #[allow(clippy::cast_precision_loss)]
        let hz = ((cell as f64 + into) * step + from).exp();
        // ⚠ The centre, held in `a1` for now; the radius comes with the neighbours below.
        slot.a1 = TAU * hz / rate;
        slot.a2 = 0.0;
    }
    // ⛔ Each radius from the spacing to its neighbours.
    let mut previous = out[0].a1;
    for k in 0..count {
        let here = out[k].a1;
        let next = if k + 1 < count { out[k + 1].a1 } else { here };
        let spacing = if count == 1 {
            TAU * (to_hz - from_hz) / rate
        } else if k == 0 {
            next - here
        } else if k + 1 == count {
            here - previous
        } else {
            0.5 * (next - previous)
        };
        previous = here;
        let radius = WIDTH.mul_add(-spacing.max(0.0), 1.0);
        out[k] = Section::at(radius, here);
    }
    for slot in out.iter_mut().skip(count) {
        *slot = Section::parked();
    }
    peak
}

/// ⛔⛔ **The stages' own group delay at `hz`**, in samples — what the face draws.
#[must_use]
pub fn group_delay(sections: &[Section], hz: f64, rate: f64) -> f64 {
    let omega = TAU * hz / rate;
    sections.iter().map(|section| section.delay(omega)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    /// ⛔ A stage's delay, over the whole circle, is 2π — the budget [`design`] spends.
    #[test]
    fn a_stage_spends_two_pi_of_delay() {
        for (r, theta) in [(0.9, 0.3), (0.99, 1.2), (0.5, 2.5)] {
            let section = Section::at(r, theta);
            let points = 200_000;
            #[allow(clippy::cast_precision_loss)]
            let area: f64 = (0..points)
                .map(|n| section.delay((n as f64 + 0.5) * PI / points as f64) * PI / points as f64)
                .sum();
            assert!((area - TAU).abs() < 1e-3, "r {r}, θ {theta}: {area}");
            let (back_r, back_theta) = section.pole();
            assert!((back_r - r).abs() < 1e-12 && (back_theta - theta).abs() < 1e-9);
        }
    }

    /// ⛔ The shapes are what they say: Down late at the low end, Up at the high end, Bell in the
    /// middle, every one nothing past its taper.
    #[test]
    fn the_shapes_are_late_where_they_say() {
        let shape = |curve, down| Shape {
            curve,
            down,
            low_hz: 100.0,
            high_hz: 6_400.0,
        };
        let down = shape(Curve::PerOctave, true);
        assert!((down.height(100.0, RATE) - 1.0).abs() < 1e-9);
        assert!(down.height(6_400.0, RATE) < 1e-9);
        assert!((down.height(800.0, RATE) - 0.5).abs() < 1e-9);
        assert_eq!(down.height(40.0, RATE), 0.0);
        let up = shape(Curve::Linear, false);
        assert!((up.height(6_400.0, RATE) - 1.0).abs() < 1e-9);
        assert!(up.height(100.0, RATE) < 1e-9);
        assert_eq!(up.height(20_000.0, RATE), 0.0);
        let bell = shape(Curve::Bell, true);
        assert!((bell.height(800.0, RATE) - 1.0).abs() < 1e-9);
        assert!(bell.height(100.0, RATE) < 1e-9 && bell.height(6_400.0, RATE) < 1e-9);
    }

    /// ⛔⛔ **The drawn curve follows the chosen shape** — at 512 stages within 3.5 % of its peak at
    /// sixteen points across the band, every curve, both directions; at 64 within 15 % (64 bumps
    /// can only be so smooth). ⚠ Measured as the design's own analytic delay; the AUDIO is held
    /// to it by the device's tests.
    #[test]
    fn the_stages_follow_the_shape_they_were_placed_for() {
        let mut sections = [Section::default(); MAX_STAGES];
        for curve in [Curve::Linear, Curve::PerOctave, Curve::Bell] {
            for down in [true, false] {
                for (count, allowed) in [(512, 0.035), (64, 0.15)] {
                    let shape = Shape {
                        curve,
                        down,
                        low_hz: 80.0,
                        high_hz: 6_000.0,
                    };
                    let peak = design(&shape, count, RATE, &mut sections);
                    let mut worst = 0.0_f64;
                    for point in 0..16 {
                        let across = 0.1 + 0.8 * f64::from(point) / 15.0;
                        let hz = 80.0 * (6_000.0_f64 / 80.0).powf(across);
                        let want = peak * shape.height(hz, RATE);
                        let got = group_delay(&sections[..count], hz, RATE);
                        worst = worst.max((got - want).abs() / peak);
                    }
                    assert!(
                        worst < allowed,
                        "{curve:?} down={down} at {count}: {:.2} % of the peak",
                        worst * 100.0
                    );
                }
            }
        }
    }

    /// ⛔ A parked stage turns nothing a producer can hear: under a hundredth of a sample of delay
    /// and of phase, below 20 kHz.
    #[test]
    fn a_parked_stage_is_out_of_the_way() {
        let parked = Section::parked();
        for hz in [20.0, 1_000.0, 10_000.0, 20_000.0] {
            let omega = TAU * hz / RATE;
            assert!(
                parked.delay(omega) < 0.01,
                "{hz} Hz: {}",
                parked.delay(omega)
            );
        }
    }
}
