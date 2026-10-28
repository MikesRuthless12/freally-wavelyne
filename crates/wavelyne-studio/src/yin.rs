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
//! No dip under the threshold (noise, a breath, a consonant) or a frame quieter than −100 dBFS is
//! no pitch: `None`. The confidence is `1 − d′` at the interpolated minimum, in 0…1.
//!
//! **Range:** [`MIN_HZ`]…[`MAX_HZ`] (60–1000 Hz: a bass's low B♭ to a soprano's top B). The frame
//! [`window_for`] a rate holds two and a half of the longest periods (2048 samples at 44.1 and
//! 48 kHz); a shorter window narrows how low it looks.
//!
//! ⚠ **Offline.** It runs on a worker thread (a card's pitch line, a pitch move), never the audio
//! thread. [`Yin::new`] allocates and [`Yin::detect`] then never does; [`track`] allocates its
//! padded copy and its result. The same samples give the same bits every time.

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
    /// `d′(τ)` for τ in `0..=max_lag + 1` (one past the longest, for the interpolation).
    normalised: Vec<f32>,
}

impl Yin {
    /// For frames of `window` samples (at least 8) at `sample_rate` (held to 1–768 kHz). A window
    /// under [`window_for`] the rate shortens the longest period looked for to fit.
    pub fn new(sample_rate: f32, window: usize) -> Self {
        let sample_rate = rate(sample_rate);
        let window = window.max(8);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (longest, shortest) = (
            (sample_rate / MIN_HZ).ceil() as usize,
            (sample_rate / MAX_HZ).floor() as usize,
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
        self.normalise(frame);
        let lag = self.first_dip()?;
        let (period, floor) = self.refine(lag);
        Some((self.sample_rate / period, (1.0 - floor).clamp(0.0, 1.0)))
    }

    /// Steps 1 and 2: `d′` for every lag up to one past the longest.
    fn normalise(&mut self, frame: &[f32]) {
        let top = self.max_lag + 1;
        let width = self.window - top;
        let head = &frame[..width];
        let mut running = 0.0f32;
        self.normalised[0] = 1.0;
        for (lag, slot) in self.normalised.iter_mut().enumerate().take(top + 1).skip(1) {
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
    }

    /// Step 3: the first lag under the threshold, followed down to its local minimum.
    fn first_dip(&self) -> Option<usize> {
        let d = &self.normalised;
        let mut lag = (self.min_lag..=self.max_lag).find(|&lag| d[lag] < THRESHOLD)?;
        while lag < self.max_lag && d[lag + 1] < d[lag] {
            lag += 1;
        }
        Some(lag)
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
    let hop = hop.max(1);
    let window = window_for(sample_rate);
    let mut yin = Yin::new(sample_rate, window);
    let mut padded = vec![0.0; samples.len() + window];
    padded[window / 2..window / 2 + samples.len()].copy_from_slice(samples);
    (0..samples.len().div_ceil(hop))
        .map(|i| {
            yin.detect(&padded[i * hop..i * hop + window])
                .map(|(hz, _)| hz)
        })
        .collect()
}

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
