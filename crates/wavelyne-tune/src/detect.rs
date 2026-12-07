//! Pitch detection (PRD FR-040; roadmap TASK-045): the sung line's period,
//! read every few milliseconds, and whether it is voiced at all.
//!
//! ⛔⛔ **The detector is Freally MIDI Master's**, consumed at the pinned shared
//! tag: McLeod's normalised square difference function with its first-peak
//! rule and parabolic interpolation (`freally_extract::pitch::Tracker`, made
//! allocation-free upstream for this, `shared-v22`). This file only feeds it on
//! the audio thread:
//!
//! 1. **Decimated to about 6 kHz** through a windowed-sinc low-pass, because the
//!    tracker's cost is `window · lags` and both shrink with the rate: a vocal's
//!    fundamental (60–1200 Hz) survives, and at 48 kHz the read costs a
//!    sixty-fourth of the full rate's (TASK-052: 8 kHz cost 0.41 % of a core at
//!    Mix's hop, 6 kHz a little over half that).
//! 2. **Refined at the full rate**, with the same function
//!    (`freally_extract::pitch::nsdf_at`) at the few lags around the decimated
//!    answer, so a note is read to a cent or two rather than to a decimated
//!    sample.
//! 3. **Voiced with hysteresis**: clarity (the NSDF peak's height) and level
//!    must both rise past one bar to start a voiced run and fall past a lower
//!    one to end it — a breath, an "s" or the room between phrases is unvoiced,
//!    and Tune leaves it alone.
//!
//! Nothing here allocates after [`Detector::new`].

use freally_extract::pitch::{nsdf_at, Tracker};

use crate::ring::Ring;

/// The lowest and highest fundamental Tune listens for (FR-040).
pub const MIN_HZ: f32 = 60.0;
/// The highest fundamental Tune listens for.
pub const MAX_HZ: f32 = 1_200.0;

/// The rate the period is first read at.
const ANALYSIS_RATE: f32 = 6_000.0;
/// The low-pass's cut-off, as a share of the decimated rate (1.8 kHz at
/// 6 kHz): the voice's top fundamental through, and the band that would fold
/// back stopped before the new Nyquist.
const CUTOFF: f32 = 0.3;
/// Taps per decimation step: a 129-tap filter at 48 kHz.
const TAPS_PER_STEP: usize = 16;

/// A peak this clear may be a pitch; under it, nothing is read.
const CANDIDATE: f32 = 0.5;
/// Clarity and level to start a voiced run, and to keep one going.
const ENTER_CLARITY: f32 = 0.8;
const STAY_CLARITY: f32 = 0.6;
const ENTER_DB: f32 = -50.0;
const STAY_DB: f32 = -56.0;

/// One reading.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Frame {
    /// The middle of the window read, in input frames since the detector
    /// started.
    pub at: f64,
    /// The period at the full rate, in frames — 0 when none was found.
    pub period: f32,
    /// The NSDF peak's height at the period, 0–1.
    pub clarity: f32,
    /// Whether a pitch was found.
    pub voiced: bool,
}

impl Frame {
    /// The pitch as a MIDI note number (69 is A 440), fractional; `None`
    /// unless a period was found.
    pub fn midi(&self, sample_rate: f32) -> Option<f32> {
        (self.period > 0.0).then(|| hz_to_midi(sample_rate / self.period))
    }

    /// [`Frame::midi`], only when voiced: the pitch that counts.
    pub fn voiced_midi(&self, sample_rate: f32) -> Option<f32> {
        self.midi(sample_rate).filter(|_| self.voiced)
    }
}

/// A frequency as a fractional MIDI note number.
pub fn hz_to_midi(hz: f32) -> f32 {
    69.0 + 12.0 * (hz / 440.0).log2()
}

/// A fractional MIDI note number's frequency.
pub fn midi_to_hz(midi: f32) -> f32 {
    440.0 * ((midi - 69.0) / 12.0).exp2()
}

/// The anti-alias low-pass, read once per decimated sample: a symmetric FIR
/// over a history written twice over, so its taps always read one slice.
#[derive(Debug, Clone)]
struct Decimator {
    /// The taps' first half and the middle one (the rest mirror them).
    half: Vec<f32>,
    n: usize,
    hist: Vec<f32>,
    pos: usize,
}

impl Decimator {
    fn new(taps: &[f32]) -> Self {
        let n = taps.len();
        Self {
            half: taps[..n / 2 + 1].to_vec(),
            n,
            hist: vec![0.0; 2 * n],
            pos: 0,
        }
    }

    fn push(&mut self, x: f32) {
        self.hist[self.pos] = x;
        self.hist[self.pos + self.n] = x;
        self.pos = (self.pos + 1) % self.n;
    }

    /// The filter's output now: each pair of mirrored taps once, in four sums.
    fn out(&self) -> f32 {
        let s = &self.hist[self.pos..self.pos + self.n];
        let m = self.n / 2;
        let mut acc = [0.0f32; 4];
        for (k, h) in self.half[..m].iter().enumerate() {
            acc[k & 3] += h * (s[k] + s[self.n - 1 - k]);
        }
        acc[0] + acc[1] + acc[2] + acc[3] + self.half[m] * s[m]
    }

    fn clear(&mut self) {
        self.hist.fill(0.0);
        self.pos = 0;
    }
}

/// The streaming pitch detector (one per channel group; Tune reads the mid).
#[derive(Debug, Clone)]
pub struct Detector {
    sample_rate: f32,
    /// Full-rate frames per decimated one.
    factor: usize,
    decimator: Decimator,
    /// The decimator's delay, in full-rate frames.
    delay: usize,
    full: Ring<f32>,
    small: Ring<f32>,
    tracker: Tracker,
    /// The decimated lags searched.
    min_lag: usize,
    max_lag: usize,
    /// The full-rate frames the decimated window stands for.
    full_window: usize,
    /// Scratch for the windows, laid out in order.
    small_scratch: Vec<f32>,
    full_scratch: Vec<f32>,
    /// Full-rate frames between readings.
    hop: usize,
    phase: usize,
    since: usize,
    voiced: bool,
}

impl Detector {
    /// A detector for `sample_rate`, reading every `hop` frames (allocates:
    /// build it off the audio thread).
    pub fn new(sample_rate: f32, hop: usize) -> Self {
        let factor = ((sample_rate / ANALYSIS_RATE).round() as usize).max(1);
        let small_rate = sample_rate / factor as f32;
        // ⛔ one lag of headroom under the top note's period: the tracker looks
        // for peaks only past `min_lag`, so a peak sitting on it is never
        // found (at 6 kHz, 1150 Hz is a lag of 5.2: searched from 5, the third
        // peak was taken, 19 semitones low)
        let min_lag = ((small_rate / MAX_HZ).floor() as usize)
            .saturating_sub(1)
            .max(2);
        let max_lag = (small_rate / MIN_HZ).ceil() as usize;
        let window = 2 * max_lag + 2;
        let n = TAPS_PER_STEP * factor + 1;
        let taps = lowpass(n, CUTOFF / factor as f32);
        let full_window = window * factor;
        Self {
            sample_rate,
            factor,
            decimator: Decimator::new(&taps),
            delay: (n - 1) / 2,
            full: Ring::new(full_window + n + 1),
            small: Ring::new(window + 1),
            tracker: Tracker::new(max_lag),
            min_lag,
            max_lag,
            full_window,
            small_scratch: vec![0.0; window],
            full_scratch: vec![0.0; full_window],
            hop: hop.max(1),
            phase: 0,
            since: 0,
            voiced: false,
        }
    }

    /// Forget everything heard.
    pub fn reset(&mut self) {
        self.full.restart();
        self.small.restart();
        self.decimator.clear();
        self.phase = 0;
        self.since = 0;
        self.voiced = false;
    }

    /// Take one sample; every `hop` samples, a reading.
    pub fn push(&mut self, x: f32) -> Option<Frame> {
        let x = if x.is_finite() { x } else { 0.0 };
        self.full.push(x);
        self.decimator.push(x);
        self.phase += 1;
        if self.phase >= self.factor {
            self.phase = 0;
            self.small.push(self.decimator.out());
        }
        self.since += 1;
        if self.since < self.hop {
            return None;
        }
        self.since = 0;
        Some(self.read())
    }

    /// Read the newest window.
    fn read(&mut self) -> Frame {
        // The decimated window ends `delay + phase` frames back: the newest
        // decimated sample is that old at the full rate.
        let skip = self.delay + self.phase;
        let at = self.full.written() as f64 - (skip + self.full_window / 2) as f64;
        let unvoiced = Frame {
            at,
            ..Frame::default()
        };
        // ⛔ nothing is read before a whole window has been heard since the
        // start: the rings keep what they held before a reset, unread
        if self.full.written() < (skip + self.full_window) as u64 {
            self.voiced = false;
            return unvoiced;
        }
        let power = (skip..skip + self.full_window)
            .map(|k| self.full.back(k).powi(2))
            .sum::<f32>()
            / self.full_window as f32;
        let level_db = 10.0 * power.max(1e-20).log10();
        // ⛔ too quiet to be voiced: no period is read (a breath, the room
        // between phrases) — the tracker is most of the detector's cost
        if level_db <= if self.voiced { STAY_DB } else { ENTER_DB } {
            self.voiced = false;
            return unvoiced;
        }

        self.small.copy_to(&mut self.small_scratch, 0);
        let found = self
            .tracker
            .period(&self.small_scratch, self.min_lag, self.max_lag, CANDIDATE)
            .and_then(|p| self.refine(p.lag * self.factor as f32, skip));
        let Some((period, clarity)) = found else {
            self.voiced = false;
            return unvoiced;
        };
        let hz = self.sample_rate / period;
        let in_range = (MIN_HZ * 0.97..=MAX_HZ * 1.03).contains(&hz);
        self.voiced = in_range
            && clarity
                >= if self.voiced {
                    STAY_CLARITY
                } else {
                    ENTER_CLARITY
                };
        Frame {
            at,
            period: if in_range { period } else { 0.0 },
            clarity,
            voiced: self.voiced,
        }
    }

    /// The period near `guess` (full-rate frames), to a fraction of a frame,
    /// with its NSDF's height: climbed to from `guess` within reach of the
    /// decimated answer, and a parabola through the peak and its neighbours.
    /// `None` when the window cannot hold it.
    fn refine(&mut self, guess: f32, skip: usize) -> Option<(f32, f32)> {
        let reach = self.factor / 2 + 2;
        let centre = guess.round() as usize;
        let low = centre.checked_sub(reach)?.max(2);
        let high = centre + reach;
        // Only as much window as the period needs — three periods, at least
        // two and a lag — ⛔ from the window's middle, where the reading is
        // stamped (from its end, a reading described audio 12 ms later than
        // its stamp, and lagged a vibrato by as much).
        let len = (3 * (high + 1)).min(self.full_window);
        if len < 2 * (high + 1) + 2 {
            return None;
        }
        let start = (self.full_window - len) / 2;
        let window = &mut self.full_scratch[..len];
        self.full
            .copy_to(window, skip + self.full_window - start - len);
        let window = &*window;
        let value = |lag: usize| nsdf_at(window, lag);
        let mut lag = centre.clamp(low, high);
        let (mut b, mut h, mut n) = (value(lag - 1), value(lag), value(lag + 1));
        while n > h && lag < high {
            lag += 1;
            (b, h, n) = (h, n, value(lag + 1));
        }
        while b > h && lag > low {
            lag -= 1;
            (b, h, n) = (value(lag - 1), b, h);
        }
        let curve = b - 2.0 * h + n;
        let fraction = if curve.abs() > f32::EPSILON {
            (0.5 * (b - n) / curve).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        Some((lag as f32 + fraction, h.clamp(0.0, 1.0)))
    }

    /// Read every `hop` frames from now on.
    pub fn set_hop(&mut self, hop: usize) {
        self.hop = hop.max(1);
    }

    /// Frames between readings.
    pub fn hop(&self) -> usize {
        self.hop
    }

    /// The full-rate frames the window read spans.
    #[cfg(test)]
    fn window(&self) -> usize {
        self.full_window
    }
}

/// A windowed-sinc low-pass of `n` taps (odd), cut off at `cutoff` cycles per
/// sample, Blackman-windowed and summed to 1.
fn lowpass(n: usize, cutoff: f32) -> Vec<f32> {
    let m = (n - 1) as f64;
    let fc = f64::from(cutoff);
    let mut taps: Vec<f64> = (0..n)
        .map(|i| {
            let x = i as f64 - m / 2.0;
            let sinc = if x == 0.0 {
                2.0 * fc
            } else {
                (2.0 * std::f64::consts::PI * fc * x).sin() / (std::f64::consts::PI * x)
            };
            let t = 2.0 * std::f64::consts::PI * i as f64 / m.max(1.0);
            let blackman = 0.42 - 0.5 * t.cos() + 0.08 * (2.0 * t).cos();
            sinc * blackman
        })
        .collect();
    let sum: f64 = taps.iter().sum();
    for t in &mut taps {
        *t /= sum;
    }
    taps.into_iter().map(|t| t as f32).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus;

    const RATE: f32 = 48_000.0;

    /// Every reading of `x` (one per `hop`).
    fn frames(x: &[f32], hop: usize) -> Vec<Frame> {
        let mut d = Detector::new(RATE, hop);
        x.iter().filter_map(|&v| d.push(v)).collect()
    }

    /// A steady sine is read to well within a cent, from 60 Hz to 1200 Hz, and
    /// voiced.
    #[test]
    fn a_sine_is_read_to_a_cent() {
        for hz in [62.0, 98.0, 220.0, 440.0, 659.3, 1_150.0] {
            let x = corpus::sine(hz, RATE, 24_000, 0.3);
            let read = frames(&x, 288);
            let late = &read[read.len() / 2..];
            for f in late {
                assert!(f.voiced, "{hz} Hz: {f:?}");
                let cents = 100.0 * (f.midi(RATE).unwrap() - hz_to_midi(hz));
                assert!(cents.abs() < 1.0, "{hz} Hz: {cents:.2} cents");
            }
        }
    }

    /// Silence and noise are unvoiced; a quiet note under the level bar is too.
    #[test]
    fn noise_silence_and_whispers_are_unvoiced() {
        let noise = corpus::noise(24_000, 0.3, 7);
        assert!(frames(&noise, 288).iter().all(|f| !f.voiced));
        assert!(frames(&[0.0; 24_000], 288).iter().all(|f| !f.voiced));
        let faint = corpus::sine(220.0, RATE, 24_000, 0.002);
        assert!(frames(&faint, 288).iter().all(|f| !f.voiced));
    }

    /// The reading's time is the middle of the window read: a note starting at
    /// 0.5 s is first voiced in a reading stamped within half a window of it.
    #[test]
    fn a_reading_is_stamped_at_its_windows_middle() {
        let mut x = vec![0.0; 24_000];
        x.extend(corpus::sine(220.0, RATE, 24_000, 0.3));
        let read = frames(&x, 96);
        let first = read.iter().find(|f| f.voiced).expect("voiced");
        let half = Detector::new(RATE, 96).window() as f64 / 2.0;
        assert!(
            (first.at - 24_000.0).abs() < half,
            "first voiced at {}",
            first.at
        );
    }

    #[test]
    fn the_low_pass_passes_the_voice_and_stops_the_alias() {
        let taps = lowpass(129, CUTOFF / 8.0);
        let gain = |hz: f32| {
            let w = 2.0 * std::f32::consts::PI * hz / RATE;
            let (re, im) = taps
                .iter()
                .enumerate()
                .fold((0.0, 0.0), |(re, im), (k, h)| {
                    (re + h * (w * k as f32).cos(), im - h * (w * k as f32).sin())
                });
            20.0 * (re * re + im * im).sqrt().log10()
        };
        // the top of the voice's range through, a decibel or so down; what
        // would fold back under the new Nyquist (3 kHz) stopped
        assert!(gain(1_200.0) > -1.5, "{}", gain(1_200.0));
        assert!(gain(3_300.0) < -40.0, "{}", gain(3_300.0));
    }
}
