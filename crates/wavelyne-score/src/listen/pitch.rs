//! Pitch (FR-158): a YIN-family detector (from a 2002 pitch-estimation paper, written here) — the
//! difference function `d(τ) = Σ (x_j − x_{j+τ})²` over an integration window as long as the
//! longest period, from an FFT cross-correlation and the window's running energies; its
//! cumulative-mean-normalised form `d′`; the first dip under an absolute threshold (the table in
//! `mod.rs`); and the dip's place between samples from the raw `d`, fitted by the cosine a
//! periodic signal's difference function is near its period (exact for a sine, closer than a
//! parabola for anything else — within a cent from 40 Hz to 4 kHz).
//!
//! Its window is sized from the kind's lowest pitch ([`range`]): 38 Hz for an instrument (a
//! bass's low E a little flat; a piano's lowest octave is too low for a window this short and
//! is followed by its harmonics) and 70 Hz for a voice.
//!
//! Two corrections the synthesized fixtures showed were needed (FR-158's 10 cents):
//!
//! - **The octave check.** A voice whose second harmonic sits on its first formant (a woman's
//!   A4 on "ah") is nearly periodic at half its period, and the first dip under the threshold
//!   is there. A dip at twice the lag far deeper than the first —
//!   [`YIN_OCTAVE`](super::YIN_OCTAVE) of it — is the period instead: a true period's own
//!   multiples are never much deeper (a decay, a vibrato or noise only make them shallower).
//! - **The refinement.** A stiff string's partials run sharp (a piano's, a bass's), and the
//!   difference function weighs each partial by its number squared, so the upper ones pull the
//!   dip short — a piano's E4 read 20 cents sharp. The period is found again on the input
//!   low-passed (fourth order) at [`REFINE_CUTOFF`](super::REFINE_CUTOFF) times the pitch, where
//!   only the first partials are left: within a cent or two of the first partial, which is the
//!   note.

use super::fft::{Complex, RealFft};
use super::frames::{Biquad, Frames};
use super::{ListenKind, REFINE_CUTOFF, YIN_OCTAVE, YIN_OCTAVE_FLOOR, YIN_THRESHOLD, YIN_VOICED};

/// A pitch heard: its frequency and how clear it was (0 none … 255 a pure tone, from
/// `1 − d′` at its dip).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pitch {
    pub hz: f32,
    pub clarity: u8,
}

/// The lowest and the highest pitch (Hz) a pitched kind follows; `None` for a kind without
/// pitch.
pub fn range(kind: ListenKind) -> Option<(f32, f32)> {
    match kind {
        ListenKind::Notes | ListenKind::Tuner => Some((38.0, 4_400.0)),
        ListenKind::Sung => Some((70.0, 1_600.0)),
        _ => None,
    }
}

/// `hz` as cents above MIDI note 0 with A4 at `a4` Hz (A4 itself 6 900) — the scale every
/// pitch is followed on, so a semitone is always 100 whatever the octave.
pub fn cents(hz: f32, a4: f32) -> f32 {
    6_900.0 + 1_200.0 * (hz / a4).log2()
}

/// The nearest MIDI note to a pitch `c` cents above MIDI note 0 ([`cents`]), and how far from
/// it (cents, −50 … 50; positive is sharp). Out of MIDI's range it is clamped to 0 or 127.
pub fn note_of(c: f32) -> (u8, f32) {
    let midi = (c / 100.0).round().clamp(0.0, 127.0);
    (midi as u8, c - midi * 100.0)
}

/// The nearest MIDI note to `hz` with A4 at `a4` Hz, and how far from it (cents, −50 … 50;
/// positive is sharp). Out of MIDI's range it is clamped to 0 or 127. In double precision, from
/// the frequency itself (not by way of [`cents`]).
pub fn nearest(hz: f32, a4: f32) -> (u8, f32) {
    if !(hz > 0.0 && a4 > 0.0) {
        return (0, 0.0);
    }
    let note = 69.0 + 12.0 * f64::from(hz / a4).log2();
    let midi = note.round().clamp(0.0, 127.0);
    (midi as u8, ((note - midi) * 100.0) as f32)
}

/// The detector, planned for one range at one rate.
pub struct Yin {
    rate: f32,
    tau_min: usize,
    tau_max: usize,
    /// The integration window (samples).
    w: usize,
    fft: RealFft,
    /// The latest samples: the refinement's warm-up and window ([`Yin::reach`]), YIN's own
    /// segment ([`Yin::span`]) at its end.
    buf: Vec<f32>,
    span: usize,
    /// `buf` low-passed for the refinement.
    low: Vec<f32>,
    whole: Vec<Complex>,
    head: Vec<Complex>,
    corr: Vec<f32>,
    energy: Vec<f64>,
    d: Vec<f32>,
    cmnd: Vec<f32>,
}

impl Yin {
    /// A detector for pitches from `lo` to `hi` Hz at `rate`. Allocates.
    pub fn new(rate: f32, lo: f32, hi: f32) -> Self {
        let tau_max = (rate / lo).ceil() as usize + 1;
        let tau_min = ((rate / hi).floor() as usize).max(2);
        let w = tau_max;
        let span = w + tau_max + 1;
        // The refinement reads three of the longest periods more: its low-pass's warm-up.
        let reach = span + 3 * tau_max + 6;
        let m = span.next_power_of_two();
        Self {
            rate,
            tau_min,
            tau_max,
            w,
            fft: RealFft::new(m),
            buf: vec![0.0; reach],
            span,
            low: vec![0.0; reach],
            whole: vec![Complex::ZERO; m / 2 + 1],
            head: vec![Complex::ZERO; m / 2 + 1],
            corr: vec![0.0; m],
            energy: vec![0.0; span + 1],
            d: vec![0.0; tau_max + 2],
            cmnd: vec![0.0; tau_max + 2],
        }
    }

    /// How many samples one estimate is of (its pitch is that span's).
    pub fn span(&self) -> usize {
        self.span
    }

    /// How many past samples one estimate reads (the refinement's warm-up before its span).
    pub fn reach(&self) -> usize {
        self.buf.len()
    }

    /// The pitch of the latest [`Yin::span`] samples `frames` holds (which must keep
    /// [`Yin::reach`] samples).
    pub fn estimate(&mut self, frames: &Frames) -> Option<Pitch> {
        self.estimate_at(frames, frames.end())
    }

    /// The pitch of the [`Yin::span`] samples `frames` holds that end at sample `end` (it must
    /// still hold the [`Yin::reach`] samples before it).
    pub fn estimate_at(&mut self, frames: &Frames, end: u64) -> Option<Pitch> {
        frames.copy(end.wrapping_sub(self.buf.len() as u64), &mut self.buf);
        self.run()
    }

    /// The pitch of `x` (its last [`Yin::span`] samples; zeros before a shorter one).
    pub fn estimate_slice(&mut self, x: &[f32]) -> Option<Pitch> {
        let reach = self.buf.len();
        let take = x.len().min(reach);
        self.buf[..reach - take].fill(0.0);
        self.buf[reach - take..].copy_from_slice(&x[x.len() - take..]);
        self.run()
    }

    fn run(&mut self) -> Option<Pitch> {
        let (w, tau_max) = (self.w, self.tau_max);
        let seg = &self.buf[self.buf.len() - self.span..];
        // The window's running energies: energy[i] = Σ x² over the first i samples.
        let mut sum = 0.0f64;
        self.energy[0] = 0.0;
        for (i, &x) in seg.iter().enumerate() {
            sum += f64::from(x) * f64::from(x);
            self.energy[i + 1] = sum;
        }
        let e0 = self.energy[w];
        if e0 / w as f64 <= 1e-10 {
            return None;
        }
        // r(τ) = Σ_{j<w} x_j x_{j+τ}: the head's spectrum against the whole's.
        self.fft.forward(seg, &mut self.whole);
        self.fft.forward(&seg[..w], &mut self.head);
        for (a, b) in self.whole.iter_mut().zip(&self.head) {
            *a = b.conj() * *a;
        }
        self.fft.inverse(&self.whole, &mut self.corr);
        // d(τ) and d′(τ).
        self.cmnd[0] = 1.0;
        self.d[0] = 0.0;
        let mut running = 0.0f64;
        for tau in 1..=tau_max + 1 {
            let e = self.energy[tau + w] - self.energy[tau];
            let d = (e0 + e - 2.0 * f64::from(self.corr[tau])).max(0.0);
            self.d[tau] = d as f32;
            running += d;
            self.cmnd[tau] = if running > 0.0 {
                (d * tau as f64 / running) as f32
            } else {
                1.0
            };
        }
        // The first dip under the threshold, followed to its bottom; else the deepest dip.
        let found = (self.tau_min..=tau_max).find(|&t| self.cmnd[t] < YIN_THRESHOLD);
        let mut tau = match found {
            Some(mut t) => {
                while t < tau_max && self.cmnd[t + 1] < self.cmnd[t] {
                    t += 1;
                }
                t
            }
            None => {
                let t = (self.tau_min..=tau_max)
                    .min_by(|&a, &b| self.cmnd[a].total_cmp(&self.cmnd[b]))?;
                if self.cmnd[t] > YIN_VOICED {
                    return None;
                }
                t
            }
        };
        // The octave check: a dip at twice this lag far deeper is the period. Depths between
        // samples (a high tone's period is a few samples, and its dips fall between them).
        let depth = self.depth(tau);
        if depth >= YIN_OCTAVE_FLOOR {
            if let Some(t) = self.bottom_near(2 * tau, 2) {
                if self.depth(t) < YIN_OCTAVE * depth {
                    tau = t;
                }
            }
        }
        let clarity = ((1.0 - self.cmnd[tau]).clamp(0.0, 1.0) * 255.0).round() as u8;
        // The raw difference's own bottom (d′'s may sit a sample off it), inside the range.
        for _ in 0..2 {
            if tau > self.tau_min && self.d[tau - 1] < self.d[tau] {
                tau -= 1;
            } else if tau < tau_max && self.d[tau + 1] < self.d[tau] {
                tau += 1;
            }
        }
        let coarse = tau as f64 + between(self.d[tau - 1], self.d[tau], self.d[tau + 1], tau);
        let period = self.refine(tau, coarse).unwrap_or(coarse);
        Some(Pitch {
            hz: (f64::from(self.rate) / period) as f32,
            clarity,
        })
    }

    /// How deep `d′`'s dip at lag `t` goes between samples (a parabola's bottom through it and
    /// its neighbours).
    fn depth(&self, t: usize) -> f32 {
        let (l, c, r) = (self.cmnd[t - 1], self.cmnd[t], self.cmnd[t + 1]);
        let curve = l + r - 2.0 * c;
        if curve <= 0.0 {
            return c;
        }
        (c - (l - r) * (l - r) / (8.0 * curve)).max(0.0)
    }

    /// The deepest `d′` within `reach` of lag `at` (inside the range), or `None` past it.
    fn bottom_near(&self, at: usize, reach: usize) -> Option<usize> {
        let (lo, hi) = (at.saturating_sub(reach), (at + reach).min(self.tau_max));
        if lo > hi || lo < self.tau_min {
            return None;
        }
        (lo..=hi).min_by(|&a, &b| self.cmnd[a].total_cmp(&self.cmnd[b]))
    }

    /// The period `coarse` (its dip's bottom at lag `tau`) found again on the input low-passed
    /// at [`REFINE_CUTOFF`] times its pitch (two Butterworth sections), over YIN's window at the
    /// same end, after three periods' warm-up. `None` where it finds no dip within 3 % of
    /// the lag, or one half a semitone from YIN's or more (nothing to trust).
    fn refine(&mut self, tau: usize, coarse: f64) -> Option<f64> {
        let (w, reach) = (self.w, self.buf.len());
        let (lo, hi) = (self.tau_min.max(2), self.tau_max);
        if tau < lo + 1 || tau + 1 > hi {
            return None;
        }
        let cutoff = (f64::from(REFINE_CUTOFF) * f64::from(self.rate) / coarse)
            .min(0.45 * f64::from(self.rate));
        let mut sections = [
            Biquad::low(self.rate, cutoff, 0.541_196_1),
            Biquad::low(self.rate, cutoff, 1.306_563),
        ];
        // The dip is followed down at most 3 % of the lag (half a semitone) either way.
        let steps = (tau * 3 / 100).max(2);
        let longest = tau + steps + 1;
        let need = (w + longest + 3 * tau).min(reach);
        for i in reach - need..reach {
            let x = f64::from(self.buf[i]);
            self.low[i] = sections.iter_mut().fold(x, |v, s| s.step(v)) as f32;
        }
        // d over the window ending where YIN's ends, at lags around `tau`.
        let from = reach - (w + longest);
        let low = &self.low;
        let d = |lag: usize| -> f32 {
            let mut sum = 0.0f64;
            for j in from..from + w {
                let e = f64::from(low[j]) - f64::from(low[j + lag]);
                sum += e * e;
            }
            sum as f32
        };
        let mut best = tau;
        let mut near = [d(tau - 1), d(tau), d(tau + 1)];
        for _ in 0..steps {
            if near[0] < near[1] && best - 1 > lo {
                best -= 1;
                near = [d(best - 1), near[0], near[1]];
            } else if near[2] < near[1] && best + 1 < hi {
                best += 1;
                near = [near[1], near[2], d(best + 1)];
            } else {
                break;
            }
        }
        if near[1] > near[0] || near[1] > near[2] {
            return None;
        }
        let period = best as f64 + between(near[0], near[1], near[2], best);
        (1_200.0 * (period / coarse).log2())
            .abs()
            .lt(&50.0)
            .then_some(period)
    }
}

/// Where between samples a dip of the difference function bottoms out (−1 … 1) from its values
/// `l`, `c`, `r` around lag `tau`: `d` near a period of `T` samples goes as
/// `1 − cos(2π(τ − τ₀)/T)`, so three samples give `tan(Ωε) = R·tan(Ω/2)`, `R` the ratio a
/// parabola would halve.
fn between(l: f32, c: f32, r: f32, tau: usize) -> f64 {
    let (l, c, r) = (f64::from(l), f64::from(c), f64::from(r));
    let curve = l + r - 2.0 * c;
    if curve <= 0.0 {
        return 0.0;
    }
    let ratio = (l - r) / curve;
    let mut eps = (ratio / 2.0).clamp(-1.0, 1.0);
    for _ in 0..2 {
        let omega = 2.0 * std::f64::consts::PI / (tau as f64 + eps);
        eps = ((ratio * (omega / 2.0).tan()).atan() / omega).clamp(-1.0, 1.0);
    }
    eps
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cents(a: f32, b: f32) -> f32 {
        1200.0 * (a / b).log2()
    }

    fn sine(hz: f32, rate: f32, n: usize, phase: f32) -> Vec<f32> {
        (0..n)
            .map(|i| 0.5 * (2.0 * std::f32::consts::PI * hz * i as f32 / rate + phase).sin())
            .collect()
    }

    /// Pure sines from 40 Hz to 4 kHz within a cent, at three rates and several phases.
    #[test]
    fn pure_sines_within_a_cent() {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            let (lo, hi) = range(ListenKind::Notes).unwrap();
            let mut yin = Yin::new(rate, lo, hi);
            let mut worst = 0.0f32;
            let mut hz = 40.0f32;
            while hz <= 4_000.0 {
                for phase in [0.0, 1.1, 2.5] {
                    let x = sine(hz, rate, yin.reach(), phase);
                    let p = yin.estimate_slice(&x).expect("a sine has a pitch");
                    let err = cents(p.hz, hz).abs();
                    worst = worst.max(err);
                    assert!(err < 1.0, "{hz} Hz at {rate}: {} Hz ({err} cents)", p.hz);
                    assert!(p.clarity > 240, "{hz} Hz is clear: {}", p.clarity);
                }
                hz *= 1.0595;
            }
            eprintln!("pure sines at {rate}: worst {worst:.3} cents");
        }
    }

    /// A tone rich in harmonics (eight, falling 1/h) within 5 cents, its octave right.
    #[test]
    fn a_harmonic_tone_within_five_cents() {
        let rate = 48_000.0;
        let (lo, hi) = range(ListenKind::Notes).unwrap();
        let mut yin = Yin::new(rate, lo, hi);
        let mut worst = 0.0f32;
        for hz in [55.0, 82.41, 110.0, 196.0, 261.63, 440.0, 880.0, 1_318.5] {
            let x: Vec<f32> = (0..yin.reach())
                .map(|i| {
                    (1..=8)
                        .filter(|&h| h as f32 * hz < rate / 2.0)
                        .map(|h| {
                            let t = i as f32 / rate;
                            0.3 / h as f32
                                * (2.0 * std::f32::consts::PI * h as f32 * hz * t + h as f32).sin()
                        })
                        .sum()
                })
                .collect();
            let p = yin.estimate_slice(&x).unwrap();
            let err = cents(p.hz, hz).abs();
            worst = worst.max(err);
            assert!(err < 5.0, "{hz} Hz: {} Hz ({err} cents)", p.hz);
        }
        eprintln!("harmonic tones: worst {worst:.3} cents");
    }

    /// Silence and noise have no pitch.
    #[test]
    fn silence_and_noise_have_none() {
        let mut yin = Yin::new(48_000.0, 38.0, 4_400.0);
        assert_eq!(yin.estimate_slice(&[0.0; 16]), None);
        let mut s = 1u32;
        let noise: Vec<f32> = (0..yin.span())
            .map(|_| {
                s ^= s << 13;
                s ^= s >> 17;
                s ^= s << 5;
                s as f32 / u32::MAX as f32 - 0.5
            })
            .collect();
        assert_eq!(yin.estimate_slice(&noise), None);
    }

    #[test]
    fn the_nearest_note_and_its_cents() {
        assert_eq!(nearest(440.0, 440.0), (69, 0.0));
        let (m, c) = nearest(445.0, 440.0);
        assert_eq!(m, 69);
        assert!((c - 19.56).abs() < 0.05, "sharp is positive: {c}");
        let (m, c) = nearest(435.0, 440.0);
        assert_eq!(m, 69);
        assert!((c + 19.79).abs() < 0.05, "flat is negative: {c}");
        // Past the half-way point it is the next note, flat.
        let (m, c) = nearest(440.0 * 2f32.powf(0.6 / 12.0), 440.0);
        assert_eq!(m, 70);
        assert!((c + 40.0).abs() < 0.05, "{c}");
        assert_eq!(nearest(261.6256, 440.0).0, 60);
        // A4 at 432: 440 Hz reads sharp of A.
        let (m, c) = nearest(440.0, 432.0);
        assert_eq!(m, 69);
        assert!((c - 31.77).abs() < 0.05, "{c}");
        assert_eq!(nearest(0.0, 440.0), (0, 0.0));
    }

    #[test]
    fn cents_name_a_note_and_its_offset() {
        assert_eq!(super::cents(440.0, 440.0), 6_900.0);
        assert!((super::cents(880.0, 432.0) - 8_131.77).abs() < 0.05);
        assert_eq!(note_of(6_919.5), (69, 19.5));
        assert_eq!(note_of(6_960.0), (70, -40.0));
        assert_eq!(note_of(-80.0), (0, -80.0), "clamped to MIDI's range");
    }
}
