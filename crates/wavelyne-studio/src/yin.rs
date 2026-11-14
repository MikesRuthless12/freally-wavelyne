//! YIN pitch detection (de Cheveigné & Kawahara, *YIN, a fundamental frequency estimator for
//! speech and music*, JASA 111(4), 2002): the pitch line a vocal's card draws, and the periods a
//! pitch move ([`crate::pitch`]) lays its marks by.
//!
//! **The algorithm**, on a frame of [`Yin::window`] samples:
//!
//! 1. the difference function `d(τ) = Σ (x[j] − x[j + τ])²`, summed over the frame's first
//!    `window − (longest lag + 1)` samples, for every lag up to the longest period looked for
//!    ([`MIN_HZ`]);
//! 2. its cumulative mean normalised form `d′(τ) = d(τ) · τ / Σ₁..τ d`: about 1 where nothing
//!    repeats, dipping toward 0 at the period and its multiples;
//! 3. the absolute threshold: the first lag, from the shortest period looked for ([`MAX_HZ`]) up,
//!    whose `d′` falls under [`THRESHOLD`], followed down to its local minimum. The *first* dip:
//!    a strong second harmonic's dip at half the period stays above the threshold (`d′` there is
//!    about `2 / (1 + a²)` for a second harmonic `a` times the fundamental), so it is not taken
//!    for the pitch, and the period's multiples are never reached;
//! 4. parabolic interpolation through that minimum and its two neighbours, for a period finer
//!    than a sample.
//!
//! Steps 1–3 run together, lag by lag, and stop one lag past the minimum: nothing past it is
//! read, so the answer is the whole curve's, bit for bit, for a fraction of the work on a voiced
//! frame (`Yin::first_dip`).
//!
//! No dip under the threshold (noise, a breath, a consonant) or a frame quieter than −100 dBFS is
//! no pitch: `None`. The confidence is `1 − d′` at the interpolated minimum, in 0…1.
//!
//! **Range:** [`MIN_HZ`]…[`MAX_HZ`] (60–1000 Hz: a bass's low B♭ to a soprano's top B). The frame
//! [`window_for`] a rate holds two and a half of the longest periods (2048 samples at 44.1 and
//! 48 kHz); a shorter window narrows how low it looks.
//!
//! ⚠ **Offline, but for one door.** It runs on a worker thread (a card's pitch line, a pitch
//! move) — and [`Yin::detect`] alone also on the audio thread, inside the pitch engine's live path
//! ([`crate::pitch::live`], Wavelyne's TASK-650). [`Yin::new`] allocates and [`Yin::detect`] then
//! never does (`tests/no_alloc.rs`); [`track`] allocates its padded copy and its result. The same
//! samples give the same bits every time.

use crate::util::held;

/// The lowest pitch looked for, in Hz.
pub const MIN_HZ: f32 = 60.0;
/// The highest pitch looked for, in Hz.
pub const MAX_HZ: f32 = 1000.0;
/// YIN's absolute threshold on `d′`: a frame whose first dip falls under it has a pitch.
pub const THRESHOLD: f32 = 0.15;
/// A frame's mean square under this (−100 dBFS) is silence: no pitch.
const SILENCE: f32 = 1e-10;
/// The difference function is summed in this many lanes, so the compiler can vectorise it; their
/// order is fixed, so the bits are too.
const LANES: usize = 8;

/// A sample rate held to what a studio runs at (1–768 kHz; not a number: 48 kHz), so no window
/// is absurd.
pub(crate) fn rate(sample_rate: f32) -> f32 {
    held(sample_rate, 1_000.0, 768_000.0, 48_000.0)
}

/// The frame length for `sample_rate`: the smallest power of two holding two and a half of the
/// longest periods looked for (2048 at 44.1 and 48 kHz, 4096 at 96 kHz).
pub fn window_for(sample_rate: f32) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let samples = (rate(sample_rate) / MIN_HZ * 2.5).ceil() as usize;
    samples.next_power_of_two()
}

/// A pitch detector for one rate and frame length, its working buffer built once.
#[derive(Clone, Debug)]
pub struct Yin {
    sample_rate: f32,
    window: usize,
    /// The shortest period looked for, in samples.
    min_lag: usize,
    /// The longest.
    max_lag: usize,
    /// `d′(τ)` for τ in `0..=max_lag + 1` (one past the longest, for the interpolation). ⚠ Only
    /// as far as the last frame's `first_dip` went is that frame's; past it, an earlier one's.
    normalised: Vec<f32>,
}

impl Yin {
    /// For frames of `window` samples (at least 8) at `sample_rate` (held to 1–768 kHz). A window
    /// under [`window_for`] the rate shortens the longest period looked for to fit.
    pub fn new(sample_rate: f32, window: usize) -> Self {
        Self::with_range(sample_rate, window, MIN_HZ, MAX_HZ)
    }

    /// ⛔ **The same detector over another range of pitches** — Wavelyne's TASK-441: the low
    /// end's kicks and subs sit at 25–320 Hz, under [`MIN_HZ`], and are tracked on a signal
    /// decimated to a few kilohertz (`crate::lowend`). One YIN, not a second: only the lags it
    /// looks between move. A range that is not a number, or upside down, is the default one.
    pub fn with_range(sample_rate: f32, window: usize, min_hz: f32, max_hz: f32) -> Self {
        let sample_rate = rate(sample_rate);
        let window = window.max(8);
        let (min_hz, max_hz) =
            if min_hz.is_finite() && max_hz.is_finite() && min_hz > 0.0 && max_hz > min_hz {
                (min_hz, max_hz)
            } else {
                (MIN_HZ, MAX_HZ)
            };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (longest, shortest) = (
            (sample_rate / min_hz).ceil() as usize,
            (sample_rate / max_hz).floor() as usize,
        );
        let max_lag = longest.min((window - 1) / 2);
        Self {
            sample_rate,
            window,
            min_lag: shortest.max(2),
            max_lag,
            normalised: vec![1.0; max_lag + 2],
        }
    }

    /// The frame length [`Yin::detect`] reads.
    pub fn window(&self) -> usize {
        self.window
    }

    /// The pitch of the frame's first [`Yin::window`] samples, in Hz, and the confidence (0…1);
    /// `None` for no pitch, silence, or a frame shorter than the window. Never allocates.
    pub fn detect(&mut self, frame: &[f32]) -> Option<(f32, f32)> {
        if frame.len() < self.window || self.min_lag >= self.max_lag {
            return None;
        }
        let frame = &frame[..self.window];
        #[allow(clippy::cast_precision_loss)]
        let mean_square = frame.iter().map(|x| x * x).sum::<f32>() / self.window as f32;
        if !mean_square.is_finite() || mean_square < SILENCE {
            return None;
        }
        let lag = self.first_dip(frame)?;
        let (period, floor) = self.refine(lag);
        Some((self.sample_rate / period, (1.0 - floor).clamp(0.0, 1.0)))
    }

    /// Steps 1 to 3, lag by lag: `d′` from lag 1 up, the first lag under the threshold followed
    /// down to its local minimum, and that minimum — or `None` when no lag up to the longest dips
    /// under the threshold.
    ///
    /// ⛔ **Only as far as step 3 reads it, and the same bits as the whole curve.** It stops once
    /// it holds `d′` one past the minimum (step 4's parabola reads that far and no further). Each
    /// `d′` it reaches is the same running sum taken in the same order the whole curve took, and
    /// nothing past the stop is ever read, so the answer is the bits it always was
    /// (`the_curve_stops_at_the_dip_and_answers_what_the_whole_curve_did`). ▶ Step 1 is nearly
    /// all of a frame's work, and a voice's period sits a third of the way up the lags at 48 kHz:
    /// a voiced frame worked out every lag past its pitch for nothing (M5+M6 `/simplify`,
    /// 2026-11-04 — TASK-412's whole-clip move spent most of its time there). An unvoiced frame
    /// still works out every lag, as it must to say it has no pitch.
    fn first_dip(&mut self, frame: &[f32]) -> Option<usize> {
        let top = self.max_lag + 1;
        let width = self.window - top;
        let head = &frame[..width];
        let mut running = 0.0f32;
        self.normalised[0] = 1.0;
        let mut dip: Option<usize> = None;
        for lag in 1..=top {
            let d = difference(head, &frame[lag..lag + width]);
            running += d;
            #[allow(clippy::cast_precision_loss)]
            let normalised = if running > 0.0 {
                d * lag as f32 / running
            } else {
                1.0
            };
            self.normalised[lag] = normalised;
            match dip {
                // ⚠ Here `lag` is one past `at`: still falling, the minimum is further on.
                Some(at) if at < self.max_lag && normalised < self.normalised[at] => {
                    dip = Some(lag);
                }
                Some(at) => return Some(at),
                None if (self.min_lag..=self.max_lag).contains(&lag) && normalised < THRESHOLD => {
                    dip = Some(lag);
                }
                None => {}
            }
        }
        // ⚠ Every dip found was answered above, one lag past its minimum: a lag is taken as a dip
        // only up to the longest, and `top` is one past it.
        None
    }

    /// ⛔ **How periodic the frame is at its most periodic** — the smallest `d′` anywhere over
    /// the lags looked between ([`Yin::with_range`]'s), and the pitch there in Hz; `None` for a
    /// frame shorter than the window or quieter than −100 dBFS. Never allocates.
    ///
    /// ▶ Wavelyne's TASK-626 (the patents file's D4): `Wavelyne De-Esser` classes a stretch
    /// as the voice **unvoiced** by this minimum standing high (noise repeats nowhere) and its
    /// neighbours **voiced** by it falling low, where [`Yin::detect`] answers only whether the
    /// first dip crossed [`THRESHOLD`]. ⚠ The whole curve, every lag: an unvoiced frame costs
    /// what it always did in `detect`, a voiced one the lags past its dip as well.
    pub fn lowest_dip(&mut self, frame: &[f32]) -> Option<(f32, f32)> {
        if frame.len() < self.window || self.min_lag >= self.max_lag {
            return None;
        }
        let frame = &frame[..self.window];
        #[allow(clippy::cast_precision_loss)]
        let mean_square = frame.iter().map(|x| x * x).sum::<f32>() / self.window as f32;
        if !mean_square.is_finite() || mean_square < SILENCE {
            return None;
        }
        let top = self.max_lag + 1;
        let width = self.window - top;
        let head = &frame[..width];
        let mut running = 0.0f32;
        let mut lowest = (f32::INFINITY, self.min_lag);
        for lag in 1..=self.max_lag {
            let d = difference(head, &frame[lag..lag + width]);
            running += d;
            #[allow(clippy::cast_precision_loss)]
            let normalised = if running > 0.0 {
                d * lag as f32 / running
            } else {
                1.0
            };
            if lag >= self.min_lag && normalised < lowest.0 {
                lowest = (normalised, lag);
            }
        }
        #[allow(clippy::cast_precision_loss)]
        let hz = self.sample_rate / lowest.1 as f32;
        Some((lowest.0, hz))
    }

    /// Step 4: the period (in samples, fractional) and `d′` at the parabola through the minimum.
    fn refine(&self, lag: usize) -> (f32, f32) {
        let d = &self.normalised;
        let (before, at, after) = (d[lag - 1], d[lag], d[lag + 1]);
        let curve = before - 2.0 * at + after;
        #[allow(clippy::cast_precision_loss)]
        let lag_f = lag as f32;
        if curve <= 0.0 {
            return (lag_f, at);
        }
        let shift = (0.5 * (before - after) / curve).clamp(-0.5, 0.5);
        (lag_f + shift, at - 0.25 * (before - after) * shift)
    }
}

/// `Σ (a[j] − b[j])²` over the shorter of the two, in [`LANES`] fixed lanes.
fn difference(a: &[f32], b: &[f32]) -> f32 {
    let (a_chunks, b_chunks) = (a.chunks_exact(LANES), b.chunks_exact(LANES));
    let (a_rest, b_rest) = (a_chunks.remainder(), b_chunks.remainder());
    let mut lanes = [0.0f32; LANES];
    for (x, y) in a_chunks.zip(b_chunks) {
        for ((lane, p), q) in lanes.iter_mut().zip(x).zip(y) {
            let d = p - q;
            *lane += d * d;
        }
    }
    let mut sum = lanes.iter().sum::<f32>();
    for (p, q) in a_rest.iter().zip(b_rest) {
        let d = p - q;
        sum += d * d;
    }
    sum
}

/// The pitch every `hop` samples (0 counts as 1) through `samples` at `sample_rate`: entry `i` is
/// the pitch of the [`window_for`] frame centred on sample `i · hop` (zeros past either end), in
/// Hz, or `None`. `samples.len().div_ceil(hop)` entries. **Offline:** allocates.
pub fn track(samples: &[f32], sample_rate: f32, hop: usize) -> Vec<Option<f32>> {
    track_reporting(samples, sample_rate, hop, &mut |_| {})
}

/// [`track`], telling `progress` how far through it is (0…1) every [`REPORT_EVERY`] frames —
/// the bulk of a pitch move's time (Wavelyne's TASK-412), so its bar can move while it runs.
pub fn track_reporting(
    samples: &[f32],
    sample_rate: f32,
    hop: usize,
    progress: &mut dyn FnMut(f64),
) -> Vec<Option<f32>> {
    let hop = hop.max(1);
    let window = window_for(sample_rate);
    let mut yin = Yin::new(sample_rate, window);
    let mut padded = vec![0.0; samples.len() + window];
    padded[window / 2..window / 2 + samples.len()].copy_from_slice(samples);
    let count = samples.len().div_ceil(hop);
    let mut line = Vec::with_capacity(count);
    for i in 0..count {
        if i.is_multiple_of(REPORT_EVERY) {
            #[allow(clippy::cast_precision_loss)]
            progress(i as f64 / count as f64);
        }
        line.push(
            yin.detect(&padded[i * hop..i * hop + window])
                .map(|(hz, _)| hz),
        );
    }
    line
}

/// How many frames of a [`track_reporting`] go by between two reports.
const REPORT_EVERY: usize = 256;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::Rng;
    use std::f64::consts::TAU;

    const RATE: f32 = 48_000.0;

    /// `seconds` of harmonics `1..=count` of `hz`, harmonic `k` at `amplitude(k)`, each starting
    /// at its own phase (so no two tests' waveforms line up by accident).
    fn tone(hz: f32, count: usize, amplitude: impl Fn(usize) -> f32, samples: usize) -> Vec<f32> {
        (0..samples)
            .map(|i| {
                let mut x = 0.0f64;
                for k in 1..=count {
                    #[allow(clippy::cast_precision_loss)]
                    let (k_f, i_f) = (k as f64, i as f64);
                    let phase = TAU * k_f * f64::from(hz) * i_f / f64::from(RATE) + 0.7 * k_f;
                    x += f64::from(amplitude(k)) * phase.sin();
                }
                #[allow(clippy::cast_possible_truncation)]
                let x = (0.3 * x) as f32;
                x
            })
            .collect()
    }

    fn assert_near(found: Option<(f32, f32)>, hz: f32, tolerance: f32, what: &str) {
        let (got, confidence) = found.unwrap_or_else(|| panic!("{what}: no pitch found"));
        assert!(
            (got - hz).abs() <= hz * tolerance,
            "{what}: {got} Hz for {hz} Hz"
        );
        assert!(
            confidence > 1.0 - THRESHOLD,
            "{what}: confidence {confidence}"
        );
    }

    #[test]
    fn sines_and_harmonic_tones_are_found_within_half_a_percent() {
        let mut yin = Yin::new(RATE, window_for(RATE));
        assert_eq!(yin.window(), 2048);
        for hz in [110.0, 220.0, 440.0] {
            let sine = tone(hz, 1, |_| 1.0, 2048);
            assert_near(yin.detect(&sine), hz, 0.005, &format!("{hz} Hz sine"));
            // A sawtooth's first eight harmonics, each at 1/k.
            #[allow(clippy::cast_precision_loss)]
            let saw = tone(hz, 8, |k| 1.0 / k as f32, 2048);
            assert_near(yin.detect(&saw), hz, 0.005, &format!("{hz} Hz sawtooth"));
        }
    }

    #[test]
    fn a_strong_second_harmonic_is_not_taken_for_the_octave() {
        // The second harmonic twice the fundamental: its half-period dip sits near d′ = 2/5,
        // well above the threshold, so the period found is the whole one.
        let mut yin = Yin::new(RATE, 2048);
        let x = tone(220.0, 2, |k| if k == 1 { 1.0 } else { 2.0 }, 2048);
        assert_near(yin.detect(&x), 220.0, 0.005, "220 Hz with a strong octave");
    }

    #[test]
    fn white_noise_and_silence_have_no_pitch() {
        let mut yin = Yin::new(RATE, 2048);
        let mut rng = Rng::new(0x5eed);
        for frame in 0..20 {
            let noise: Vec<f32> = (0..2048).map(|_| 0.5 * rng.next_bipolar()).collect();
            assert_eq!(yin.detect(&noise), None, "noise frame {frame}");
        }
        assert_eq!(yin.detect(&[0.0; 2048]), None, "silence");
        // Shorter than the window: no reading rather than a guess.
        assert_eq!(yin.detect(&tone(220.0, 1, |_| 1.0, 2047)), None);
    }

    /// ⛔ `detect` as it was before `Yin::first_dip` stopped at the dip: every lag's `d′`
    /// worked out, then the first under the threshold followed down — the reference the early
    /// stop is held to, bit for bit.
    fn detect_over_the_whole_curve(yin: &mut Yin, frame: &[f32]) -> Option<(f32, f32)> {
        if frame.len() < yin.window || yin.min_lag >= yin.max_lag {
            return None;
        }
        let frame = &frame[..yin.window];
        #[allow(clippy::cast_precision_loss)]
        let mean_square = frame.iter().map(|x| x * x).sum::<f32>() / yin.window as f32;
        if !mean_square.is_finite() || mean_square < SILENCE {
            return None;
        }
        let top = yin.max_lag + 1;
        let width = yin.window - top;
        let head = &frame[..width];
        let mut running = 0.0f32;
        yin.normalised[0] = 1.0;
        for (lag, slot) in yin.normalised.iter_mut().enumerate().take(top + 1).skip(1) {
            let d = difference(head, &frame[lag..lag + width]);
            running += d;
            #[allow(clippy::cast_precision_loss)]
            let normalised = if running > 0.0 {
                d * lag as f32 / running
            } else {
                1.0
            };
            *slot = normalised;
        }
        let d = &yin.normalised;
        let mut lag = (yin.min_lag..=yin.max_lag).find(|&lag| d[lag] < THRESHOLD)?;
        while lag < yin.max_lag && d[lag + 1] < d[lag] {
            lag += 1;
        }
        let (period, floor) = yin.refine(lag);
        Some((yin.sample_rate / period, (1.0 - floor).clamp(0.0, 1.0)))
    }

    #[test]
    fn the_curve_stops_at_the_dip_and_answers_what_the_whole_curve_did() {
        // ⛔ The early stop is an efficiency, never a change: every frame here, voiced or not,
        // reads the same bits both ways — tones across the whole range (a dip near the
        // shortest lag, and at 59 Hz one whose minimum is followed to the longest lag itself),
        // strong octaves, a glide, noise, a tone under noise, and a shortened window.
        let bits = |found: Option<(f32, f32)>| found.map(|(hz, c)| (hz.to_bits(), c.to_bits()));
        let mut frames: Vec<Vec<f32>> = Vec::new();
        for hz in [
            59.0, 60.5, 63.0, 80.0, 110.0, 196.0, 220.0, 330.0, 523.25, 880.0, 990.0,
        ] {
            frames.push(tone(hz, 1, |_| 1.0, 2048));
            #[allow(clippy::cast_precision_loss)]
            frames.push(tone(hz, 8, |k| 1.0 / k as f32, 2048));
            frames.push(tone(hz, 2, |k| if k == 1 { 1.0 } else { 2.0 }, 2048));
        }
        let mut rng = Rng::new(0x0dd_ba11);
        for _ in 0..40 {
            frames.push((0..2048).map(|_| 0.5 * rng.next_bipolar()).collect());
        }
        let glide = tone(
            240.0,
            6,
            |k| 0.8_f32.powi(i32::try_from(k).unwrap_or(0)),
            48_000,
        );
        for at in (0..48_000 - 2048).step_by(1_500) {
            let mut frame = glide[at..at + 2048].to_vec();
            for (i, x) in frame.iter_mut().enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let wobble = 1.0 + 0.3 * (i as f32 / 300.0).sin();
                *x = *x * wobble + 0.05 * rng.next_bipolar();
            }
            frames.push(frame);
        }
        for window in [2048, 1024, 512] {
            let (mut fast, mut whole) = (Yin::new(RATE, window), Yin::new(RATE, window));
            for (i, frame) in frames.iter().enumerate() {
                let (a, b) = (
                    fast.detect(frame),
                    detect_over_the_whole_curve(&mut whole, frame),
                );
                assert_eq!(
                    bits(a),
                    bits(b),
                    "window {window}, frame {i}: {a:?} against {b:?}"
                );
            }
        }
        // The whole track a pitch move reads, both ways, entry for entry, over the glide.
        let (hop, window) = (240, window_for(RATE));
        let mut padded = vec![0.0; glide.len() + window];
        padded[window / 2..window / 2 + glide.len()].copy_from_slice(&glide);
        let mut whole = Yin::new(RATE, window);
        for (i, hz) in track(&glide, RATE, hop).iter().enumerate() {
            let want = detect_over_the_whole_curve(&mut whole, &padded[i * hop..i * hop + window]);
            assert_eq!(
                hz.map(f32::to_bits),
                want.map(|(hz, _)| hz.to_bits()),
                "entry {i}"
            );
        }
        // ⚠ The 59 Hz sine's minimum is followed to the longest lag itself (60 Hz, give or take
        // the parabola's half a lag), so the stop's last case is among them.
        let mut yin = Yin::new(RATE, 2048);
        let edge = yin.detect(&tone(59.0, 1, |_| 1.0, 2048)).map(|(hz, _)| hz);
        assert!(edge.is_some_and(|hz| (hz - 60.0).abs() < 0.05), "{edge:?}");
        // And the frames cover both answers: pitches found, and none.
        let found = frames.iter().filter(|f| yin.detect(f).is_some()).count();
        assert!(
            found >= 20 && frames.len() - found >= 20,
            "{found} of {}",
            frames.len()
        );
    }

    #[test]
    fn the_lowest_dip_tells_a_voice_from_noise() {
        // ⛔ Wavelyne's TASK-626: a sung vowel repeats (its lowest `d′` near 0, at its pitch), a
        // hiss repeats nowhere (its lowest well above the 0.3 the de-esser calls unvoiced), and
        // silence answers nothing.
        let mut yin = Yin::with_range(RATE, 2048, 70.0, 1000.0);
        #[allow(clippy::cast_precision_loss)]
        let vowel = tone(220.0, 8, |k| 1.0 / k as f32, 2048);
        let (dip, hz) = yin.lowest_dip(&vowel).expect("a vowel has a dip");
        assert!(dip < 0.1, "a vowel's lowest d′ was {dip}");
        assert!((hz - 220.0).abs() < 220.0 * 0.03, "{hz} Hz");
        let mut rng = Rng::new(0x51b1);
        for frame in 0..10 {
            let noise: Vec<f32> = (0..2048).map(|_| 0.5 * rng.next_bipolar()).collect();
            let (dip, _) = yin.lowest_dip(&noise).expect("noise is not silence");
            assert!(dip > 0.5, "noise frame {frame}: lowest d′ {dip}");
        }
        assert_eq!(yin.lowest_dip(&[0.0; 2048]), None);
        assert_eq!(yin.lowest_dip(&vowel[..2047]), None);
    }

    #[test]
    fn the_track_follows_a_tone_into_silence_one_entry_per_hop() {
        // Half a second of a 220 Hz sawtooth, then half a second of nothing.
        #[allow(clippy::cast_precision_loss)]
        let mut x = tone(220.0, 8, |k| 1.0 / k as f32, 24_000);
        x.resize(48_000, 0.0);
        let line = track(&x, RATE, 240);
        assert_eq!(line.len(), 200);
        // Frames wholly inside the tone (centres 1024 samples clear of either edge) read 220 Hz;
        // frames wholly inside the silence read nothing.
        for (i, hz) in line.iter().enumerate() {
            let centre = i * 240;
            if (1024..24_000 - 1024).contains(&centre) {
                let hz = hz.unwrap_or_else(|| panic!("frame {i}: no pitch"));
                assert!((hz - 220.0).abs() < 1.1, "frame {i}: {hz} Hz");
            } else if centre >= 24_000 + 1024 {
                assert_eq!(*hz, None, "frame {i}");
            }
        }
        assert_eq!(track(&[], RATE, 240), Vec::<Option<f32>>::new());
        assert_eq!(track(&x[..5], RATE, 0).len(), 5, "a hop of 0 counts as 1");
    }
}
