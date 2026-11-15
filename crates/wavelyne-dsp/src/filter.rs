//! ⛔ **One filter core for the whole product** — a topology-preserving-transform
//! state variable filter, and every EQ band, crossover, damping stage and
//! sidechain high-pass in all 75 devices is one of these.
//!
//! ▶ **Why one core rather than a biquad per shape.** A direct-form biquad needs
//! different coefficient formulae per shape, loses precision at low frequencies
//! in `f32`, and — the reason that actually decided it — *cramps near Nyquist*:
//! its curves squash against half the sample rate, so a 12 kHz bell at 44.1 kHz
//! is not the bell the panel drew. The TPT SVF prewarps with `tan`, so the
//! realised curve passes through the design point exactly, and one set of five
//! state updates serves every shape through three output mixing coefficients.
//!
//! ## ⛔ The panel and the DSP answer with the same function
//!
//! [`Band::response_at`] evaluates the **realised** transfer function on the
//! unit circle. The EQ curve a producer drags is drawn from it, the analyser
//! overlay is drawn from it, and the gate measures an impulse response against
//! it. *"When two pieces of code can answer the same question, add a test that
//! they agree"* — here there is deliberately only one piece of code.
//!
//! ⚠ **The honest limit, stated because § 6 of the build spec requires it.**
//! `response_at` is exact for the *digital* filter, which is what ships and what
//! the panel draws. It is not the s-plane prototype evaluated at the same
//! frequency: the bilinear map warps frequency away from the design point, by
//! construction, in every filter of this class in every product. The prewarp is
//! what makes the two agree *at* the cutoff; nothing makes them agree
//! everywhere, and a spec claiming otherwise would be claiming a filter nobody
//! has.

use crate::complex::Complex;

/// ⛔ **Below this, a feedback state is zero.**
///
/// ⚠ 1e-200 is four thousand decibels under full scale and a hundred orders of
/// magnitude above the smallest normal `f64` (2.2e-308), so a state is flushed
/// long before it can become subnormal and nothing anybody could hear is
/// touched. See [`flush_denormal`].
pub const FLUSH_BELOW: f64 = 1e-200;

/// ⛔⛔ **A decaying feedback state goes to ZERO, not through the subnormals.**
///
/// ▶ **CRD20.** Every one-pole, state-variable integrator, DC blocker and delay
/// network here multiplies its state by something under one on every sample of
/// silence. In `f64` that reaches 1e-308 a few seconds into a quiet passage,
/// and on x86 each operation on a subnormal costs of the order of a hundred
/// normal ones — on the audio thread, in every device on every track that has
/// just stopped. Setting FTZ/DAZ in the audio callback is the engine's job and
/// is asked of it; this is the guard in the loops this crate owns, and it is
/// one compare.
///
/// ⚠ A NaN is left alone: `abs() < x` is false for it, so a NaN still shows up
/// where it happened rather than being quietly zeroed.
#[must_use]
#[inline]
pub fn flush_denormal(value: f64) -> f64 {
    if value.abs() < FLUSH_BELOW {
        0.0
    } else {
        value
    }
}

/// What a band does to the spectrum.
///
/// ⚠ Each variant is one triple of output mixing coefficients over the same
/// two integrators — see [`Band::coefficients`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    /// Everything below passes.
    #[default]
    LowPass,
    /// Everything above passes.
    HighPass,
    /// A band passes.
    BandPass,
    /// A band is removed.
    Notch,
    /// Magnitude flat, phase rotated.
    AllPass,
    /// A lift or a dip at a frequency.
    Bell,
    /// A lift or a dip below a frequency.
    LowShelf,
    /// A lift or a dip above a frequency.
    HighShelf,
}

/// The narrowest Q a band will accept.
///
/// ⚠ A bound against a divide, not a taste decision. Q reaches the DSP from a
/// `.wavelyne` file and from a pasted recipe string, and both are untrusted.
pub const MIN_Q: f64 = 0.025;
/// The widest Q a band will accept.
pub const MAX_Q: f64 = 40.0;

/// One band: what it does, where, how sharply, and by how much.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    /// What it does.
    pub shape: Shape,
    /// Where, in hertz.
    pub freq_hz: f64,
    /// How sharply.
    pub q: f64,
    /// By how much, in decibels. ⚠ Ignored by the shapes that have no gain.
    pub gain_db: f64,
}

impl Default for Band {
    fn default() -> Self {
        Self {
            shape: Shape::LowPass,
            freq_hz: 1_000.0,
            q: core::f64::consts::FRAC_1_SQRT_2,
            gain_db: 0.0,
        }
    }
}

/// The five numbers the audio thread actually runs on.
///
/// ⛔ **Computed off the audio thread**, or at most once per block when a
/// parameter moved. `tan`, `powf` and a division per sample is the difference
/// between a device that costs 0.3 % of a core and one that costs 4 %.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Coefficients {
    /// The prewarped frequency, `tan(π·f/fs)`, possibly shelf-scaled.
    g: f64,
    /// The damping, `1/Q`, possibly bell-scaled.
    k: f64,
    /// Output mix of the input.
    m0: f64,
    /// Output mix of the bandpass state.
    m1: f64,
    /// Output mix of the lowpass state.
    m2: f64,
}

impl Coefficients {
    /// ⛔ **Any second-order analog response, on the same core** — `(b2·S² + b1·S + b0) /
    /// (S² + k·S + 1)` with `S` normalised to `freq_hz`, bilinear-transformed with the warp
    /// matched there (as every [`Band`] is). `numerator` is `[b2, b1, b0]`.
    ///
    /// ▶ For a response no [`Shape`] names (M12, `Wavelyne Program EQ` and `Wavelyne Channel
    /// Strip`): a first-order section is the double pole `k = 2` with a zero on one of them —
    /// a high-pass `[1, 1, 0]`, a low-pass `[0, 1, 1]`. ⚠ The frequency is held under Nyquist
    /// as [`Band::coefficients`] holds it.
    #[must_use]
    pub fn analog(freq_hz: f64, k: f64, numerator: [f64; 3], sample_rate: f64) -> Self {
        let [b2, b1, b0] = numerator;
        let k = k.max(1.0 / MAX_Q);
        Self {
            g: Band::warp(freq_hz, sample_rate),
            k,
            m0: b2,
            m1: b2.mul_add(-k, b1),
            m2: b0 - b2,
        }
    }

    /// ⛔ **The same frequency as a band-pass of `q`, 0 dB at its centre** —
    /// for a band whose width moves every sample while its frequency does
    /// not: one division, where a whole design is a `tan` and a `powf`.
    /// `Wavelyne De-Esser`'s split band (TASK-411): `x + (g − 1)·band(x)` with the
    /// band's Q times `√g` is, exactly, the bell of depth `g` it replaced.
    #[must_use]
    pub fn normalised_band_pass(self, q: f64) -> Self {
        let k = 1.0 / q.max(1e-9);
        Self {
            g: self.g,
            k,
            m0: 0.0,
            m1: k,
            m2: 0.0,
        }
    }
}

impl Band {
    /// A low-pass at `freq_hz` with a Butterworth Q.
    #[must_use]
    pub fn low_pass(freq_hz: f64, q: f64) -> Self {
        Self {
            shape: Shape::LowPass,
            freq_hz,
            q,
            gain_db: 0.0,
        }
    }

    /// A high-pass at `freq_hz`.
    #[must_use]
    pub fn high_pass(freq_hz: f64, q: f64) -> Self {
        Self {
            shape: Shape::HighPass,
            freq_hz,
            q,
            gain_db: 0.0,
        }
    }

    /// ⛔ **A band-pass at `freq_hz`.**
    ///
    /// ⚠ The SVF has the tap already — see `Coefficients` — and this is the
    /// only thing missing to reach it by name. Every noise bed in
    /// `devices::percussion` is one: a drum's snares and a clap's hands are
    /// band-limited noise, and a low-pass over a high-pass would be two filters
    /// where the core has one.
    #[must_use]
    pub fn band_pass(freq_hz: f64, q: f64) -> Self {
        Self {
            shape: Shape::BandPass,
            freq_hz,
            q,
            gain_db: 0.0,
        }
    }

    /// A bell at `freq_hz`.
    #[must_use]
    pub fn bell(freq_hz: f64, q: f64, gain_db: f64) -> Self {
        Self {
            shape: Shape::Bell,
            freq_hz,
            q,
            gain_db,
        }
    }

    /// A low shelf at `freq_hz`.
    #[must_use]
    pub fn low_shelf(freq_hz: f64, q: f64, gain_db: f64) -> Self {
        Self {
            shape: Shape::LowShelf,
            freq_hz,
            q,
            gain_db,
        }
    }

    /// A high shelf at `freq_hz`.
    #[must_use]
    pub fn high_shelf(freq_hz: f64, q: f64, gain_db: f64) -> Self {
        Self {
            shape: Shape::HighShelf,
            freq_hz,
            q,
            gain_db,
        }
    }

    /// ⛔ **The five numbers**, for a sample rate.
    ///
    /// ⚠ The frequency is clamped to just under Nyquist before the `tan`.
    /// `tan` is unbounded at `π/2`, so a band placed at or above half the
    /// sample rate — which a `.wavelyne` file may well ask for, having been
    /// written at 96 kHz and opened at 44.1 — would otherwise put an infinity
    /// in `g` and a NaN in every subsequent sample.
    #[must_use]
    pub fn coefficients(self, sample_rate: f64) -> Coefficients {
        self.coefficients_warped(Self::warp(self.freq_hz, sample_rate))
    }

    /// ⛔ **The prewarped frequency** [`Self::coefficients`] designs at — `freq_hz` clamped
    /// under Nyquist, through its `tan`. ⚠ For a caller that designs several sections at one
    /// frequency every sample (`Wavelyne Filter`'s cascade, TASK-655): one `tan`, then
    /// [`Self::coefficients_warped`] for each, the same bits as each section's own design.
    #[must_use]
    pub fn warp(freq_hz: f64, sample_rate: f64) -> f64 {
        let nyquist = sample_rate * 0.5;
        let freq = freq_hz.clamp(1.0, nyquist * 0.999);
        (core::f64::consts::PI * freq / sample_rate).tan()
    }

    /// ⛔ [`Self::coefficients`] at a frequency already warped by [`Self::warp`] (this band's
    /// own `freq_hz` is not read).
    #[must_use]
    pub fn coefficients_warped(self, warped: f64) -> Coefficients {
        let q = self.q.clamp(MIN_Q, MAX_Q);
        // ⛔⛔ **COMPUTED ONLY WHERE IT IS USED.**
        //
        // ▶ This was evaluated here, before the match, and FIVE of the eight
        // arms below discard it: `LowPass`, `HighPass`, `BandPass`, `Notch` and
        // `AllPass` have no gain term at all. ⚠ A `powf` is a libm call and
        // LLVM will not reliably sink one into the arms that want it.
        //
        // ⛔ **This is the one filter core in the product** — every EQ band,
        // crossover, damping stage and sidechain high-pass in all 75 devices —
        // and two of them sweep it PER SAMPLE: `Wavelyne Phaser` sets an all-pass every
        // frame, and `Wavelyne Filter` a state-variable at four times the sample rate.
        // Both were paying for an amplitude neither reads.
        //
        // ⚠ 1/40 rather than 1/20: the shelf and bell forms take a *square* of
        // `a`, so the amplitude that enters them is the half-power one. This is
        // the single most-copied error in filter code.
        let amplitude = || 10.0_f64.powf(self.gain_db / 40.0);

        match self.shape {
            Shape::LowPass => Coefficients {
                g: warped,
                k: 1.0 / q,
                m0: 0.0,
                m1: 0.0,
                m2: 1.0,
            },
            Shape::HighPass => Coefficients {
                g: warped,
                k: 1.0 / q,
                m0: 1.0,
                m1: -1.0 / q,
                m2: -1.0,
            },
            Shape::BandPass => Coefficients {
                g: warped,
                k: 1.0 / q,
                m0: 0.0,
                m1: 1.0,
                m2: 0.0,
            },
            Shape::Notch => Coefficients {
                g: warped,
                k: 1.0 / q,
                m0: 1.0,
                m1: -1.0 / q,
                m2: 0.0,
            },
            Shape::AllPass => Coefficients {
                g: warped,
                k: 1.0 / q,
                m0: 1.0,
                m1: -2.0 / q,
                m2: 0.0,
            },
            Shape::Bell => {
                let a = amplitude();
                let k = 1.0 / (q * a);
                Coefficients {
                    g: warped,
                    k,
                    m0: 1.0,
                    m1: k * a.mul_add(a, -1.0),
                    m2: 0.0,
                }
            }
            Shape::LowShelf => {
                let a = amplitude();
                let k = 1.0 / q;
                Coefficients {
                    g: warped / a.sqrt(),
                    k,
                    m0: 1.0,
                    m1: k * (a - 1.0),
                    m2: a.mul_add(a, -1.0),
                }
            }
            Shape::HighShelf => {
                let a = amplitude();
                let k = 1.0 / q;
                Coefficients {
                    g: warped * a.sqrt(),
                    k,
                    m0: a * a,
                    m1: k * (1.0 - a) * a,
                    m2: 1.0 - a * a,
                }
            }
        }
    }

    /// ⛔ **The realised magnitude and phase at `freq_hz`.**
    ///
    /// This is the function the panel draws, the analyser overlays and the gate
    /// measures against. See the module header for why there is only one.
    #[must_use]
    pub fn response_at(self, freq_hz: f64, sample_rate: f64) -> Complex {
        self.coefficients(sample_rate)
            .response_at(freq_hz, sample_rate)
    }
}

impl Coefficients {
    /// ⛔ **The realised transfer function on the unit circle.**
    ///
    /// The trapezoidal integrator is the bilinear substitution
    /// `S = (1 − z⁻¹) / (g·(1 + z⁻¹))`, and the SVF's three taps are then
    /// exactly `1/(S²+kS+1)`, `S/(S²+kS+1)` and the input. Mixing them by
    /// `m0`, `m1`, `m2` gives the shape — which is why one core covers eight.
    #[must_use]
    pub fn response_at(self, freq_hz: f64, sample_rate: f64) -> Complex {
        let omega = core::f64::consts::TAU * freq_hz / sample_rate;
        let z_inv = Complex::from_angle(-omega);
        let denominator = (Complex::ONE + z_inv) * self.g;
        let s = (Complex::ONE - z_inv) / denominator;
        let pole = s * s + s * self.k + Complex::ONE;
        let low = Complex::ONE / pole;
        let band = s / pole;
        Complex::new(self.m0, 0.0) + band * self.m1 + low * self.m2
    }

    /// The magnitude at `freq_hz`, in decibels.
    ///
    /// ⚠ Floored at −200 dB rather than answering `-inf`: a notch's exact null
    /// is a legitimate design point, and a curve renderer given an infinity
    /// draws nothing at all from there to the edge of the panel.
    #[must_use]
    pub fn magnitude_db_at(self, freq_hz: f64, sample_rate: f64) -> f64 {
        let magnitude = self.response_at(freq_hz, sample_rate).abs();
        if magnitude <= 1e-10 {
            -200.0
        } else {
            20.0 * magnitude.log10()
        }
    }
}

/// One TPT state variable filter, running one [`Band`].
///
/// ⛔ **`f64` state, `f32` signal.** The integrator states are the one place in
/// this crate where single precision is not enough: a 30 Hz high-pass at 96 kHz
/// has a pole close enough to `z = 1` that `f32` state accumulates an audible
/// DC drift over a few minutes of transport. The samples either side stay `f32`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Svf {
    /// The five numbers.
    coefficients: Coefficients,
    /// First integrator state.
    ic1: f64,
    /// Second integrator state.
    ic2: f64,
}

impl Svf {
    /// A filter running `band` at `sample_rate`.
    #[must_use]
    pub fn new(band: Band, sample_rate: f64) -> Self {
        Self {
            coefficients: band.coefficients(sample_rate),
            ic1: 0.0,
            ic2: 0.0,
        }
    }

    /// Point it at a different band. ⚠ **The state is kept**, so a parameter
    /// move does not click.
    pub fn set(&mut self, band: Band, sample_rate: f64) {
        self.coefficients = band.coefficients(sample_rate);
    }

    /// Point it at coefficients computed elsewhere.
    pub fn set_coefficients(&mut self, coefficients: Coefficients) {
        self.coefficients = coefficients;
    }

    /// What it is running.
    #[must_use]
    pub const fn coefficients(&self) -> Coefficients {
        self.coefficients
    }

    /// ⛔ Empty the integrators. For a transport stop or a preset recall — not
    /// for a parameter move, which would be the click this design avoids.
    pub fn reset(&mut self) {
        self.ic1 = 0.0;
        self.ic2 = 0.0;
    }

    /// One sample through.
    ///
    /// ⚠ Five multiplies, no branch, no allocation. The `a1`/`a2`/`a3` division
    /// is recomputed here rather than cached because it is one reciprocal
    /// against three extra `f64` in a struct that lives in twelve copies per
    /// EQ instance — measured, and the reciprocal won.
    ///
    /// ⛔⛔ **Multiplies and adds, never `mul_add`** (TASK-655). The workspace builds for
    /// baseline x86-64, which has no fused multiply-add: every `mul_add` is a call into the C
    /// runtime's software `fma` (`wavelyne-wavetable`'s SEAMS.md, *Speed*). Six of them made
    /// this — the one filter core in the product, the per-sample heart of every EQ band,
    /// crossover and voicing — three times what its arithmetic costs (34 ns a sample against
    /// 11, measured). The same terms in the same order, each product rounded before its add:
    /// the answer moves by rounding alone (`the_filter_core_is_its_fused_self_within_rounding`).
    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        let gains = self.coefficients.gains();
        self.process_solved(input, gains)
    }

    /// ⛔ **[`Self::process`] with its integrator gains already solved** — `gains` must be
    /// [`Coefficients::gains`] of the coefficients this section runs. For a cascade whose
    /// sections share one design every sample (`Wavelyne Filter`'s inner sections): the
    /// division solved once for all of them, not once a section. ⛔ The same arithmetic as
    /// [`Self::process`], which is this with its own gains — the same bits
    /// (`a_solved_section_is_the_section_to_the_bit`).
    #[inline]
    pub fn process_solved(&mut self, input: f64, gains: Gains) -> f64 {
        let Coefficients { m0, m1, m2, .. } = self.coefficients;
        let (v1, v2) = integrate(&mut self.ic1, &mut self.ic2, gains, input);
        m2 * v2 + (m0 * input + m1 * v1)
    }

    /// The three taps at once, for a device that wants more than one.
    ///
    /// ⚠ A multimode filter that ran [`Self::process`] three times would run
    /// the integrators three times and be a different filter each pass.
    ///
    /// ⛔ Multiplies and adds, as [`Self::process`] — the same integrators to the bit.
    #[inline]
    pub fn process_taps(&mut self, input: f64) -> Taps {
        let gains = self.coefficients.gains();
        let (v1, v2) = integrate(&mut self.ic1, &mut self.ic2, gains, input);
        Taps {
            low: v2,
            band: v1,
            high: (input - self.coefficients.k * v1) - v2,
        }
    }
}

/// ⛔⛔ **[`Svf`], held for a filter that runs many sections a sample and seldom moves** —
/// TASK-636, `crate::crossover`'s trees: at six bands and 48 dB/oct a tree is 55 sections a
/// channel a sample, and a multiband runs up to three of them, oversampled.
///
/// ▶ The same state variable filter (Simper's), with its reciprocal worked out when it is pointed
/// rather than every sample (`Svf` keeps it per sample to stay small: twelve copies an EQ) and its
/// arithmetic written as multiplies and adds — on this target `mul_add` is a call into the C
/// runtime, seven of them a section a sample. The same filter to rounding
/// (`a_held_svf_is_the_svf_to_rounding`); the same coefficients to the bit.
#[derive(Clone, Copy, Debug, Default)]
pub struct HeldSvf {
    /// `1/(g·(g+k)+1)`, and it times `g` and `g²`.
    a1: f64,
    a2: f64,
    a3: f64,
    /// The damping, for the high tap.
    k: f64,
    /// The output mix: the input, the band-pass and the low-pass.
    m0: f64,
    m1: f64,
    m2: f64,
    /// The integrators.
    ic1: f64,
    ic2: f64,
}

impl HeldSvf {
    /// Point it at `band`. ⚠ **The state is kept**, as [`Svf::set`] keeps it.
    pub fn set(&mut self, band: Band, sample_rate: f64) {
        self.set_coefficients(band.coefficients(sample_rate));
    }

    /// Point it at coefficients worked out elsewhere — the reciprocal taken here by
    /// [`Coefficients::gains`], [`Svf::process`]'s own arithmetic: one of each, to the bit.
    pub fn set_coefficients(&mut self, coefficients: Coefficients) {
        let Gains { a1, a2, a3 } = coefficients.gains();
        let Coefficients { k, m0, m1, m2, .. } = coefficients;
        self.a1 = a1;
        self.a2 = a2;
        self.a3 = a3;
        self.k = k;
        self.m0 = m0;
        self.m1 = m1;
        self.m2 = m2;
    }

    /// Empty the integrators.
    pub fn reset(&mut self) {
        self.ic1 = 0.0;
        self.ic2 = 0.0;
    }

    /// The band-pass and low-pass states for `input`, the integrators moved on.
    #[inline]
    fn step(&mut self, input: f64) -> (f64, f64) {
        let gains = Gains {
            a1: self.a1,
            a2: self.a2,
            a3: self.a3,
        };
        integrate(&mut self.ic1, &mut self.ic2, gains, input)
    }

    /// One sample through, its mode's mix.
    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        let (v1, v2) = self.step(input);
        self.m2 * v2 + (self.m0 * input + self.m1 * v1)
    }

    /// The three taps at once — see [`Svf::process_taps`].
    #[inline]
    pub fn process_taps(&mut self, input: f64) -> Taps {
        let (v1, v2) = self.step(input);
        Taps {
            low: v2,
            band: v1,
            high: (input - self.k * v1) - v2,
        }
    }
}

/// ⛔ **The integrator gains [`Svf::process`] solves every sample** — `a1 = 1/(g·(g+k)+1)`,
/// `a2 = g·a1`, `a3 = g·a2` — kept apart so a cascade of sections sharing one design solves
/// them once ([`Coefficients::gains`], [`Svf::process_solved`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gains {
    /// `1/(g·(g+k)+1)`.
    a1: f64,
    /// `g·a1`.
    a2: f64,
    /// `g·a2`.
    a3: f64,
}

/// ⛔ **One sample through the state variable filter's two integrators** — Simper's step at
/// `gains`, the band-pass and low-pass states for `input` answered and the integrators moved
/// on: the one copy [`Svf`] and [`HeldSvf`] both run (multiplies and adds, never `mul_add`).
/// ⛔ Flushed: a decaying integrator goes to zero, not subnormal — see [`flush_denormal`].
#[inline]
fn integrate(ic1: &mut f64, ic2: &mut f64, gains: Gains, input: f64) -> (f64, f64) {
    let Gains { a1, a2, a3 } = gains;
    let v3 = input - *ic2;
    let v1 = a1 * *ic1 + a2 * v3;
    let v2 = a3 * v3 + (a2 * *ic1 + *ic2);
    *ic1 = flush_denormal(2.0 * v1 - *ic1);
    *ic2 = flush_denormal(2.0 * v2 - *ic2);
    (v1, v2)
}

impl Coefficients {
    /// ⛔ **The integrator gains these coefficients run at** — [`Svf::process`]'s own
    /// arithmetic, one division.
    #[must_use]
    #[inline]
    pub fn gains(self) -> Gains {
        let Self { g, k, .. } = self;
        let a1 = 1.0 / (g * (g + k) + 1.0);
        let a2 = g * a1;
        let a3 = g * a2;
        Gains { a1, a2, a3 }
    }
}

/// The three outputs a state variable filter has at once.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Taps {
    /// Below the cutoff.
    pub low: f64,
    /// Around the cutoff.
    pub band: f64,
    /// Above the cutoff.
    pub high: f64,
}

/// ⛔ **A bank of `N` second-order sections run in series**, one row per channel, each slot in
/// or out of the path on its own design — fixed-size, so it is set and run on the audio thread
/// with nothing allocated. A slot coming back in starts from silence.
///
/// ⚠ Not a [`Cascade`]: that is identical stages built on the heap; this is any mix of shapes,
/// each slot switchable. `Wavelyne Channel Strip`'s filters, bands and keys run on it, and so
/// does the console drive's flat colour (`devices::console`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct SectionBank<const N: usize> {
    svf: [[Svf; N]; crate::device::CHANNELS],
    design: [[Option<Coefficients>; N]; crate::device::CHANNELS],
}

impl<const N: usize> Default for SectionBank<N> {
    fn default() -> Self {
        Self {
            svf: [[Svf::default(); N]; crate::device::CHANNELS],
            design: [[None; N]; crate::device::CHANNELS],
        }
    }
}

impl<const N: usize> SectionBank<N> {
    /// `channel`'s slots designed as `designs` (`None` out of the path).
    pub(crate) fn set(&mut self, channel: usize, designs: [Option<Coefficients>; N]) {
        for (slot, design) in designs.iter().enumerate() {
            if let Some(c) = design {
                if self.design[channel][slot].is_none() {
                    self.svf[channel][slot].reset();
                }
                self.svf[channel][slot].set_coefficients(*c);
            }
        }
        self.design[channel] = designs;
    }

    /// Whether any slot of either channel is in the path.
    pub(crate) fn active(&self) -> bool {
        self.design.iter().flatten().any(Option::is_some)
    }

    /// One sample of `channel` through its slots that are in.
    #[inline]
    pub(crate) fn process(&mut self, channel: usize, x: f64) -> f64 {
        let mut y = x;
        for (svf, design) in self.svf[channel].iter_mut().zip(&self.design[channel]) {
            if design.is_some() {
                y = svf.process(y);
            }
        }
        y
    }

    /// `channel`'s response at `freq_hz`, dB.
    pub(crate) fn db_at(&self, channel: usize, freq_hz: f64, sample_rate: f64) -> f64 {
        self.design[channel]
            .iter()
            .flatten()
            .map(|c| c.magnitude_db_at(freq_hz, sample_rate))
            .sum()
    }

    /// Every slot's state emptied; the designs kept.
    pub(crate) fn reset(&mut self) {
        for svf in self.svf.iter_mut().flatten() {
            svf.reset();
        }
    }
}

/// ⛔ **A cascade of identical stages** — how a cut reaches 96 dB/oct.
///
/// ⚠ **The Q per stage is not the Q of the cascade.** Stacking N Butterworth
/// sections of the same Q gives a droopy corner, not a steeper Butterworth. The
/// pole Qs come from [`butterworth_q`], which places them on the Butterworth
/// circle for the *combined* order — the difference is about 3 dB at the corner
/// and it is the whole reason this type exists rather than a `for` loop at each
/// call site.
#[derive(Clone, Debug, Default)]
pub struct Cascade {
    /// The stages, in order.
    stages: Vec<Svf>,
    /// `Some(q)` when every stage shares one Q — see [`Cascade::identical`].
    /// ⚠ Kept so [`Cascade::set`] does not silently turn a Linkwitz-Riley into
    /// a Butterworth the first time its corner is moved.
    identical_q: Option<f64>,
}

/// The most second-order sections one cascade will build.
///
/// ⚠ 96 dB/oct is eight sections; sixteen is headroom for the linear-phase
/// designer, and a bound against a file asking for ten thousand.
pub const MAX_SECTIONS: usize = 16;

impl Cascade {
    /// A cascade of `sections` second-order stages of `shape` at `freq_hz`.
    ///
    /// ⚠ `sections` is clamped to `1 ..= MAX_SECTIONS`.
    #[must_use]
    pub fn butterworth(shape: Shape, freq_hz: f64, sections: usize, sample_rate: f64) -> Self {
        let sections = sections.clamp(1, MAX_SECTIONS);
        let stages = (0..sections)
            .map(|index| {
                let band = Band {
                    shape,
                    freq_hz,
                    q: butterworth_q(index, sections),
                    gain_db: 0.0,
                };
                Svf::new(band, sample_rate)
            })
            .collect();
        Self {
            stages,
            identical_q: None,
        }
    }

    /// ⛔ **A cascade of `sections` IDENTICAL sections**, all at `q`.
    ///
    /// ⚠ **This is not a worse Butterworth, it is a different filter**, and it
    /// is the one a Linkwitz-Riley needs: LR4 is two cascaded second-order
    /// Butterworth sections *of the same Q*, whose squared response is −6 dB at
    /// the corner — which is exactly what makes the two halves sum flat.
    /// Building it from [`butterworth_q`] gives a fourth-order Butterworth,
    /// which is −3 dB at the corner and sums to a bump.
    #[must_use]
    pub fn identical(
        shape: Shape,
        freq_hz: f64,
        q: f64,
        sections: usize,
        sample_rate: f64,
    ) -> Self {
        let sections = sections.clamp(1, MAX_SECTIONS);
        let stages = (0..sections)
            .map(|_| {
                Svf::new(
                    Band {
                        shape,
                        freq_hz,
                        q,
                        gain_db: 0.0,
                    },
                    sample_rate,
                )
            })
            .collect();
        Self {
            stages,
            identical_q: Some(q),
        }
    }

    /// Move it, keeping the state.
    pub fn set(&mut self, shape: Shape, freq_hz: f64, sample_rate: f64) {
        let sections = self.stages.len();
        let identical_q = self.identical_q;
        for (index, stage) in self.stages.iter_mut().enumerate() {
            stage.set(
                Band {
                    shape,
                    freq_hz,
                    q: identical_q.unwrap_or_else(|| butterworth_q(index, sections)),
                    gain_db: 0.0,
                },
                sample_rate,
            );
        }
    }

    /// How many second-order sections.
    #[must_use]
    pub fn sections(&self) -> usize {
        self.stages.len()
    }

    /// Empty every stage.
    pub fn reset(&mut self) {
        for stage in &mut self.stages {
            stage.reset();
        }
    }

    /// One sample through every stage.
    pub fn process(&mut self, input: f64) -> f64 {
        self.stages
            .iter_mut()
            .fold(input, |signal, stage| stage.process(signal))
    }

    /// The realised response of the whole cascade.
    #[must_use]
    pub fn response_at(&self, freq_hz: f64, sample_rate: f64) -> Complex {
        self.stages.iter().fold(Complex::ONE, |product, stage| {
            product * stage.coefficients().response_at(freq_hz, sample_rate)
        })
    }
}

/// ⛔ **The pole Q of section `index` of a Butterworth of `sections` sections.**
///
/// The poles of an order-`2n` Butterworth sit at equal angles on the unit
/// half-circle; the Q of the conjugate pair at angle `θ` from the imaginary
/// axis is `1/(2·cos θ)`. ⚠ An odd order would need a real pole as well, which
/// is why this crate builds even orders only and a "slope" control steps in
/// 12 dB rather than 6.
#[must_use]
pub fn butterworth_q(index: usize, sections: usize) -> f64 {
    if sections <= 1 {
        return core::f64::consts::FRAC_1_SQRT_2;
    }
    #[allow(clippy::cast_precision_loss)]
    let order = (sections * 2) as f64;
    #[allow(clippy::cast_precision_loss)]
    let k = index as f64;
    let theta = core::f64::consts::PI * (2.0f64.mul_add(k, 1.0)) / (2.0 * order);
    1.0 / (2.0 * theta.cos())
}

/// ⛔⛔ **A one-pole's coefficient for a time constant of `seconds` at `sample_rate`** — the one
/// copy (review of M12–M14, slice 11): [`OnePole::set_time`], every follower, glide and decay
/// in the crate solve their time constants here rather than writing it out again. ⚠ Zero (or
/// less) is an instant one, `0.0`, never a division by zero.
#[must_use]
pub fn time_coefficient(seconds: f64, sample_rate: f64) -> f64 {
    if seconds <= 0.0 {
        0.0
    } else {
        (-1.0 / (seconds * sample_rate)).exp()
    }
}

/// ⛔ **A Linkwitz-Riley crossover** — two identical Butterworth sections, so the
/// low and high halves sum flat.
///
/// ⛔ **The high half is polarity-inverted at LR2 and must NOT be at LR4.**
///
/// ⚠ **This comment said the opposite of what the code does**, and the code was
/// right — `a_linkwitz_riley_crossover_sums_flat` proves it at `sections = 2`.
/// The arithmetic: with `D = s² + √2s + 1`, an LR4 half is `1/D²` against
/// `s⁴/D²`, and `|1 + s⁴| = |D|²` at every `s = jω`, so the two halves sum
/// **all-pass on their own**. An LR2 half is `1/(s+1)²` against `s²/(s+1)²`,
/// whose sum nulls at the corner and whose *difference* is the all-pass. Hence
/// `sections % 2 == 1`: odd counts invert, even ones must not.
///
/// ⛔ Getting it the wrong way round gives a crossover that sums to a deep
/// notch at the corner, which is `Wavelyne Multiband`'s whole realism gate.
#[derive(Clone, Debug, Default)]
pub struct LinkwitzRiley {
    /// The low half.
    low: Cascade,
    /// The high half.
    high: Cascade,
    /// Whether the high half is inverted.
    invert_high: bool,
}

impl LinkwitzRiley {
    /// A crossover of `order` dB/oct — 24 for LR4, 48 for LR8.
    ///
    /// ⚠ `sections` is the count of second-order pairs per half: 2 is LR4.
    #[must_use]
    pub fn new(freq_hz: f64, sections: usize, sample_rate: f64) -> Self {
        let sections = sections.clamp(1, MAX_SECTIONS / 2);
        // ⛔ Identical Butterworth sections, NOT the Butterworth pole circle.
        // See `Cascade::identical` for what that difference costs.
        let q = core::f64::consts::FRAC_1_SQRT_2;
        Self {
            low: Cascade::identical(Shape::LowPass, freq_hz, q, sections, sample_rate),
            high: Cascade::identical(Shape::HighPass, freq_hz, q, sections, sample_rate),
            invert_high: sections % 2 == 1,
        }
    }

    /// Move the corner, keeping the state.
    pub fn set_frequency(&mut self, freq_hz: f64, sample_rate: f64) {
        self.low.set(Shape::LowPass, freq_hz, sample_rate);
        self.high.set(Shape::HighPass, freq_hz, sample_rate);
    }

    /// Empty both halves.
    pub fn reset(&mut self) {
        self.low.reset();
        self.high.reset();
    }

    /// Split one sample into `(low, high)`.
    pub fn split(&mut self, input: f64) -> (f64, f64) {
        let low = self.low.process(input);
        let high = self.high.process(input);
        (low, if self.invert_high { -high } else { high })
    }
}

/// ⛔ **A cascade of first-order all-passes** — dispersion, which is what makes
/// a spring drip.
///
/// ▶ **A spring is a delay line whose speed depends on frequency.** A wave
/// travelling down a helical spring arrives late at the bottom and early at the
/// top, so an impulse comes back as a downward *chirp* — the sound everybody
/// recognises as a spring reverb and nobody can get from a delay line. The
/// mechanism is dispersion: group delay that falls with frequency.
///
/// ⛔ **A Schroeder all-pass is NOT this.** [`crate::delay::AllPass`] has a
/// delay line in it and its group delay *oscillates* around that delay with
/// frequency rather than falling — a cascade of them diffuses, which is a
/// different job. Building a spring out of them gives a chirp that goes the
/// wrong way, which is how this was found.
///
/// ⚠ **One pole each, and the whole design is in the coefficient.** For
/// `H(z) = (z⁻¹ − a)/(1 − a·z⁻¹)` the group delay is
/// `(1 − a²) / (1 + a² − 2a·cos ω)` — highest at DC, falling monotonically to
/// Nyquist, and the *ratio* between two frequencies depends only on `a`. See
/// [`Dispersion::group_delay_samples`], which is that formula and is what the
/// gate measures against.
///
/// ⛔ **The MINUS in the numerator is the whole direction of the chirp.** ▶ The
/// obvious-looking `(a + z⁻¹)/(1 + a·z⁻¹)` puts the pole at `−a`, near Nyquist,
/// and its group delay is largest at the TOP of the band — a spring that drips
/// upwards. It was written that way first, and only
/// `the_group_delay_formula_is_the_group_delay_the_audio_has` found it: the
/// formula said 454 samples at 500 Hz and the filter delivered 36.
#[derive(Clone, Debug, Default)]
pub struct Dispersion {
    /// `x[n−1]` and `y[n−1]` per section.
    state: Vec<[f64; 2]>,
    /// The pole, `0.0 ..= 1.0`. Larger disperses more.
    coefficient: f64,
}

impl Dispersion {
    /// A chain of `sections` at `coefficient`. ⛔ Allocates.
    #[must_use]
    pub fn new(sections: usize, coefficient: f64) -> Self {
        Self {
            state: vec![[0.0; 2]; sections],
            coefficient: coefficient.clamp(0.0, 0.999),
        }
    }

    /// How many sections it has.
    #[must_use]
    pub fn sections(&self) -> usize {
        self.state.len()
    }

    /// Move the pole. ⚠ Keeps the state: this is a control, not a rebuild.
    pub fn set_coefficient(&mut self, coefficient: f64) {
        self.coefficient = coefficient.clamp(0.0, 0.999);
    }

    /// Empty it.
    pub fn reset(&mut self) {
        for section in &mut self.state {
            *section = [0.0; 2];
        }
    }

    /// ⛔ **The whole chain's group delay at one frequency**, in samples.
    ///
    /// ⚠ Analytic rather than measured, and it is the same number the audio
    /// path produces — *"when two pieces of code can answer the same question,
    /// add a test that they agree."*
    #[must_use]
    pub fn group_delay_samples(&self, freq_hz: f64, sample_rate: f64) -> f64 {
        let omega = core::f64::consts::TAU * freq_hz / sample_rate;
        let a = self.coefficient;
        let denominator = a.mul_add(a, 1.0) - 2.0 * a * omega.cos();
        if denominator <= 1e-12 {
            return 0.0;
        }
        #[allow(clippy::cast_precision_loss)]
        let sections = self.state.len() as f64;
        sections * a.mul_add(-a, 1.0) / denominator
    }

    /// One sample through every section.
    ///
    /// ⚠ The one-multiply all-pass form: `y = a·(y₋₁ − x) + x₋₁`. Two adds and
    /// one multiply per section, which is what makes a hundred of them per
    /// sample affordable. ⛔ Note the order inside the bracket — see the type's
    /// note on which sign puts the pole where.
    pub fn process(&mut self, input: f64) -> f64 {
        let a = self.coefficient;
        let mut signal = input;
        // ⚠ A multiply and an add, not `mul_add` (a C-runtime call on baseline x86-64; see
        // [`Svf::process`]).
        for section in &mut self.state {
            let out = a * (section[1] - signal) + section[0];
            section[0] = signal;
            section[1] = out;
            signal = out;
        }
        signal
    }

    /// ⛔⛔ **A block through every section, in place — [`Self::process`] a sample at a time, to
    /// the bit** (TASK-655).
    ///
    /// ▶ Each section is a one-pole recurrence: its output waits on its last output, the adder's
    /// and the multiplier's latency a sample, and a sample through the chain is a hundred and
    /// twenty of them back to back. ⚠ So the block goes through [`DISPERSION_GROUP`] sections at
    /// a time, held in registers, as a wavefront: at step `n` section `j` of the group takes
    /// sample `n − j`, the one its feeder made the step before, so every section of the group
    /// moves at once and none waits on another (`run_group`). Then the next group, over the
    /// block the last one left. Each section still takes its samples in order with the same
    /// arithmetic, so every bit is [`Self::process`]'s
    /// (`a_dispersion_block_is_the_samples_to_the_bit`); a spring's chain runs in under half the
    /// time it did a sample at a time.
    pub fn process_block(&mut self, signal: &mut [f64]) {
        let a = self.coefficient;
        let mut groups = self.state.chunks_exact_mut(DISPERSION_GROUP);
        for group in &mut groups {
            run_group(a, group, signal);
        }
        // ⚠ What is left over (none in a spring's 120), a section at a time over the block.
        for section in groups.into_remainder() {
            for sample in signal.iter_mut() {
                let out = a * (section[1] - *sample) + section[0];
                section[0] = *sample;
                section[1] = out;
                *sample = out;
            }
        }
    }
}

/// How many of a [`Dispersion`]'s sections run together in [`Dispersion::process_block`]: as
/// many as keep the adder and the multiplier busy while each waits on its own last output, few
/// enough to stay in registers (measured, TASK-655: 4 was slower than 2, and 12 no faster than 8).
const DISPERSION_GROUP: usize = 8;

/// ⛔ **[`DISPERSION_GROUP`] sections over `signal`, in place, as a wavefront** — see
/// [`Dispersion::process_block`].
///
/// ⚠ At step `n` section `j` takes sample `n − j`: section 0 from `signal`, every other from
/// its feeder's output the step before (its `y` before this step's update), and the last writes
/// sample `n − (G − 1)` back, which section 0 has already read. In the middle every section is
/// busy and the step has no branch; at the ends of the block, where some are not yet started or
/// already done, each section is run from the last to the first so it reads its feeder's
/// output before the feeder moves on.
fn run_group(a: f64, group: &mut [[f64; 2]], signal: &mut [f64]) {
    const G: usize = DISPERSION_GROUP;
    let mut previous = [0.0_f64; G];
    let mut y = [0.0_f64; G];
    for (j, section) in group.iter().enumerate().take(G) {
        previous[j] = section[0];
        y[j] = section[1];
    }
    let frames = signal.len();
    for n in 0..frames + G - 1 {
        if n >= G - 1 && n < frames {
            let input = signal[n];
            let mut next = [0.0_f64; G];
            next[0] = a * (y[0] - input) + previous[0];
            for j in 1..G {
                next[j] = a * (y[j] - y[j - 1]) + previous[j];
            }
            for j in (1..G).rev() {
                previous[j] = y[j - 1];
            }
            previous[0] = input;
            y = next;
            signal[n - (G - 1)] = y[G - 1];
        } else {
            for j in (0..G).rev() {
                if j > n || n - j >= frames {
                    continue;
                }
                let input = if j == 0 { signal[n] } else { y[j - 1] };
                let out = a * (y[j] - input) + previous[j];
                previous[j] = input;
                y[j] = out;
                if j == G - 1 {
                    signal[n - j] = out;
                }
            }
        }
    }
    for (j, section) in group.iter_mut().enumerate().take(G) {
        *section = [previous[j], y[j]];
    }
}

/// ⛔ **A pair of all-pass chains 90° apart** — the analytic signal, in IIR.
///
/// ▶ **What it is for.** A phase rotation that is not a delay: turning a
/// signal's phase by an arbitrary angle at *every* frequency at once. A bass
/// guitar or a kick whose waveform is lopsided — most of its excursion on one
/// side of zero — has several dB of headroom to gain from a rotation that
/// changes nothing anybody can hear, and there is no way to do it with a
/// filter, because a filter's phase shift is frequency-dependent by
/// construction.
///
/// ⚠ **Two chains, neither of which is the input.** Both outputs are all-pass;
/// what is engineered is the *difference* between their phase responses, which
/// is held at 90° ± 0.1° from about `0.005·fs` to `0.495·fs`. So
/// [`Hilbert::process`] at zero degrees is NOT the input — it is an all-pass
/// version of it. ⛔ A device that offers a rotation control must bypass this
/// network entirely at zero rather than run it at zero degrees, or a utility
/// that claims to do nothing is quietly smearing transients. `Wavelyne Utility` does.
///
/// ⚠ **The constants here are `a²`, not `a`.** The published design gives `a`;
/// squaring it is not a detail, because using the published numbers directly
/// leaves the two chains 13° out at the extremes instead of 0.7° — which is a
/// rotation control that is wrong by an eighth of a turn in the top octave and
/// looks perfectly fine on a 1 kHz sine. Each section is
/// `y[n] = a²·(x[n] + y[n−2]) − x[n−2]`, a second-order all-pass with no
/// first-order term: two multiplies and no divide.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hilbert {
    /// The in-phase chain's sections.
    a: [HilbertSection; HILBERT_SECTIONS],
    /// The quadrature chain's sections.
    b: [HilbertSection; HILBERT_SECTIONS],
    /// ⛔ The one-sample delay the quadrature chain is designed around. Without
    /// it the two chains are 90° apart plus half a sample, which drifts with
    /// frequency and is exactly what the design solved for.
    delayed: f64,
    /// Whether the coefficients have been laid in.
    ready: bool,
}

/// How many all-pass sections each of [`Hilbert`]'s two chains has.
pub const HILBERT_SECTIONS: usize = 4;

/// The in-phase chain's `a²` coefficients — the chain fed the DELAYED input.
const HILBERT_A: [f64; HILBERT_SECTIONS] = [
    0.479_400_865_588_840,
    0.876_218_493_539_310,
    0.976_597_589_508_199,
    0.997_499_255_935_549,
];

/// The quadrature chain's `a²` coefficients — the chain fed the input direct.
const HILBERT_B: [f64; HILBERT_SECTIONS] = [
    0.161_758_498_367_701,
    0.733_028_932_341_490,
    0.945_349_700_329_113,
    0.990_599_156_684_529,
];

/// One second-order all-pass with no first-order term.
#[derive(Clone, Copy, Debug, Default)]
pub struct HilbertSection {
    /// `a²`.
    coefficient: f64,
    /// `x[n−1]`, `x[n−2]`.
    input: [f64; 2],
    /// `y[n−1]`, `y[n−2]`.
    output: [f64; 2],
}

impl HilbertSection {
    /// One sample through.
    fn process(&mut self, input: f64) -> f64 {
        // ⚠ A multiply and an add, not `mul_add` — see [`Svf::process`].
        let out = self.coefficient * (input + self.output[1]) - self.input[1];
        self.input[1] = self.input[0];
        self.input[0] = input;
        self.output[1] = self.output[0];
        self.output[0] = out;
        out
    }

    /// Empty it.
    fn reset(&mut self) {
        self.input = [0.0; 2];
        self.output = [0.0; 2];
    }
}

impl Hilbert {
    /// A pair with its coefficients laid in and its state empty.
    ///
    /// ⚠ **Rate-independent**, unlike every other filter here: the design is in
    /// normalised frequency, so 44.1 kHz and 96 kHz get the same 90° across the
    /// same *fraction* of the band. That is the right answer for a phase
    /// rotation and it is worth saying, because it is the only primitive in
    /// this module that does not take a sample rate.
    #[must_use]
    pub fn new() -> Self {
        let mut pair = Self::default();
        for (section, coefficient) in pair.a.iter_mut().zip(HILBERT_A) {
            section.coefficient = coefficient;
        }
        for (section, coefficient) in pair.b.iter_mut().zip(HILBERT_B) {
            section.coefficient = coefficient;
        }
        pair.ready = true;
        pair
    }

    /// Empty both chains.
    pub fn reset(&mut self) {
        for section in &mut self.a {
            section.reset();
        }
        for section in &mut self.b {
            section.reset();
        }
        self.delayed = 0.0;
    }

    /// One sample in; the in-phase and quadrature pair out.
    ///
    /// ⚠ `(in_phase, quadrature)`, where the quadrature output **leads** the
    /// in-phase one by 90° — measured, and asserted by
    /// `the_hilbert_pair_is_ninety_degrees_apart_across_the_band`. Both are
    /// all-pass; see the type's note.
    pub fn process(&mut self, input: f64) -> (f64, f64) {
        if !self.ready {
            return (input, 0.0);
        }
        let mut in_phase = self.delayed;
        for section in &mut self.a {
            in_phase = section.process(in_phase);
        }
        let mut quadrature = input;
        for section in &mut self.b {
            quadrature = section.process(quadrature);
        }
        self.delayed = input;
        (in_phase, quadrature)
    }

    /// ⛔ **One sample, rotated by `radians`.**
    ///
    /// ⚠ The whole point is that the magnitude does not change. A rotation is a
    /// unit-modulus multiply on the analytic signal, so `cos` against `sin` on
    /// a quadrature pair is exactly it.
    pub fn rotate(&mut self, input: f64, radians: f64) -> f64 {
        self.rotate_by(input, radians.cos(), radians.sin())
    }

    /// ⛔ **The same rotation, with its `cos` and `sin` already taken.**
    ///
    /// ⚠ For a caller that rotates every sample by an angle that only moves
    /// per block — `Wavelyne Utility` — so the two transcendentals are paid once a block
    /// rather than once a sample per channel. The same arithmetic as
    /// [`Self::rotate`], so the same bits.
    pub fn rotate_by(&mut self, input: f64, cos: f64, sin: f64) -> f64 {
        let (in_phase, quadrature) = self.process(input);
        cos.mul_add(in_phase, sin * quadrature)
    }
}

/// A one-pole low-pass, for damping, smoothing and envelope shaping.
///
/// ⚠ **Not a filter you would put in a signal path**, and it is here because
/// half the devices need a gentle 6 dB/oct somewhere that is not the audio: a
/// reverb line's damping, a meter's ballistics, a parameter's de-zipper.
#[derive(Clone, Copy, Debug, Default)]
pub struct OnePole {
    /// The pole.
    a: f64,
    /// The state.
    z: f64,
}

impl OnePole {
    /// A one-pole with a −3 dB point at `freq_hz`.
    #[must_use]
    pub fn new(freq_hz: f64, sample_rate: f64) -> Self {
        let mut pole = Self { a: 0.0, z: 0.0 };
        pole.set_frequency(freq_hz, sample_rate);
        pole
    }

    /// A one-pole that reaches 63 % of a step in `seconds`.
    #[must_use]
    pub fn from_time(seconds: f64, sample_rate: f64) -> Self {
        let mut pole = Self { a: 0.0, z: 0.0 };
        pole.set_time(seconds, sample_rate);
        pole
    }

    /// Move the corner.
    pub fn set_frequency(&mut self, freq_hz: f64, sample_rate: f64) {
        let nyquist = sample_rate * 0.5;
        let freq = freq_hz.clamp(0.001, nyquist * 0.999);
        self.a = (-core::f64::consts::TAU * freq / sample_rate).exp();
    }

    /// Move the time constant. ⚠ Zero seconds is an instant follower, not a
    /// division by zero.
    pub fn set_time(&mut self, seconds: f64, sample_rate: f64) {
        self.a = time_coefficient(seconds, sample_rate);
    }

    /// Empty it.
    pub fn reset(&mut self) {
        self.z = 0.0;
    }

    /// Set the state, so a follower can start where the signal already is
    /// rather than sliding up from silence.
    pub fn prime(&mut self, value: f64) {
        self.z = value;
    }

    /// What it is holding.
    #[must_use]
    pub const fn value(&self) -> f64 {
        self.z
    }

    /// One sample through.
    pub fn process(&mut self, input: f64) -> f64 {
        // ⛔ Flushed — see [`flush_denormal`].
        // ⚠ A multiply and an add, not `mul_add` — see [`Svf::process`].
        self.z = flush_denormal(self.a * (self.z - input) + input);
        self.z
    }
}

/// ⛔ **A DC blocker**, because every nonlinearity in this crate makes DC.
///
/// ⚠ A wavefolder with an offset, an asymmetric diode stage, a bias control:
/// each produces a constant that costs headroom in everything downstream and
/// that a producer cannot see on a meter. One pole at 5 Hz, everywhere.
#[derive(Clone, Copy, Debug)]
pub struct DcBlocker {
    /// The pole position.
    r: f64,
    /// Last input.
    x1: f64,
    /// Last output.
    y1: f64,
}

impl Default for DcBlocker {
    fn default() -> Self {
        Self {
            r: 0.9995,
            x1: 0.0,
            y1: 0.0,
        }
    }
}

impl DcBlocker {
    /// A blocker with its corner at `freq_hz`.
    #[must_use]
    pub fn new(freq_hz: f64, sample_rate: f64) -> Self {
        Self {
            r: (-core::f64::consts::TAU * freq_hz / sample_rate).exp(),
            x1: 0.0,
            y1: 0.0,
        }
    }

    /// Empty it.
    pub fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    /// One sample through.
    pub fn process(&mut self, input: f64) -> f64 {
        // ⛔ Flushed — see [`flush_denormal`]. The pole sits a few hertz from
        // one, so this is the slowest-decaying state in the crate.
        // ⚠ A multiply and an add, not `mul_add` — see [`Svf::process`].
        let output = flush_denormal(self.r * self.y1 + (input - self.x1));
        self.x1 = input;
        self.y1 = output;
        output
    }
}

/// ⛔ **A shelf or a bell whose GAIN moves every sample** — TASK-625 and TASK-626: `Wavelyne
/// Multiband`'s adaptive phase (a cascade of shelves, one at each crossover) and its floating
/// bands, and `Wavelyne De-Esser`'s reductions, each a gain that a detector moves sample by
/// sample.
///
/// ▶ A whole design is a `tan` and a `powf`; these take a design made ONCE at 0 dB (so `g` holds
/// the prewarped frequency and `k` the damping) and move only what the gain moves — a square
/// root and a few multiplies, the [`Coefficients::normalised_band_pass`] trick for three more
/// shapes. ⚠ `amplitude` is [`Band::coefficients`]' `a`: the square root of the linear gain.
/// ⛔ At an amplitude of exactly 1 each is the identity, to the bit: `m0` is 1 and the other two
/// mixes are 0.
impl Coefficients {
    /// The low shelf this was designed as (at 0 dB), at `amplitude`.
    #[must_use]
    pub fn low_shelf_moved(self, amplitude: f64) -> Self {
        let a = amplitude.max(1e-9);
        Self {
            g: self.g / a.sqrt(),
            k: self.k,
            m0: 1.0,
            m1: self.k * (a - 1.0),
            m2: a.mul_add(a, -1.0),
        }
    }

    /// The high shelf this was designed as (at 0 dB), at `amplitude`.
    #[must_use]
    pub fn high_shelf_moved(self, amplitude: f64) -> Self {
        let a = amplitude.max(1e-9);
        Self {
            g: self.g * a.sqrt(),
            k: self.k,
            m0: a * a,
            m1: self.k * (1.0 - a) * a,
            m2: a.mul_add(-a, 1.0),
        }
    }

    /// The bell this was designed as (at 0 dB), at `amplitude`.
    #[must_use]
    pub fn bell_moved(self, amplitude: f64) -> Self {
        let a = amplitude.max(1e-9);
        let k = self.k / a;
        Self {
            g: self.g,
            k,
            m0: 1.0,
            m1: k * a.mul_add(a, -1.0),
            m2: 0.0,
        }
    }
}

#[cfg(test)]
mod moved_tests {
    use super::*;

    #[test]
    fn a_moved_shelf_or_bell_is_the_one_designed_at_that_gain() {
        // ⛔ The moved forms against a whole design at the same gain, and the identity at 0 dB.
        let rate = 48_000.0;
        for gain_db in [-24.0, -6.0, 0.0, 3.0, 12.0] {
            let a = 10.0_f64.powf(gain_db / 40.0);
            for (moved, designed) in [
                (
                    Band::low_shelf(300.0, 0.7, 0.0)
                        .coefficients(rate)
                        .low_shelf_moved(a),
                    Band::low_shelf(300.0, 0.7, gain_db).coefficients(rate),
                ),
                (
                    Band::high_shelf(5_000.0, 0.9, 0.0)
                        .coefficients(rate)
                        .high_shelf_moved(a),
                    Band::high_shelf(5_000.0, 0.9, gain_db).coefficients(rate),
                ),
                (
                    Band::bell(1_200.0, 2.0, 0.0)
                        .coefficients(rate)
                        .bell_moved(a),
                    Band::bell(1_200.0, 2.0, gain_db).coefficients(rate),
                ),
            ] {
                for probe in [40.0, 300.0, 1_200.0, 5_000.0, 16_000.0] {
                    let (m, d) = (
                        moved.magnitude_db_at(probe, rate),
                        designed.magnitude_db_at(probe, rate),
                    );
                    assert!(
                        (m - d).abs() < 1e-9,
                        "{gain_db} dB at {probe} Hz: {m} against {d}"
                    );
                }
            }
        }
        // ⚠ At 0 dB the sample comes back to the bit.
        let mut svf = Svf::default();
        svf.set_coefficients(
            Band::low_shelf(300.0, 0.7, 0.0)
                .coefficients(rate)
                .low_shelf_moved(1.0),
        );
        for x in [0.1, -0.73, 0.333_333_3, 1.0e-7] {
            assert_eq!(svf.process(x).to_bits(), x.to_bits());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    /// ⛔ TASK-655: **a dispersion chain run a block at a time is the chain run a sample at a
    /// time, to the bit** — one section, a few, a group and one over, two groups and one over,
    /// and a spring's hundred and twenty, in blocks shorter and longer than a group and than the
    /// chain, a block of one among them.
    #[test]
    fn a_dispersion_block_is_the_samples_to_the_bit() {
        for sections in [1, 3, 8, 9, 17, 120] {
            let mut by_sample = Dispersion::new(sections, 0.62);
            let mut by_block = Dispersion::new(sections, 0.62);
            let mut noise = crate::rng::stream(9, "test/filter/dispersion");
            let input: Vec<f64> = (0..5_000).map(|_| noise.bipolar()).collect();
            let want: Vec<f64> = input.iter().map(|x| by_sample.process(*x)).collect();
            let mut got = input.clone();
            let mut at = 0;
            for size in [1, 2, 7, 8, 64, 129, 500].iter().cycle() {
                if at >= got.len() {
                    break;
                }
                let end = (at + size).min(got.len());
                by_block.process_block(&mut got[at..end]);
                at = end;
            }
            for (n, (g, w)) in got.iter().zip(&want).enumerate() {
                assert_eq!(g.to_bits(), w.to_bits(), "{sections} sections, frame {n}");
            }
        }
    }

    /// ⛔ TASK-655: **the filter core without `mul_add` is the fused one within rounding** — the
    /// fused form written out here, every shape at a gentle and a ringing Q, a noise through both,
    /// apart by no more than rounding's share of the signal, and the taps the same.
    #[test]
    fn the_filter_core_is_its_fused_self_within_rounding() {
        let fused = |coefficients: Coefficients, state: &mut (f64, f64), input: f64| -> f64 {
            let Coefficients { g, k, m0, m1, m2 } = coefficients;
            let a1 = 1.0 / g.mul_add(g + k, 1.0);
            let a2 = g * a1;
            let a3 = g * a2;
            let v3 = input - state.1;
            let v1 = a1.mul_add(state.0, a2 * v3);
            let v2 = a3.mul_add(v3, a2.mul_add(state.0, state.1));
            state.0 = flush_denormal(2.0f64.mul_add(v1, -state.0));
            state.1 = flush_denormal(2.0f64.mul_add(v2, -state.1));
            m2.mul_add(v2, m0.mul_add(input, m1 * v1))
        };
        let mut worst = 0.0_f64;
        for shape in [
            Shape::LowPass,
            Shape::HighPass,
            Shape::BandPass,
            Shape::Notch,
            Shape::AllPass,
            Shape::Bell,
            Shape::LowShelf,
            Shape::HighShelf,
        ] {
            for (freq_hz, q) in [(40.0, 0.7), (1_000.0, 12.0), (15_000.0, 2.0)] {
                let band = Band {
                    shape,
                    freq_hz,
                    q,
                    gain_db: 9.0,
                };
                let mut svf = Svf::new(band, RATE);
                let mut state = (0.0, 0.0);
                let mut noise = crate::rng::stream(7, "test/filter/plain");
                for _ in 0..20_000 {
                    let x = noise.bipolar();
                    let plain = svf.process(x);
                    let reference = fused(band.coefficients(RATE), &mut state, x);
                    worst = worst.max((plain - reference).abs());
                }
            }
        }
        assert!(worst < 1e-9, "the plain core moved by {worst:e}");
    }

    /// ⛔ **A section run with its gains solved elsewhere is the section, to the bit**
    /// ([`Svf::process_solved`], the budget, 2026-11-15): every shape, a low and a high
    /// frequency, a tame and a sharp Q, the design moving every sample as `Wavelyne Filter`
    /// moves it.
    #[test]
    fn a_solved_section_is_the_section_to_the_bit() {
        for shape in [
            Shape::LowPass,
            Shape::HighPass,
            Shape::BandPass,
            Shape::Notch,
            Shape::AllPass,
            Shape::Bell,
            Shape::LowShelf,
            Shape::HighShelf,
        ] {
            for (freq_hz, q) in [(40.0, 0.7), (1_000.0, 12.0), (15_000.0, 2.0)] {
                let mut own = Svf::default();
                let mut solved = Svf::default();
                let mut noise = crate::rng::stream(11, "test/filter/solved");
                for at in 0..20_000_u32 {
                    let band = Band {
                        shape,
                        freq_hz: freq_hz * (1.0 + 0.5 * f64::from(at % 97) / 97.0),
                        q,
                        gain_db: 9.0,
                    };
                    let coefficients = band.coefficients(RATE);
                    own.set_coefficients(coefficients);
                    solved.set_coefficients(coefficients);
                    let x = noise.bipolar();
                    let a = own.process(x);
                    let b = solved.process_solved(x, coefficients.gains());
                    assert_eq!(
                        a.to_bits(),
                        b.to_bits(),
                        "{shape:?} at {freq_hz} Hz, Q {q}, sample {at}"
                    );
                }
            }
        }
    }

    /// The measured magnitude of a filter at one frequency, by Goertzel over a
    /// settled sine. ⚠ The first half is discarded so the answer is the steady
    /// state rather than the transient.
    fn measured_db(svf: &mut Svf, freq_hz: f64) -> f64 {
        let cycles = 200.0;
        let samples = ((cycles * RATE / freq_hz) as usize).clamp(4_096, 400_000);
        let omega = core::f64::consts::TAU * freq_hz / RATE;
        let mut real = 0.0;
        let mut imag = 0.0;
        let mut energy = 0.0;
        for n in 0..samples {
            #[allow(clippy::cast_precision_loss)]
            let phase = omega * n as f64;
            let input = phase.sin();
            let output = svf.process(input);
            if n >= samples / 2 {
                real += output * phase.cos();
                imag += output * phase.sin();
                energy += input * input;
            }
        }
        let magnitude = real.hypot(imag) / energy.max(1e-30);
        20.0 * magnitude.log10()
    }

    #[test]
    fn a_held_svf_is_the_svf_to_rounding() {
        // ⛔ TASK-636: `HeldSvf` is `Svf` with its reciprocal held and its arithmetic plain —
        // the same filter, every mode and tap, to a few units in the last place.
        let mut seed = 0x2545_f491_u32;
        let mut noise = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            f64::from(seed) / f64::from(u32::MAX) - 0.5
        };
        let input: Vec<f64> = (0..48_000).map(|_| noise()).collect();
        for band in [
            Band::low_pass(40.0, 0.54),
            Band::high_pass(9_000.0, 1.31),
            Band::low_pass(16_000.0, core::f64::consts::FRAC_1_SQRT_2),
            Band::bell(1_000.0, 4.0, 9.0),
            Band::low_shelf(120.0, 0.7, -6.0),
        ] {
            let mut plain = Svf::new(band, RATE);
            let mut held = HeldSvf::default();
            held.set(band, RATE);
            let mut taps = Svf::new(band, RATE);
            let mut held_taps = HeldSvf::default();
            held_taps.set(band, RATE);
            let mut worst = 0.0_f64;
            for x in &input {
                worst = worst.max((plain.process(*x) - held.process(*x)).abs());
                let (a, b) = (taps.process_taps(*x), held_taps.process_taps(*x));
                for (p, q) in [(a.low, b.low), (a.band, b.band), (a.high, b.high)] {
                    worst = worst.max((p - q).abs());
                }
            }
            assert!(worst < 1e-12, "{band:?}: {worst:e} apart");
        }
    }

    #[test]
    fn a_bell_lifts_by_exactly_its_gain_at_its_centre() {
        for gain in [-18.0, -6.0, 3.0, 12.0] {
            let band = Band::bell(1_000.0, 1.0, gain);
            let analytic = band.coefficients(RATE).magnitude_db_at(1_000.0, RATE);
            assert!(
                (analytic - gain).abs() < 0.01,
                "{gain} dB bell answered {analytic} dB"
            );
        }
    }

    #[test]
    fn the_measured_filter_agrees_with_the_curve_the_panel_draws() {
        // ⛔ Check 8's shape, at the level of the filter core: the analytic
        // response and the running filter are two answers to one question.
        let bands = [
            Band::bell(800.0, 2.0, 9.0),
            Band::bell(4_000.0, 0.7, -12.0),
            Band::low_shelf(120.0, 0.7, 6.0),
            Band::high_shelf(6_000.0, 0.7, -8.0),
            Band::low_pass(2_000.0, core::f64::consts::FRAC_1_SQRT_2),
            Band::high_pass(200.0, core::f64::consts::FRAC_1_SQRT_2),
        ];
        for band in bands {
            for probe in [60.0, 250.0, 1_000.0, 3_500.0, 9_000.0, 15_000.0] {
                let mut svf = Svf::new(band, RATE);
                let measured = measured_db(&mut svf, probe);
                let analytic = band.coefficients(RATE).magnitude_db_at(probe, RATE);
                assert!(
                    (measured - analytic).abs() < 0.05,
                    "{band:?} at {probe} Hz: measured {measured:.4} dB, curve {analytic:.4} dB"
                );
            }
        }
    }

    #[test]
    fn an_all_pass_is_flat_and_a_notch_is_not() {
        let all_pass = Band {
            shape: Shape::AllPass,
            freq_hz: 1_000.0,
            q: 1.0,
            gain_db: 0.0,
        };
        for probe in [50.0, 500.0, 1_000.0, 5_000.0, 18_000.0] {
            let db = all_pass.coefficients(RATE).magnitude_db_at(probe, RATE);
            assert!(db.abs() < 0.001, "all-pass at {probe} Hz answered {db} dB");
        }
        let notch = Band {
            shape: Shape::Notch,
            freq_hz: 1_000.0,
            q: 4.0,
            gain_db: 0.0,
        };
        assert!(notch.coefficients(RATE).magnitude_db_at(1_000.0, RATE) < -60.0);
    }

    #[test]
    fn a_band_above_nyquist_is_clamped_rather_than_infinite() {
        // ⚠ A 96 kHz project opened at 44.1 kHz. `tan(π/2)` is unbounded and a
        // single NaN in the state poisons every sample after it.
        let band = Band::low_pass(40_000.0, 0.7);
        let mut svf = Svf::new(band, RATE);
        let mut output = 0.0;
        for n in 0..1_000 {
            output = svf.process(if n == 0 { 1.0 } else { 0.0 });
            assert!(output.is_finite(), "sample {n} was {output}");
        }
        let _ = output;
    }

    #[test]
    fn a_zero_q_is_clamped_rather_than_a_divide_by_zero() {
        let band = Band {
            shape: Shape::Bell,
            freq_hz: 1_000.0,
            q: 0.0,
            gain_db: 6.0,
        };
        let mut svf = Svf::new(band, RATE);
        for _ in 0..256 {
            assert!(svf.process(0.5).is_finite());
        }
    }

    #[test]
    fn the_three_taps_are_one_pass_of_the_integrators() {
        // ⚠ Running `process` three times would advance the state three times
        // and answer three different filters.
        let band = Band::low_pass(1_000.0, 0.7);
        let mut taps_filter = Svf::new(band, RATE);
        let mut low_only = Svf::new(band, RATE);
        for n in 0..512 {
            let input = if n == 0 { 1.0 } else { 0.0 };
            let taps = taps_filter.process_taps(input);
            let low = low_only.process(input);
            assert!((taps.low - low).abs() < 1e-12);
        }
    }

    /// The phase of `signal` at `freq_hz`, in degrees.
    fn phase_at(signal: &[f64], freq_hz: f64, sample_rate: f64) -> f64 {
        let omega = core::f64::consts::TAU * freq_hz / sample_rate;
        let mut real = 0.0;
        let mut imag = 0.0;
        for (n, value) in signal.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let phase = omega * n as f64;
            real += value * phase.cos();
            imag -= value * phase.sin();
        }
        imag.atan2(real).to_degrees()
    }

    /// The magnitude of `signal` at `freq_hz`.
    fn magnitude_at(signal: &[f64], freq_hz: f64, sample_rate: f64) -> f64 {
        let omega = core::f64::consts::TAU * freq_hz / sample_rate;
        let mut real = 0.0;
        let mut imag = 0.0;
        for (n, value) in signal.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let phase = omega * n as f64;
            real += value * phase.cos();
            imag -= value * phase.sin();
        }
        #[allow(clippy::cast_precision_loss)]
        let length = signal.len() as f64;
        2.0 * real.hypot(imag) / length
    }

    #[test]
    fn dispersion_delays_the_bass_more_than_the_top() {
        // ⛔⛔ **THE MECHANISM A SPRING REVERB IS**, and the direction is the
        // whole thing. ▶ A cascade of Schroeder all-passes was tried first and
        // chirps UPWARDS — its group delay oscillates around its delay rather
        // than falling — so a spring built from one drips backwards. Nothing
        // but a measurement in two bands would have caught it.
        let chain = Dispersion::new(120, 0.780_649);
        let low = chain.group_delay_samples(500.0, RATE);
        let high = chain.group_delay_samples(4_000.0, RATE);
        assert!(
            low > high * 4.5,
            "500 Hz was delayed {low:.1} samples and 4 kHz {high:.1} — that is not a chirp"
        );
    }

    #[test]
    fn the_group_delay_formula_is_the_group_delay_the_audio_has() {
        // ⛔ *"When two pieces of code can answer the same question, add a test
        // that they agree."* The formula is what `Wavelyne Spring` designs against and
        // what the gate reads; the audio path is what a producer hears. A
        // formula that drifted from the filter would be a spring whose panel
        // and sound disagree.
        //
        // ⚠ Measured as the centre of energy of the band-limited impulse
        // response, which is group delay without differentiating a noisy phase.
        let sections = 60;
        let coefficient = 0.78;
        let mut chain = Dispersion::new(sections, coefficient);
        let frames = 1 << 14;
        let response: Vec<f64> = (0..frames)
            .map(|n| chain.process(if n == 0 { 1.0 } else { 0.0 }))
            .collect();

        for probe in [500.0_f64, 1_000.0, 4_000.0] {
            let q = core::f64::consts::FRAC_1_SQRT_2;
            let mut pass = Svf::new(Band::high_pass(probe * 0.7, q), RATE);
            let mut stop = Svf::new(Band::low_pass(probe * 1.4, q), RATE);
            let mut weighted = 0.0;
            let mut total = 0.0;
            for (index, sample) in response.iter().enumerate() {
                let banded = stop.process(pass.process(*sample));
                let energy = banded * banded;
                #[allow(clippy::cast_precision_loss)]
                {
                    weighted += energy * index as f64;
                }
                total += energy;
            }
            let measured = weighted / total;
            let predicted = Dispersion::new(sections, coefficient).group_delay_samples(probe, RATE);
            // ⚠ The band is an octave wide and the group delay changes across
            // it, so the tolerance is a fifth rather than a percent.
            assert!(
                (measured - predicted).abs() < predicted * 0.25,
                "at {probe} Hz the formula says {predicted:.1} samples and the filter did {measured:.1}"
            );
        }
    }

    #[test]
    fn dispersion_is_all_pass() {
        // ⚠ The property that lets a hundred of them sit in a signal path: they
        // move energy in time and never in level.
        let mut chain = Dispersion::new(40, 0.8);
        let frames = 1 << 14;
        let out: Vec<f64> = (0..frames)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 1_000.0 * n as f64 / RATE;
                chain.process(0.5 * phase.sin())
            })
            .collect();
        let measured = magnitude_at(&out[frames / 2..], 1_000.0, RATE);
        let db = 20.0 * (measured / 0.5).log10();
        assert!(db.abs() < 0.05, "the chain moved the level by {db:.4} dB");
    }

    #[test]
    fn the_hilbert_pair_is_ninety_degrees_apart_across_the_band() {
        // ⛔ **The one property the network exists for.** ⚠ And the one that
        // passes at 1 kHz whatever the coefficients are: the published design
        // gives `a`, and feeding those numbers in as `a²` leaves the pair 13°
        // out at the extremes while looking perfect in the middle. So this
        // probes the ENDS of the band, which is where a wrong constant shows.
        let mut worst: f64 = 0.0;
        for probe in [240.0, 500.0, 1_000.0, 4_000.0, 10_000.0, 18_000.0, 22_000.0] {
            let mut pair = Hilbert::new();
            let frames = 16_384;
            let mut in_phase = Vec::with_capacity(frames);
            let mut quadrature = Vec::with_capacity(frames);
            for n in 0..frames {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * probe * n as f64 / RATE;
                let (i, q) = pair.process(phase.sin());
                in_phase.push(i);
                quadrature.push(q);
            }
            // ⚠ The second half only: the chains have to settle.
            let settled = frames / 2;
            let difference = phase_at(&quadrature[settled..], probe, RATE)
                - phase_at(&in_phase[settled..], probe, RATE);
            let normalised = (difference + 540.0) % 360.0 - 180.0;
            worst = worst.max((normalised.abs() - 90.0).abs());
        }
        assert!(worst < 1.0, "the pair was {worst:.3}° off 90° at its worst");
    }

    #[test]
    fn a_rotation_does_not_change_the_level() {
        // ⛔ **What makes a phase rotation usable at all.** A producer reaches
        // for one to buy headroom on a lopsided waveform; one that changed the
        // level would just be a gain with a confusing name.
        for degrees in [0.0, 45.0, 90.0, 135.0, 180.0, -60.0] {
            for probe in [80.0, 1_000.0, 9_000.0] {
                let mut pair = Hilbert::new();
                let frames = 16_384;
                let radians = f64::to_radians(degrees);
                let out: Vec<f64> = (0..frames)
                    .map(|n| {
                        #[allow(clippy::cast_precision_loss)]
                        let phase = core::f64::consts::TAU * probe * n as f64 / RATE;
                        pair.rotate(0.5 * phase.sin(), radians)
                    })
                    .collect();
                let measured = magnitude_at(&out[frames / 2..], probe, RATE);
                let db = 20.0 * (measured / 0.5).log10();
                assert!(
                    db.abs() < 0.1,
                    "{degrees}° at {probe} Hz moved the level by {db:.4} dB"
                );
            }
        }
    }

    #[test]
    fn a_linkwitz_riley_crossover_sums_flat() {
        // ⛔ `Wavelyne Multiband`'s realism gate in miniature: unity bands sum to ±0.01 dB
        // across every crossover region. A missing polarity inversion gives a
        // deep notch at the corner instead.
        let mut crossover = LinkwitzRiley::new(1_000.0, 2, RATE);
        let length = 8_192;
        let mut summed = vec![0.0_f64; length];
        for (n, slot) in summed.iter_mut().enumerate() {
            let input = if n == 0 { 1.0 } else { 0.0 };
            let (low, high) = crossover.split(input);
            *slot = low + high;
        }
        // The sum of an LR crossover is an all-pass: flat magnitude everywhere.
        for probe in [100.0, 500.0, 900.0, 1_000.0, 1_100.0, 4_000.0, 12_000.0] {
            let omega = core::f64::consts::TAU * probe / RATE;
            let mut real = 0.0;
            let mut imag = 0.0;
            for (n, value) in summed.iter().enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let phase = omega * n as f64;
                real += value * phase.cos();
                imag -= value * phase.sin();
            }
            let db = 20.0 * real.hypot(imag).log10();
            assert!(db.abs() < 0.01, "sum at {probe} Hz was {db:.5} dB");
        }
    }

    #[test]
    fn butterworth_qs_are_the_circle_and_not_a_repeated_value() {
        // ⚠ The bug this guards: N stages of Q = 0.707 is not an order-2N
        // Butterworth, it is a droop.
        let two = [butterworth_q(0, 2), butterworth_q(1, 2)];
        assert!((two[0] - 0.541_196).abs() < 1e-5, "{:?}", two[0]);
        assert!((two[1] - 1.306_563).abs() < 1e-5, "{:?}", two[1]);
        assert!((butterworth_q(0, 1) - core::f64::consts::FRAC_1_SQRT_2).abs() < 1e-12);
    }

    #[test]
    fn a_cascade_is_the_product_of_its_stages() {
        let cascade = Cascade::butterworth(Shape::LowPass, 1_000.0, 4, RATE);
        assert_eq!(cascade.sections(), 4);
        // 8th order: 48 dB/oct, so an octave above the corner is about −48 dB.
        let corner = 20.0 * cascade.response_at(1_000.0, RATE).abs().log10();
        let octave = 20.0 * cascade.response_at(2_000.0, RATE).abs().log10();
        assert!((corner - -3.0).abs() < 0.5, "corner {corner}");
        assert!((octave - -48.0).abs() < 3.0, "an octave up {octave}");
    }

    #[test]
    fn a_cascade_is_clamped_to_something_a_file_cannot_blow_up() {
        let cascade = Cascade::butterworth(Shape::LowPass, 1_000.0, 100_000, RATE);
        assert_eq!(cascade.sections(), MAX_SECTIONS);
        let none = Cascade::butterworth(Shape::LowPass, 1_000.0, 0, RATE);
        assert_eq!(none.sections(), 1);
    }

    #[test]
    fn the_dc_blocker_removes_a_constant_and_keeps_the_signal() {
        let mut blocker = DcBlocker::new(5.0, RATE);
        // ⚠ The PEAK over a whole cycle, not the last sample: a 1 kHz tone read
        // at whichever sample the loop stopped on is a test of where the loop
        // stopped.
        let mut peak = 0.0_f64;
        for n in 0..(RATE as usize) {
            #[allow(clippy::cast_precision_loss)]
            let tone = (core::f64::consts::TAU * 1_000.0 * n as f64 / RATE).sin();
            let out = blocker.process(tone + 0.5);
            if n > RATE as usize / 2 {
                peak = peak.max(out.abs());
            }
        }
        // After a second the constant is gone and the tone is still there.
        assert!(peak > 0.9, "the tone went with the DC: {peak}");
        let mean: f64 = (0..4_800)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let tone = (core::f64::consts::TAU * 1_000.0 * n as f64 / RATE).sin();
                blocker.process(tone + 0.5)
            })
            .sum::<f64>()
            / 4_800.0;
        assert!(mean.abs() < 0.01, "residual DC {mean}");
    }

    #[test]
    fn a_one_pole_reaches_63_percent_in_its_time_constant() {
        let mut pole = OnePole::from_time(0.010, RATE);
        for _ in 0..(0.010 * RATE) as usize {
            pole.process(1.0);
        }
        assert!(
            (pole.value() - 0.632).abs() < 0.01,
            "after one tau: {}",
            pole.value()
        );
    }

    #[test]
    fn a_zero_time_one_pole_follows_instantly() {
        let mut pole = OnePole::from_time(0.0, RATE);
        assert!((pole.process(0.75) - 0.75).abs() < 1e-12);
    }

    #[test]
    fn a_decaying_state_goes_to_zero_rather_than_through_the_subnormals() {
        // ⛔⛔ **CRD20 — A TAIL THAT DECAYS FOR LONG ENOUGH REACHES THE
        // SUBNORMALS, AND ON x86 A SUBNORMAL COSTS A HUNDRED TIMES A NORMAL.**
        //
        // ▶ Every one of these is a feedback loop that multiplies its state
        // by something below one on every sample of silence. In `f64` that
        // takes a few seconds of quiet to reach 1e-308, and from there the
        // arithmetic crawls until the value finally rounds to zero — on the
        // audio thread, after a track stops. FTZ/DAZ in the callback is the
        // audio engine's to set; these are the loops this crate owns, and
        // each flushes itself.
        let mut pole = OnePole::new(100.0, RATE);
        pole.process(1.0);
        let mut svf = Svf::new(Band::low_pass(200.0, 0.707), RATE);
        svf.process(1.0);
        let mut resonant = Svf::new(Band::band_pass(100.0, 8.0), RATE);
        resonant.process(1.0);
        let mut blocker = DcBlocker::new(5.0, RATE);
        blocker.process(1.0);
        // ⚠ Twenty seconds: a 5 Hz blocker's pole is 0.99935, so it takes
        // about fifteen to fall past `FLUSH_BELOW` — the slowest state here.
        for sample in 0..960_000 {
            pole.process(0.0);
            svf.process(0.0);
            resonant.process(0.0);
            blocker.process(0.0);
            for (name, value) in [
                ("one-pole", pole.z),
                ("svf ic1", svf.ic1),
                ("svf ic2", svf.ic2),
                ("resonant ic1", resonant.ic1),
                ("resonant ic2", resonant.ic2),
                ("dc blocker y1", blocker.y1),
                ("dc blocker x1", blocker.x1),
            ] {
                assert!(
                    !value.is_subnormal(),
                    "the {name} state was subnormal ({value:e}) after {sample} samples of silence"
                );
            }
        }
        // ⚠ And it is ZERO at the end, not merely small.
        assert_eq!(pole.z, 0.0);
        assert_eq!(svf.ic1, 0.0);
        assert_eq!(blocker.y1, 0.0);
    }

    #[test]
    fn the_flush_does_not_touch_a_signal_anybody_could_hear() {
        // ⚠ The presence half: a flush that also zeroed a quiet signal would
        // be a gate with the wrong name. −300 dB is still passed.
        let mut pole = OnePole::new(1_000.0, RATE);
        let tiny = 1e-15;
        let mut out = 0.0;
        for _ in 0..4_800 {
            out = pole.process(tiny);
        }
        assert!((out - tiny).abs() < tiny * 1e-6, "{out:e}");
    }
}
