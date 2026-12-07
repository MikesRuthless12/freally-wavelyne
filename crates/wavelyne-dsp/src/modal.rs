//! ⛔ **The modal resonator bank** — how a struck object is modelled, written
//! once.
//!
//! ▶ **A drum, a cymbal and a bell are the same machine with different
//! numbers.** Hit something rigid and it rings at a set of frequencies decided
//! by its shape, each dying at its own rate. That set is the object: a circular
//! membrane's modes are the Bessel zeros, a thin plate's follow a dispersion
//! relation, a bar's go as the square of the mode index. Nothing else about the
//! synthesis differs — which is why `Wavelyne Drums`, `Wavelyne Cymbals` and `Wavelyne Resonator` share this and
//! are told apart by their mode tables.
//!
//! ## ⛔ One mode is a two-pole resonator, and it is exact
//!
//! A decaying sinusoid is the impulse response of
//! `y[n] = 2r·cos(ω)·y[n−1] − r²·y[n−2] + x[n]`, with `r = exp(−1/(τ·fs))`. So a
//! mode costs two multiplies and two adds per sample, and its **frequency and
//! decay are exactly what was asked for** rather than approximately — which
//! matters, because § 2 holds `Wavelyne Drums`'s T60 to 5 % and its fundamental to a cent
//! over a four-second decay.
//!
//! ⚠ **Frequency in the coefficient, not in a table lookup.** A resonator whose
//! pitch came from an interpolated table would drift by cents at the top of its
//! range, and a cent is what the gate measures.
//!
//! ## ⚠ What this is NOT
//!
//! It is not a physical model in the sense of solving a wave equation on a mesh.
//! It is the *modal decomposition* of one — the frequencies and decays a mesh
//! would settle into — which is exact for a linear object and approximate the
//! moment the object is driven hard enough to couple its modes. Each device says
//! which of those it does about its own coupling.

/// ⛔ **How many modes a bank holds.**
///
/// ⚠ Sixty-four is what § 2 asks `Wavelyne Cymbals` for, and a membrane needs
/// twenty-four. The bank is sized once at its widest so a Model selector cannot
/// allocate.
pub const MAX_MODES: usize = 64;

/// One mode: a frequency, a decay and a level.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mode {
    /// Where it rings, in hertz.
    pub freq_hz: f64,
    /// How long it takes to fall 60 dB, in seconds.
    pub decay_s: f64,
    /// How much of the strike goes into it.
    pub amplitude: f64,
}

/// One two-pole resonator.
#[derive(Clone, Copy, Debug, Default)]
struct Resonator {
    /// `2r·cos ω`.
    a1: f64,
    /// `−r²`.
    a2: f64,
    /// How much of the input enters.
    gain: f64,
    /// `y[n−1]`, `y[n−2]`.
    state: [f64; 2],
}

/// ⛔ **T60 to a pole radius.** `r^(T60·fs) = 10^(−3)`, so
/// `r = 10^(−3/(T60·fs))`. One line, and it is why the measured decay is the
/// decay a producer set.
///
/// ⚠ **Public because it depends on the decay alone**, and an object retuned
/// every sample — `Wavelyne Drums`'s pitch sweep — keeps its decays: it solves these once
/// a block and hands them to [`Bank::set_solved`] rather than paying a `powf`
/// per mode per sample for the same numbers.
#[must_use]
pub fn pole_radius(decay_s: f64, sample_rate: f64) -> f64 {
    10.0_f64.powf(-3.0 / (decay_s * sample_rate))
}

impl Resonator {
    /// ⛔ **Lay in a mode.** Keeps the state, so retuning a ringing object
    /// bends it rather than restarting it — which is what a pitch envelope on a
    /// kick drum is.
    fn set(&mut self, mode: Mode, sample_rate: f64) {
        // ⚠ The radius only for a mode that rings — a cymbal's top partials sit
        // above Nyquist, and their `powf` would be thrown away.
        let radius = if Self::rings(mode, sample_rate) {
            pole_radius(mode.decay_s, sample_rate)
        } else {
            0.0
        };
        self.set_solved(mode, radius, sample_rate);
    }

    /// Whether `mode` is laid in at all.
    ///
    /// ⚠ A mode above Nyquist is silenced rather than folded: a partial that
    /// aliased down would be a frequency the object does not have, and on a
    /// cymbal there are sixty-three others to hear it against.
    fn rings(mode: Mode, sample_rate: f64) -> bool {
        let nyquist = sample_rate * 0.5;
        !(mode.freq_hz <= 0.0 || mode.freq_hz >= nyquist * 0.98 || mode.decay_s <= 0.0)
    }

    /// The same, with the mode's [`pole_radius`] already solved.
    fn set_solved(&mut self, mode: Mode, radius: f64, sample_rate: f64) {
        if !Self::rings(mode, sample_rate) {
            self.a1 = 0.0;
            self.a2 = 0.0;
            self.gain = 0.0;
            return;
        }
        let omega = core::f64::consts::TAU * mode.freq_hz / sample_rate;
        self.a1 = 2.0 * radius * omega.cos();
        self.a2 = -radius * radius;
        // ⚠ Scaled by `sin ω` so every mode has the same peak height whatever
        // its frequency — without it a bank's low modes drown its high ones for
        // a reason nobody set.
        self.gain = mode.amplitude * omega.sin();
    }

    /// One sample through.
    fn process(&mut self, input: f64) -> f64 {
        let out = self.a1.mul_add(
            self.state[0],
            self.a2.mul_add(self.state[1], input * self.gain),
        );
        self.state[1] = self.state[0];
        self.state[0] = out;
        out
    }

    /// Empty it.
    fn reset(&mut self) {
        self.state = [0.0; 2];
    }
}

/// ⛔ **A bank of modes: one struck object.**
#[derive(Clone, Copy, Debug)]
pub struct Bank {
    /// The resonators.
    modes: [Resonator; MAX_MODES],
    /// How many are in use.
    count: usize,
}

impl Default for Bank {
    fn default() -> Self {
        Self {
            modes: [Resonator::default(); MAX_MODES],
            count: 0,
        }
    }
}

impl Bank {
    /// An empty bank.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// ⛔ **Lay in a whole object.** ⚠ Keeps the state — see [`Resonator::set`].
    pub fn set(&mut self, modes: &[Mode], sample_rate: f64) {
        self.count = modes.len().min(MAX_MODES);
        for (resonator, mode) in self.modes.iter_mut().zip(modes.iter().take(self.count)) {
            resonator.set(*mode, sample_rate);
        }
    }

    /// ⛔ **The same, with every mode's [`pole_radius`] already solved** —
    /// `radii[n]` for `modes[n]`.
    ///
    /// ⚠ The answer is [`Self::set`]'s to the bit: the radius is the one value
    /// that depends on the decay alone, and it is solved by the same function.
    pub fn set_solved(&mut self, modes: &[Mode], radii: &[f64], sample_rate: f64) {
        self.count = modes.len().min(MAX_MODES);
        for ((resonator, mode), radius) in self
            .modes
            .iter_mut()
            .zip(modes.iter().take(self.count))
            .zip(radii)
        {
            resonator.set_solved(*mode, *radius, sample_rate);
        }
    }

    /// How many modes are in use.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.count
    }

    /// Whether nothing is laid in.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Silence every mode.
    pub fn reset(&mut self) {
        for mode in &mut self.modes {
            mode.reset();
        }
    }

    /// ⛔ **Strike it**, and answer what it rings.
    ///
    /// ⚠ `excitation` is the *force* on the object, not a note: a raised-cosine
    /// beater pulse, a burst of noise for a bow, a stick's impulse. What comes
    /// out is the object's answer to it.
    pub fn process(&mut self, excitation: f64) -> f64 {
        let mut sum = 0.0;
        for mode in &mut self.modes[..self.count] {
            sum += mode.process(excitation);
        }
        sum
    }
}

/// ⛔ **A circular membrane's modes**, as ratios of the fundamental.
///
/// ▶ **These are Bessel zeros and not a scale.** A drum is not harmonic: the
/// modes of a circular membrane are `j(m,n)/j(0,1)`, the zeros of the Bessel
/// functions, and they are what makes a drum sound like a drum rather than a
/// pitched note. The first twenty-four, in order.
///
/// ⚠ Written out rather than computed: the Bessel zeros need an iterative solve
/// nobody should be doing on a device's `prepare`, and they are constants of
/// mathematics rather than of this program.
pub const MEMBRANE_RATIOS: [f64; 24] = [
    1.000, 1.593, 2.135, 2.295, 2.653, 2.917, 3.155, 3.500, 3.598, 3.652, 4.060, 4.154, 4.230,
    4.601, 4.832, 4.903, 5.412, 5.510, 5.598, 6.209, 6.312, 6.406, 7.015, 7.115,
];

/// ⛔ **A thin plate's partial ratios**, as § 2's reference table.
///
/// ▶ **A plate is DISPERSIVE**: its modes go roughly as the square of the mode
/// number rather than linearly, because bending stiffness makes short waves
/// travel faster. That is why a cymbal is a wash rather than a chord, and it is
/// the relation `Wavelyne Cymbals`'s Partial Spread control stretches.
///
/// ⚠ `f(n) ∝ n^1.7` is the shape a real cymbal fits far better than `n²`, which
/// is the ideal plate — a cymbal is curved and tensioned, and both pull the
/// exponent down. Fitted, and said to be fitted.
#[must_use]
pub fn plate_ratio(index: usize, spread: f64) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let n = index as f64 + 1.0;
    n.powf(1.7 * spread.clamp(0.2, 2.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    #[test]
    fn a_mode_rings_at_the_frequency_it_was_given() {
        // ⛔⛔ § 2 holds `Wavelyne Drums`'s fundamental to **±1 cent over a four-second
        // decay**, and that accuracy lives here: the frequency is in the
        // coefficient rather than in a table, so it is exact.
        for target in [40.0_f64, 220.0, 1_000.0, 6_500.0] {
            let mut bank = Bank::new();
            bank.set(
                &[Mode {
                    freq_hz: target,
                    decay_s: 4.0,
                    amplitude: 1.0,
                }],
                RATE,
            );
            let frames = 1 << 16;
            let out: Vec<f64> = (0..frames)
                .map(|n| bank.process(if n == 0 { 1.0 } else { 0.0 }))
                .collect();

            // ⚠ Zero crossings over a long window, which resolves far finer
            // than a bin: a cent at 220 Hz is 0.13 Hz.
            let settled = &out[1_000..];
            let mut crossings = 0_u32;
            let mut first = None;
            let mut last = 0;
            for (index, pair) in settled.windows(2).enumerate() {
                if pair[0] <= 0.0 && pair[1] > 0.0 {
                    if first.is_none() {
                        first = Some(index);
                    }
                    last = index;
                    crossings += 1;
                }
            }
            let Some(first) = first else {
                panic!("the mode did not ring at all");
            };
            assert!(crossings > 4, "only {crossings} cycles at {target} Hz");
            #[allow(clippy::cast_precision_loss)]
            let measured = (crossings - 1) as f64 * RATE / (last - first) as f64;
            let cents = 1_200.0 * (measured / target).log2();
            assert!(
                cents.abs() < 1.0,
                "a {target} Hz mode rang at {measured:.3} Hz, which is {cents:.2} cents out"
            );
        }
    }

    #[test]
    fn a_modes_decay_is_the_decay_it_was_given() {
        // ⛔⛔ § 2: **T60 tracks the Decay control within 5 % from 60 ms to
        // 2 s.** A resonator whose decay was a fitted approximation would have
        // a panel that lies at one end of its range.
        for target in [0.06_f64, 0.25, 1.0, 2.0] {
            let mut bank = Bank::new();
            bank.set(
                &[Mode {
                    freq_hz: 440.0,
                    decay_s: target,
                    amplitude: 1.0,
                }],
                RATE,
            );
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let frames = (target * 2.0 * RATE) as usize;
            let out: Vec<f64> = (0..frames)
                .map(|n| bank.process(if n == 0 { 1.0 } else { 0.0 }))
                .collect();

            // ⛔ **A least-squares fit of the log envelope**, not a threshold
            // crossing.
            //
            // ▶ A crossing is quantised by the window it is measured in: at
            // 256 samples the finest answer available is 5.3 ms, which at a
            // 60 ms decay is nine per cent before the resonator has done
            // anything — and it read 6.7 % out for exactly that reason. A fit
            // over the whole decay uses every window rather than the one it
            // happens to cross in.
            //
            // ⚠ The window still has to hold a whole cycle of the mode, or the
            // "peak" is wherever the sinusoid was.
            let window = 256;
            let mut points = Vec::new();
            let mut at = 0;
            while at + window <= out.len() {
                let peak = out[at..at + window]
                    .iter()
                    .fold(0.0_f64, |worst, s| worst.max(s.abs()));
                if peak > 0.0 {
                    #[allow(clippy::cast_precision_loss)]
                    points.push((at as f64 / RATE, 20.0 * peak.log10()));
                }
                at += window;
            }
            let start = points[0].1;
            // ⚠ From −5 dB to −40 dB, which is the part of a decay that is the
            // decay: before that is the strike, after it is the noise floor.
            let fitted: Vec<(f64, f64)> = points
                .iter()
                .copied()
                .filter(|(_, db)| *db <= start - 5.0 && *db >= start - 40.0)
                .collect();
            assert!(
                fitted.len() > 4,
                "a {target} s decay gave {} points",
                fitted.len()
            );

            #[allow(clippy::cast_precision_loss)]
            let n = fitted.len() as f64;
            let mean_t: f64 = fitted.iter().map(|(t, _)| t).sum::<f64>() / n;
            let mean_db: f64 = fitted.iter().map(|(_, db)| db).sum::<f64>() / n;
            let covariance: f64 = fitted
                .iter()
                .map(|(t, db)| (t - mean_t) * (db - mean_db))
                .sum();
            let variance: f64 = fitted
                .iter()
                .map(|(t, _)| (t - mean_t) * (t - mean_t))
                .sum();
            let slope = covariance / variance;
            let measured = -60.0 / slope;
            let error = (measured - target).abs() / target;
            assert!(
                error < 0.05,
                "a {target} s decay measured {measured:.3} s, which is {:.1} % out",
                error * 100.0
            );
        }
    }

    #[test]
    fn a_membranes_modes_are_not_a_harmonic_series() {
        // ⛔ **The one fact that makes a drum a drum.** A harmonic series is a
        // pitched note; a circular membrane's modes are Bessel zeros, and the
        // second is 1.593 rather than 2. A model that used harmonics would
        // sound like a bad organ.
        assert!((MEMBRANE_RATIOS[0] - 1.0).abs() < 1e-9);
        assert!(
            (MEMBRANE_RATIOS[1] - 1.593).abs() < 0.001,
            "the second mode is {}",
            MEMBRANE_RATIOS[1]
        );
        for index in 1..MEMBRANE_RATIOS.len() {
            assert!(
                MEMBRANE_RATIOS[index] > MEMBRANE_RATIOS[index - 1],
                "the ratios are not in order at {index}"
            );
            #[allow(clippy::cast_precision_loss)]
            let harmonic = (index + 1) as f64;
            assert!(
                (MEMBRANE_RATIOS[index] - harmonic).abs() > 0.05,
                "mode {index} at {} is a harmonic",
                MEMBRANE_RATIOS[index]
            );
        }
    }

    #[test]
    fn a_plates_partials_spread_faster_than_a_harmonic_series() {
        // ⛔ **Dispersion is what makes a cymbal a wash.** Its partials pull
        // apart as they climb rather than staying a fixed distance, which is
        // the opposite of a string.
        for index in 1..16 {
            let ratio = plate_ratio(index, 1.0);
            #[allow(clippy::cast_precision_loss)]
            let harmonic = (index + 1) as f64;
            assert!(
                ratio > harmonic,
                "partial {index} sits at {ratio} against a harmonic {harmonic}"
            );
        }
        // ⚠ And the Spread control really stretches it.
        assert!(plate_ratio(8, 1.4) > plate_ratio(8, 1.0));
        assert!(plate_ratio(8, 0.6) < plate_ratio(8, 1.0));
    }

    #[test]
    fn a_bank_is_silent_until_it_is_struck() {
        let mut bank = Bank::new();
        let modes: Vec<Mode> = MEMBRANE_RATIOS
            .iter()
            .map(|ratio| Mode {
                freq_hz: 60.0 * ratio,
                decay_s: 1.0,
                amplitude: 1.0,
            })
            .collect();
        bank.set(&modes, RATE);
        for _ in 0..8_192 {
            assert_eq!(bank.process(0.0), 0.0, "the bank rang on its own");
        }
    }
}
