//! The second-order filter every EQ band, de-esser band, side-chain filter and check is built
//! from: Robert Bristow-Johnson's *Audio EQ Cookbook* designs, run in transposed direct form II.
//!
//! [`Design::magnitude_db`] is the curve a card draws, from the very coefficients the filter
//! runs — so what is drawn is what is heard (the charter: *a readout that can lie will*).

use std::f64::consts::PI;

/// A filter's shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Cuts above `hz`, `q` its resonance at the corner.
    LowPass,
    /// Cuts below `hz`, `q` its resonance at the corner.
    HighPass,
    /// Constant 0 dB peak gain.
    BandPass,
    /// Takes `hz` out, `q` its width.
    Notch,
    /// A bell: `gain_db` at `hz`, its width `q`.
    Peak,
    /// Lifts or cuts below `hz` by `gain_db`, `q` its slope.
    LowShelf,
    /// Lifts or cuts above `hz` by `gain_db`, `q` its slope.
    HighShelf,
    /// Every frequency at 0 dB, the phase turned around `hz`.
    AllPass,
}

/// One section's normalised coefficients (`a0` = 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Design {
    /// The input's coefficient.
    pub b0: f64,
    /// The input one sample ago's.
    pub b1: f64,
    /// The input two samples ago's.
    pub b2: f64,
    /// The output one sample ago's (subtracted).
    pub a1: f64,
    /// The output two samples ago's (subtracted).
    pub a2: f64,
}

impl Design {
    /// Passes everything unchanged.
    pub const IDENTITY: Self = Self {
        b0: 1.0,
        b1: 0.0,
        b2: 0.0,
        a1: 0.0,
        a2: 0.0,
    };

    /// The cookbook's `shape` at `hz` (held below Nyquist), width `q` (shelves: their slope as a
    /// Q), `gain_db` for the peak and the shelves.
    pub fn new(shape: Shape, hz: f32, q: f32, gain_db: f32, sample_rate: f32) -> Self {
        // ⛔ Gemini's review, B-20: a cutoff that is no number designs nothing (a NaN coefficient
        // would latch the filter's state at NaN for good), and the cutoff's ceiling never falls
        // under its floor, whatever the rate (none yet, before a device is prepared).
        if !hz.is_finite() {
            return Self::IDENTITY;
        }
        let rate = f64::from(sample_rate.max(1.0));
        let f = f64::from(hz).clamp(1.0, (rate * 0.49).max(1.0));
        let q = f64::from(q).max(0.01);
        let a = 10f64.powf(f64::from(gain_db) / 40.0);
        let w0 = 2.0 * PI * f / rate;
        let (sin, cos) = w0.sin_cos();
        let alpha = sin / (2.0 * q);
        let (b0, b1, b2, a0, a1, a2) = match shape {
            Shape::LowPass => (
                (1.0 - cos) / 2.0,
                1.0 - cos,
                (1.0 - cos) / 2.0,
                1.0 + alpha,
                -2.0 * cos,
                1.0 - alpha,
            ),
            Shape::HighPass => (
                (1.0 + cos) / 2.0,
                -(1.0 + cos),
                (1.0 + cos) / 2.0,
                1.0 + alpha,
                -2.0 * cos,
                1.0 - alpha,
            ),
            Shape::BandPass => (alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * cos, 1.0 - alpha),
            Shape::Notch => (1.0, -2.0 * cos, 1.0, 1.0 + alpha, -2.0 * cos, 1.0 - alpha),
            Shape::AllPass => (
                1.0 - alpha,
                -2.0 * cos,
                1.0 + alpha,
                1.0 + alpha,
                -2.0 * cos,
                1.0 - alpha,
            ),
            Shape::Peak => (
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
        };
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    /// The response's magnitude at `hz`, in dB, at `sample_rate` — what a card draws.
    pub fn magnitude_db(&self, hz: f32, sample_rate: f32) -> f32 {
        let w = 2.0 * PI * f64::from(hz) / f64::from(sample_rate.max(1.0));
        let (s1, c1) = w.sin_cos();
        let (s2, c2) = (2.0 * w).sin_cos();
        // H(e^jw) = (b0 + b1 e^-jw + b2 e^-2jw) / (1 + a1 e^-jw + a2 e^-2jw)
        let (nr, ni) = (
            self.b0 + self.b1 * c1 + self.b2 * c2,
            -(self.b1 * s1 + self.b2 * s2),
        );
        let (dr, di) = (
            1.0 + self.a1 * c1 + self.a2 * c2,
            -(self.a1 * s1 + self.a2 * s2),
        );
        let mag2 = (nr * nr + ni * ni) / (dr * dr + di * di).max(1e-300);
        #[allow(clippy::cast_possible_truncation)]
        let db = (10.0 * mag2.max(1e-30).log10()) as f32;
        db
    }
}

/// One channel's filter state (transposed direct form II), in `f64` so a low corner at a high
/// rate stays stable and quiet.
#[derive(Clone, Copy, Debug, Default)]
pub struct State {
    z1: f64,
    z2: f64,
}

impl State {
    /// One sample through `d`; states under 1e-30 flushed to zero, so none goes subnormal.
    #[inline]
    pub fn run(&mut self, d: &Design, x: f32) -> f32 {
        let x = f64::from(x);
        let y = d.b0 * x + self.z1;
        self.z1 = d.b1 * x - d.a1 * y + self.z2;
        self.z2 = d.b2 * x - d.a2 * y;
        if self.z1.abs() < 1e-30 {
            self.z1 = 0.0;
        }
        if self.z2.abs() < 1e-30 {
            self.z2 = 0.0;
        }
        #[allow(clippy::cast_possible_truncation)]
        let y = y as f32;
        y
    }

    /// Back to silence.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// A stereo section: one design, two states.
#[derive(Clone, Copy, Debug)]
pub struct Stereo {
    /// What both channels run; changed between samples, the states kept, for a glide.
    pub design: Design,
    left: State,
    right: State,
}

impl Default for Stereo {
    fn default() -> Self {
        Self::new(Design::IDENTITY)
    }
}

impl Stereo {
    /// Running `design`, from silence.
    pub fn new(design: Design) -> Self {
        Self {
            design,
            left: State::default(),
            right: State::default(),
        }
    }

    /// One stereo sample through it.
    #[inline]
    pub fn run(&mut self, l: f32, r: f32) -> (f32, f32) {
        (
            self.left.run(&self.design, l),
            self.right.run(&self.design, r),
        )
    }

    /// Both channels back to silence; the design kept.
    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    #[test]
    fn a_bell_reads_its_gain_at_its_centre_and_nothing_far_away() {
        let d = Design::new(Shape::Peak, 1_000.0, 1.0, 6.0, RATE);
        assert!((d.magnitude_db(1_000.0, RATE) - 6.0).abs() < 0.01);
        assert!(d.magnitude_db(20.0, RATE).abs() < 0.05);
        assert!(d.magnitude_db(20_000.0, RATE).abs() < 0.1);
    }

    #[test]
    fn a_zero_gain_bell_is_the_identity() {
        let d = Design::new(Shape::Peak, 1_000.0, 1.0, 0.0, RATE);
        assert!((d.b0 - 1.0).abs() < 1e-12 && (d.b1 - d.a1).abs() < 1e-12);
        assert!((d.b2 - d.a2).abs() < 1e-12);
    }

    #[test]
    fn the_pass_filters_are_three_db_down_at_their_corner_with_q_root_half() {
        let q = std::f32::consts::FRAC_1_SQRT_2;
        let lp = Design::new(Shape::LowPass, 2_000.0, q, 0.0, RATE);
        let hp = Design::new(Shape::HighPass, 2_000.0, q, 0.0, RATE);
        assert!((lp.magnitude_db(2_000.0, RATE) + 3.01).abs() < 0.02);
        assert!((hp.magnitude_db(2_000.0, RATE) + 3.01).abs() < 0.02);
        assert!(lp.magnitude_db(50.0, RATE).abs() < 0.01);
        assert!(hp.magnitude_db(20_000.0, RATE).abs() < 0.05);
    }

    #[test]
    fn a_shelf_reaches_its_gain_far_past_its_corner() {
        let lo = Design::new(Shape::LowShelf, 200.0, 0.707, 9.0, RATE);
        let hi = Design::new(Shape::HighShelf, 4_000.0, 0.707, -9.0, RATE);
        assert!((lo.magnitude_db(20.0, RATE) - 9.0).abs() < 0.1);
        assert!((hi.magnitude_db(20_000.0, RATE) + 9.0).abs() < 0.2);
        assert!((lo.magnitude_db(200.0, RATE) - 4.5).abs() < 0.2);
    }

    #[test]
    fn the_curve_drawn_is_the_filter_heard() {
        // A sine through the running filter, its steady amplitude against the drawn magnitude.
        //
        // ⛔ **Red on its first run (Phase M1, TASK-317), and the filter was right.** The steady
        // amplitude was read as the largest output SAMPLE, which is the amplitude only when a
        // sample lands on the crest. At 9 kHz there are 5.33 samples a cycle, landing every 22.5°
        // of phase, and the bell turns the phase +8.6° there, so the nearest sample sat ~11° off
        // the crest: −0.335 dB heard against −0.236 dB drawn, 0.099 dB apart (measured in a f64
        // copy too, so not the f32 phase). It is now read by quadrature — the output correlated
        // with the input's own sine and cosine over whole cycles — which is the amplitude whatever
        // the phase: −0.2358 dB, on the curve to four decimals. The 0.05 dB is unchanged.
        let d = Design::new(Shape::Peak, 3_000.0, 2.0, -8.0, RATE);
        let rate = f64::from(RATE);
        for hz in [300.0f32, 3_000.0, 9_000.0] {
            let hz64 = f64::from(hz);
            let mut s = State::default();
            let (mut in_phase, mut quadrature, mut n) = (0.0f64, 0.0f64, 0u32);
            for i in 0..48_000u32 {
                // ⚠ The phase from `hz · i` folded by the rate, in f64: an f32 `2π·hz·i` is
                // 0.004 rad coarse by the end of the second.
                let phase = 2.0 * PI * ((hz64 * f64::from(i)) % rate) / rate;
                #[allow(clippy::cast_possible_truncation)]
                let x = phase.sin() as f32;
                let y = f64::from(s.run(&d, x));
                // The second half, past the transient: 24,000 samples, whole cycles of each.
                if i >= 24_000 {
                    in_phase += y * phase.sin();
                    quadrature += y * phase.cos();
                    n += 1;
                }
            }
            let amplitude = 2.0 * in_phase.hypot(quadrature) / f64::from(n);
            #[allow(clippy::cast_possible_truncation)]
            let heard = (20.0 * amplitude.log10()) as f32;
            assert!(
                (heard - d.magnitude_db(hz, RATE)).abs() < 0.05,
                "{hz} Hz: heard {heard} dB, drawn {} dB",
                d.magnitude_db(hz, RATE)
            );
        }
    }

    /// ⛔ Gemini's review (2026-12-01), B-20: a rate under about 2 Hz (none yet, before a device
    /// is prepared) made the cutoff's clamp a minimum over its maximum, a panic; and a cutoff that
    /// is not a number made coefficients that are not numbers, a filter silent for good.
    #[test]
    fn a_rate_of_nothing_or_a_cutoff_that_is_no_number_designs_a_filter_that_still_plays() {
        for rate in [0.0, 1.0, 2.0] {
            let d = Design::new(Shape::LowPass, 1_000.0, 0.7, 0.0, rate);
            for c in [d.b0, d.b1, d.b2, d.a1, d.a2] {
                assert!(c.is_finite(), "{rate} Hz: a coefficient is {c}");
            }
        }
        for hz in [f32::NAN, f32::INFINITY] {
            assert_eq!(
                Design::new(Shape::Peak, hz, 1.0, 6.0, RATE),
                Design::IDENTITY
            );
        }
    }
}
