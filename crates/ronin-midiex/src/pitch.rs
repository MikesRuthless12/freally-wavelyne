//! ⛔⛔ **WHAT PITCH A PIECE OF AUDIO IS** — TASK-099A, by autocorrelation.
//!
//! ⛔ **No model, no inference, no training** — this crate's rule. What is here
//! is the YIN family's first two steps, which is what the roadmap asks for:
//! *"monophonic pitch by autocorrelation/YIN"*.
//!
//! # ⛔ Why the difference function and not plain autocorrelation
//!
//! ⚠ **Plain autocorrelation is biased towards LOW lags** — the signal always
//! correlates with itself best at zero, and the peak-picking that follows
//! routinely lands an octave down. That octave error is the single most common
//! thing wrong with a pitch tracker, and a producer hears it immediately.
//!
//! ▶ YIN's answer is the **cumulative mean normalised difference**: divide each
//! lag's difference by the running mean of every difference before it, which
//! makes the first *dip below a threshold* the answer rather than the deepest
//! one. The bias is normalised away instead of guessed around.
//!
//! # ⚠ It is monophonic, and it says so
//!
//! ⛔ FR-054. A chord has no single pitch, and this returns the strongest
//! periodicity it can find — which for a chord is usually the root and sometimes
//! is not. ▶ The conversion a producer gets is one they **edit**, and the
//! product says so rather than pretending otherwise.

/// ⛔ **The lowest note this will look for**, in hertz.
///
/// ⚠ **Roughly E1** — below the lowest string of a bass guitar. Looking lower
/// costs a longer analysis window for every clip and finds mostly room rumble.
pub const LOWEST_HZ: f64 = 40.0;

/// ⛔ **The highest**, roughly C7. ⚠ Above this a real instrument's fundamental
/// is weaker than its own harmonics and the answer is not trustworthy.
pub const HIGHEST_HZ: f64 = 2_100.0;

/// ⛔ **How periodic a window has to be before its pitch is believed.**
///
/// ⚠ **0.15 is YIN's own published figure**, and it matters more than it looks:
/// too low and a cymbal gets a note, too high and a breathy vocal gets none.
/// ▶ A window that fails it is **unpitched**, which is an answer.
pub const CLARITY: f64 = 0.15;

/// What a window turned out to be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pitched {
    /// The fundamental, in hertz.
    pub hz: f64,
    /// ⛔ **How periodic it was, 0…1** — 1 is a pure tone.
    pub clarity: f64,
}

/// ⛔⛔ **THE PITCH OF ONE WINDOW OF AUDIO**, or `None` for unpitched.
///
/// # Panics
/// Never. ⚠ Every index is bounded by the slice's own length.
#[must_use]
pub fn of(samples: &[f32], sample_rate: f64) -> Option<Pitched> {
    if sample_rate <= 0.0 || samples.len() < 64 {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let min_lag = (sample_rate / HIGHEST_HZ).floor().max(2.0) as usize;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let max_lag = (sample_rate / LOWEST_HZ).ceil() as usize;
    // ⚠ **Half the window at most.** A lag longer than that has too few
    // overlapping samples to mean anything, and the difference function goes
    // quiet for the wrong reason.
    let max_lag = max_lag.min(samples.len() / 2);
    if max_lag <= min_lag {
        return None;
    }

    // ⛔ **The squared difference at each lag** — YIN step 1.
    let mut difference = vec![0.0_f64; max_lag + 1];
    for (lag, slot) in difference.iter_mut().enumerate().skip(1) {
        let mut total = 0.0_f64;
        for index in 0..(samples.len() - lag) {
            let delta = f64::from(samples[index]) - f64::from(samples[index + lag]);
            total += delta * delta;
        }
        *slot = total;
    }

    // ⛔ **The cumulative mean normalised difference** — YIN step 2, and the
    // whole reason this is not plain autocorrelation. See the module note.
    let mut normalised = vec![1.0_f64; max_lag + 1];
    let mut running = 0.0_f64;
    for lag in 1..=max_lag {
        running += difference[lag];
        normalised[lag] = if running <= f64::EPSILON {
            1.0
        } else {
            #[allow(clippy::cast_precision_loss)]
            let mean = running / lag as f64;
            difference[lag] / mean
        };
    }

    // ⛔ **The FIRST dip below the threshold, not the deepest.** The deepest is
    // often an octave down; the first one below is the fundamental.
    let mut chosen: Option<usize> = None;
    for lag in min_lag..=max_lag {
        if normalised[lag] < CLARITY {
            // ⚠ Walk down to the bottom of THIS dip, so the estimate sits at the
            // minimum rather than on its shoulder.
            let mut best = lag;
            while best < max_lag && normalised[best + 1] < normalised[best] {
                best += 1;
            }
            chosen = Some(best);
            break;
        }
    }
    // ⚠ **Nothing passed the threshold: the window is unpitched.** A fallback to
    // the global minimum would give a cymbal a note, which is the failure the
    // threshold exists for.
    let lag = chosen?;

    // ⛔ **Parabolic interpolation around the minimum.** Without it the answer is
    // quantised to whole samples, which at 1 kHz on 48 kHz audio is a **third of
    // a semitone** — audibly out of tune on a rendered result.
    #[allow(clippy::cast_precision_loss)]
    let refined = {
        let here = normalised[lag];
        let before = normalised[lag.saturating_sub(1)];
        let after = normalised[(lag + 1).min(max_lag)];
        let bottom = 2.0 * (2.0 * here - before - after);
        if bottom.abs() < f64::EPSILON {
            lag as f64
        } else {
            lag as f64 + (after - before) / bottom
        }
    };

    if refined <= 0.0 {
        return None;
    }
    let hz = sample_rate / refined;
    if !(LOWEST_HZ..=HIGHEST_HZ).contains(&hz) {
        return None;
    }
    Some(Pitched {
        hz,
        clarity: (1.0 - normalised[lag]).clamp(0.0, 1.0),
    })
}

/// ⛔ **The MIDI note a frequency is**, and how far off it sits.
///
/// ⚠ **A440 equal temperament**, stated rather than assumed: everything else in
/// this product that converts pitch uses it, and two answers to *"what note is
/// 440 Hz"* is one too many.
#[must_use]
pub fn note_of(hz: f64) -> Option<u8> {
    if hz <= 0.0 {
        return None;
    }
    let semitones = 69.0 + 12.0 * (hz / 440.0).log2();
    if !(0.0..=127.0).contains(&semitones) {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Some(semitones.round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sine at `hz`, one second long.
    fn sine(hz: f64, sample_rate: f64) -> Vec<f32> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let length = sample_rate as usize;
        (0..length)
            .map(|index| {
                #[allow(clippy::cast_precision_loss)]
                let time = index as f64 / sample_rate;
                #[allow(clippy::cast_possible_truncation)]
                {
                    (std::f64::consts::TAU * hz * time).sin() as f32
                }
            })
            .collect()
    }

    #[test]
    fn a_sine_is_the_note_it_is() {
        for (hz, note) in [(440.0, 69_u8), (220.0, 57), (110.0, 45), (880.0, 81)] {
            let found = of(&sine(hz, 48_000.0), 48_000.0).expect("a sine is pitched");
            assert!(
                (found.hz - hz).abs() < hz * 0.01,
                "{hz} Hz came back as {}",
                found.hz
            );
            assert_eq!(note_of(found.hz), Some(note));
        }
    }

    /// ⛔⛔ **THE OCTAVE ERROR, WHICH IS WHAT YIN IS FOR.**
    ///
    /// ⚠ A tone with a strong second harmonic is where plain autocorrelation
    /// answers an octave down. If this test ever reports 110 Hz for 220, the
    /// cumulative mean normalisation has been lost.
    #[test]
    fn a_tone_with_a_strong_harmonic_is_not_heard_an_octave_down() {
        let sample_rate = 48_000.0;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let length = sample_rate as usize;
        let samples: Vec<f32> = (0..length)
            .map(|index| {
                #[allow(clippy::cast_precision_loss)]
                let time = index as f64 / sample_rate;
                let first = (std::f64::consts::TAU * 220.0 * time).sin();
                let second = 0.8 * (std::f64::consts::TAU * 440.0 * time).sin();
                #[allow(clippy::cast_possible_truncation)]
                {
                    ((first + second) * 0.5) as f32
                }
            })
            .collect();

        let found = of(&samples, sample_rate).expect("pitched");
        assert_eq!(
            note_of(found.hz),
            Some(57),
            "heard {} Hz, which is the wrong octave",
            found.hz
        );
    }

    #[test]
    fn noise_is_unpitched_rather_than_given_a_note() {
        // ⚠ A deterministic pseudo-random sequence: a test that is sometimes
        // pitched is a test nobody can act on.
        let mut state = 0x2545_F491_4F6C_DD1D_u64;
        let samples: Vec<f32> = (0..48_000)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                #[allow(clippy::cast_precision_loss)]
                {
                    ((state >> 40) as f32 / 8_388_608.0) - 1.0
                }
            })
            .collect();
        assert!(of(&samples, 48_000.0).is_none());
    }

    #[test]
    fn silence_is_unpitched() {
        assert!(of(&vec![0.0; 48_000], 48_000.0).is_none());
    }

    #[test]
    fn a_window_too_short_to_hold_a_period_is_answered_rather_than_indexed_past() {
        assert!(of(&[0.5; 8], 48_000.0).is_none());
        assert!(of(&[], 48_000.0).is_none());
        assert!(of(&sine(440.0, 48_000.0), 0.0).is_none());
    }

    #[test]
    fn a_frequency_outside_the_midi_range_has_no_note() {
        assert!(note_of(0.0).is_none());
        assert!(note_of(-1.0).is_none());
        // ⚠ Above MIDI 127 (~12.5 kHz) there is no note to name.
        assert!(note_of(20_000.0).is_none());
        assert_eq!(note_of(440.0), Some(69));
    }

    /// ⚠ **The interpolation is not decoration.** Quantising to whole samples at
    /// 1 kHz on 48 kHz audio is a third of a semitone — audibly out of tune.
    #[test]
    fn the_estimate_is_finer_than_one_sample_of_lag() {
        let found = of(&sine(1_000.0, 48_000.0), 48_000.0).expect("pitched");
        // 48 samples of lag is 1000 Hz; 47 is 1021 Hz; 49 is 979 Hz.
        assert!(
            (found.hz - 1_000.0).abs() < 5.0,
            "{} Hz is more than a whole lag away from 1000",
            found.hz
        );
    }
}
