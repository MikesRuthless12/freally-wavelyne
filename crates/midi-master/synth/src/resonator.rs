//! Shared building blocks for the acoustic-instrument voices: biquad filters,
//! single-mode resonators, and body/formant resonance banks.
//!
//! These are what separate a synthesized instrument from a convincing one. A raw
//! oscillator has no body: real instruments impose fixed resonances (the wooden
//! box of a guitar, the plate of a violin, the bore of a flute) that stay put
//! while the played pitch moves. Modelling those resonances is the single
//! biggest step toward realism.

use core::f32::consts::PI;

/// Transposed-direct-form-II biquad. Stable and cheap.
#[derive(Clone, Copy, Default)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }

    fn set(&mut self, b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) {
        let inv = 1.0 / a0;
        self.b0 = b0 * inv;
        self.b1 = b1 * inv;
        self.b2 = b2 * inv;
        self.a1 = a1 * inv;
        self.a2 = a2 * inv;
    }

    /// Constant-skirt band-pass with unity peak gain.
    pub fn bandpass(&mut self, freq: f32, q: f32, sample_rate: f32) {
        let w0 = 2.0 * PI * freq.clamp(10.0, sample_rate * 0.49) / sample_rate;
        let (sin, cos) = (w0.sin(), w0.cos());
        let alpha = sin / (2.0 * q.max(0.05));
        self.set(alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * cos, 1.0 - alpha);
    }

    /// Low shelf — lifts or ducks everything below `freq` (TASK-202).
    ///
    /// ⚠ **RBJ's cookbook coefficients, the same source as [`Self::peaking`]
    /// above.** A shelf and a peak that came from two derivations would not sum
    /// to a flat response at 0 dB, and "every band at zero changes nothing" is
    /// the one thing a producer will check first.
    pub fn low_shelf(&mut self, freq: f32, gain_db: f32, sample_rate: f32) {
        let a = (10.0f32).powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq.clamp(10.0, sample_rate * 0.49) / sample_rate;
        let (sin, cos) = (w0.sin(), w0.cos());
        // ⚠ S = 1: the gentlest shelf that does not overshoot. A steeper slope
        // rings, and a tone control that rings is one a producer fights.
        let beta = a.sqrt() * sin;
        self.set(
            a * ((a + 1.0) - (a - 1.0) * cos + beta),
            2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
            a * ((a + 1.0) - (a - 1.0) * cos - beta),
            (a + 1.0) + (a - 1.0) * cos + beta,
            -2.0 * ((a - 1.0) + (a + 1.0) * cos),
            (a + 1.0) + (a - 1.0) * cos - beta,
        );
    }

    /// High shelf — lifts or ducks everything above `freq` (TASK-202).
    pub fn high_shelf(&mut self, freq: f32, gain_db: f32, sample_rate: f32) {
        let a = (10.0f32).powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq.clamp(10.0, sample_rate * 0.49) / sample_rate;
        let (sin, cos) = (w0.sin(), w0.cos());
        let beta = a.sqrt() * sin;
        self.set(
            a * ((a + 1.0) + (a - 1.0) * cos + beta),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
            a * ((a + 1.0) + (a - 1.0) * cos - beta),
            (a + 1.0) - (a - 1.0) * cos + beta,
            2.0 * ((a - 1.0) - (a + 1.0) * cos),
            (a + 1.0) - (a - 1.0) * cos - beta,
        );
    }

    /// Peaking EQ — used to place body resonances on top of a signal.
    pub fn peaking(&mut self, freq: f32, q: f32, gain_db: f32, sample_rate: f32) {
        let a = (10.0f32).powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq.clamp(10.0, sample_rate * 0.49) / sample_rate;
        let (sin, cos) = (w0.sin(), w0.cos());
        let alpha = sin / (2.0 * q.max(0.05));
        self.set(
            1.0 + alpha * a,
            -2.0 * cos,
            1.0 - alpha * a,
            1.0 + alpha / a,
            -2.0 * cos,
            1.0 - alpha / a,
        );
    }

    pub fn lowpass(&mut self, freq: f32, q: f32, sample_rate: f32) {
        let w0 = 2.0 * PI * freq.clamp(10.0, sample_rate * 0.49) / sample_rate;
        let (sin, cos) = (w0.sin(), w0.cos());
        let alpha = sin / (2.0 * q.max(0.05));
        let b1 = 1.0 - cos;
        self.set(b1 * 0.5, b1, b1 * 0.5, 1.0 + alpha, -2.0 * cos, 1.0 - alpha);
    }

    pub fn highpass(&mut self, freq: f32, q: f32, sample_rate: f32) {
        let w0 = 2.0 * PI * freq.clamp(10.0, sample_rate * 0.49) / sample_rate;
        let (sin, cos) = (w0.sin(), w0.cos());
        let alpha = sin / (2.0 * q.max(0.05));
        let b1 = -(1.0 + cos);
        self.set(
            (1.0 + cos) * 0.5,
            b1,
            (1.0 + cos) * 0.5,
            1.0 + alpha,
            -2.0 * cos,
            1.0 - alpha,
        );
    }
}

/// A one-pole low-pass, used for damping inside feedback loops where phase
/// response matters more than steepness.
#[derive(Clone, Copy, Default)]
pub struct OnePole {
    a: f32,
    z: f32,
}

impl OnePole {
    #[inline]
    pub fn set_cutoff(&mut self, freq: f32, sample_rate: f32) {
        let x = (-2.0 * PI * freq.clamp(1.0, sample_rate * 0.49) / sample_rate).exp();
        self.a = x;
    }
    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        self.z = x * (1.0 - self.a) + self.z * self.a;
        self.z
    }
    pub fn reset(&mut self) {
        self.z = 0.0;
    }
}

/// A single exponentially-decaying sinusoidal mode — one partial of a struck
/// object. Implemented as a resonant two-pole recursion, which is far cheaper
/// than an oscillator plus envelope and decays with the correct shape.
#[derive(Clone, Copy, Default)]
pub struct Mode {
    // Recursion coefficients.
    c1: f32,
    c2: f32,
    y1: f32,
    y2: f32,
}

impl Mode {
    /// Configure this mode for `freq` Hz decaying by 60 dB over `decay` seconds.
    pub fn set(&mut self, freq: f32, decay: f32, sample_rate: f32) {
        let f = freq.clamp(1.0, sample_rate * 0.49);
        let w = 2.0 * PI * f / sample_rate;
        // Pole radius giving the requested T60.
        let r = (-6.9078 / (decay.max(0.001) * sample_rate)).exp();
        self.c1 = 2.0 * r * w.cos();
        self.c2 = -r * r;
    }

    /// Excite the mode with an impulse of the given strength.
    #[inline]
    pub fn strike(&mut self, energy: f32) {
        self.y1 = energy;
        self.y2 = 0.0;
    }

    pub fn reset(&mut self) {
        self.y1 = 0.0;
        self.y2 = 0.0;
    }

    /// Excite the mode so that, from the next [`Self::process`], it rings as
    /// `amp · r^k · sin(w·k + phase)` — a strike with a starting phase. `w` is
    /// the angle [`Self::set`] was given (`2π·freq/sample_rate`).
    ///
    /// ⚠ **Unlike [`Self::strike`], `amp` is the ringing amplitude itself**, not
    /// an energy to be divided by `sin(w)`. The two previous outputs are
    /// written so the recursion continues the requested sinusoid exactly:
    /// `sin φ + sin(φ − 2w) = 2 cos w · sin(φ − w)`.
    #[inline]
    pub fn strike_phased(&mut self, amp: f32, phase: f32, w: f32) {
        // `c2 = −r²`, so the pole radius comes back out of the coefficient.
        let r = (-self.c2).max(1.0e-12).sqrt();
        let ir = 1.0 / r;
        self.y1 = amp * ir * (phase - w).sin();
        self.y2 = amp * ir * ir * (phase - 2.0 * w).sin();
    }

    /// Scale the stored oscillation without disturbing its phase.
    ///
    /// ⛔⛔ **RETUNING A RINGING MODE CHANGES ITS LEVEL, NOT ONLY ITS PITCH.**
    /// The recursion runs `y[k] = E * r^k * sin(k*w) / sin(w)`, so for a given
    /// stored state the mode's envelope scales as `1 / sin(w)` — which is the
    /// same fact `strike`'s callers already use when they pre-multiply by
    /// `sin(w)` to land on a target amplitude. Move `w` under a pitch bend and
    /// the ring gets quieter going up and louder coming down: about 1 dB at
    /// the default two-semitone range, 3.5 dB at a fifth, 6 dB at an octave.
    /// A bend is a pitch control, not a volume control, so the caller
    /// compensates here.
    ///
    /// ⚠ **The gain is `sin(w_new) / sin(w_old)`, and getting it the other way
    /// round makes it worse rather than better** — measured, a fifth up went
    /// from -3.5 dB to -7.3 dB. The stored state has to grow to hold the same
    /// envelope at a higher angle, not shrink.
    #[inline]
    pub fn scale(&mut self, gain: f32) {
        self.y1 *= gain;
        self.y2 *= gain;
    }

    /// Bend a ringing mode from `base_f × was` to `base_f × ratio`, keeping its
    /// level: [`Self::set`], then [`Self::scale`] by `sin(w_new) / sin(w_old)`.
    /// The one copy, for the modal and the piano wheel (the RC mark, 2026-11-12:
    /// the two had it written out character for character).
    ///
    /// ⚠ `set` clamps to `sr * 0.49`, so a partial bent past Nyquist piles up at
    /// the top rather than folding back down as an alias. The clamp is mirrored
    /// here so the gain is computed against the frequency the mode will actually
    /// run at.
    pub fn bend(&mut self, base_f: f32, t60: f32, was: f32, ratio: f32, sample_rate: f32) {
        let top = sample_rate * 0.49;
        let before = (base_f * was).clamp(1.0, top);
        let after = (base_f * ratio).clamp(1.0, top);
        self.set(after, t60, sample_rate);
        let (w0, w1) = (
            core::f32::consts::TAU * before / sample_rate,
            core::f32::consts::TAU * after / sample_rate,
        );
        self.scale(w1.sin() / w0.sin().max(1.0e-6));
    }

    #[inline]
    pub fn process(&mut self) -> f32 {
        let y = self.c1 * self.y1 + self.c2 * self.y2;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }

    /// Run the mode with a continuous excitation signal (for bowed/blown use).
    #[inline]
    pub fn process_driven(&mut self, input: f32) -> f32 {
        let y = input + self.c1 * self.y1 + self.c2 * self.y2;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }

    #[inline]
    pub fn energy(&self) -> f32 {
        self.y1.abs().max(self.y2.abs())
    }
}

/// One entry in a body-resonance description.
#[derive(Copy, Clone, Debug)]
pub struct BodyPeak {
    /// Fixed frequency in Hz — body resonances do not track the played pitch.
    pub freq: f32,
    pub q: f32,
    pub gain_db: f32,
}

/// A cascade of peaking filters that imposes an instrument body's fixed
/// resonant signature onto whatever passes through it.
#[derive(Clone, Default)]
pub struct BodyFilter {
    filters: Vec<Biquad>,
}

impl BodyFilter {
    pub fn new(peaks: &[BodyPeak], sample_rate: f32) -> Self {
        let filters = peaks
            .iter()
            .map(|p| {
                let mut b = Biquad::default();
                b.peaking(p.freq, p.q, p.gain_db, sample_rate);
                b
            })
            .collect();
        BodyFilter { filters }
    }

    pub fn reset(&mut self) {
        for f in &mut self.filters {
            f.reset();
        }
    }

    #[inline]
    pub fn process(&mut self, mut x: f32) -> f32 {
        for f in &mut self.filters {
            x = f.process(x);
        }
        x
    }

    pub fn is_empty(&self) -> bool {
        self.filters.is_empty()
    }
}

/// Fractional-delay line with linear interpolation — the core of a digital
/// waveguide string.
pub struct DelayLine {
    buf: Vec<f32>,
    write: usize,
}

impl DelayLine {
    pub fn new(max_len: usize) -> Self {
        DelayLine {
            buf: vec![0.0; max_len.max(4)],
            write: 0,
        }
    }

    pub fn clear(&mut self) {
        for x in &mut self.buf {
            *x = 0.0;
        }
        self.write = 0;
    }

    pub fn len(&self) -> usize {
        self.buf.len()
    }

    #[inline]
    pub fn write(&mut self, v: f32) {
        self.buf[self.write] = v;
        self.write = (self.write + 1) % self.buf.len();
    }

    /// Read `delay` samples back, interpolating between neighbours.
    #[inline]
    pub fn read(&self, delay: f32) -> f32 {
        let len = self.buf.len();
        let d = delay.clamp(1.0, (len - 2) as f32);
        let i = d.floor();
        let frac = d - i;
        let idx = (self.write + len - i as usize) % len;
        let idx2 = (idx + len - 1) % len;
        self.buf[idx] * (1.0 - frac) + self.buf[idx2] * frac
    }
}
