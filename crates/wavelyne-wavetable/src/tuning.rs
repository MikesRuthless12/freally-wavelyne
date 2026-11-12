//! ⛔ **From a note to a pitch — the one function** (TASK-672's seam).
//!
//! ▶ Every pitch in the engine is a position in equal-tempered semitones (69 is A4), so octave,
//! semitone, coarse, bend, glide and modulation all add in one unit. [`Tuning::pitch_of`] is the
//! one place a played note becomes that position: equal temperament now, and a Scala scale on a
//! KBM keyboard map when TASK-672's builder fills the table ([`Tuning::from_table`]) from the
//! state blob's tuning section, off the audio thread. [`hz`] turns a position into hertz.
//!
//! ⚠ A pitch bend and a glide are equal-tempered on top of the tuned note, as on every
//! microtonal synth: the bend wheel's semitone is a semitone whatever the scale.

/// Where A4 sits in the engine's pitch positions.
pub const A4: f64 = 69.0;

/// ⛔ **A pitch position to hertz**, against `concert` (A4's frequency).
#[must_use]
pub fn hz(pitch: f64, concert: f64) -> f64 {
    concert * ((pitch - A4) / 12.0).exp2()
}

/// ⛔ **The tuning a voice plays in**: each of the 128 MIDI notes' pitch position, and A4's
/// frequency.
#[derive(Clone, Debug, PartialEq)]
pub struct Tuning {
    /// Each note's pitch position, in equal-tempered semitones.
    pitches: [f64; 128],
    /// A4's frequency, in hertz.
    concert: f64,
}

impl Default for Tuning {
    fn default() -> Self {
        Self::equal(440.0)
    }
}

impl Tuning {
    /// ⛔ Twelve-tone equal temperament at `concert` hertz for A4.
    #[must_use]
    pub fn equal(concert: f64) -> Self {
        let mut pitches = [0.0; 128];
        for (note, pitch) in pitches.iter_mut().enumerate() {
            *pitch = note as f64;
        }
        Self {
            pitches,
            concert: if concert.is_finite() && concert > 0.0 {
                concert
            } else {
                440.0
            },
        }
    }

    /// ⛔ **A tuning from each note's frequency in hertz** — what a Scala scale on a KBM map
    /// becomes. Answers `None` for a frequency that is not a positive finite number, so a bad
    /// file is refused whole.
    #[must_use]
    pub fn from_table(frequencies: &[f64; 128], concert: f64) -> Option<Self> {
        let concert = if concert.is_finite() && concert > 0.0 {
            concert
        } else {
            return None;
        };
        let mut pitches = [0.0; 128];
        for (pitch, frequency) in pitches.iter_mut().zip(frequencies) {
            if !frequency.is_finite() || *frequency <= 0.0 {
                return None;
            }
            *pitch = 12.0f64.mul_add((frequency / concert).log2(), A4);
        }
        Some(Self { pitches, concert })
    }

    /// A4's frequency.
    #[must_use]
    pub const fn concert(&self) -> f64 {
        self.concert
    }

    /// ⛔ **Where a (fractional) note sits**, between its two neighbours' positions.
    #[must_use]
    pub fn pitch_of(&self, note: f64) -> f64 {
        if !note.is_finite() {
            return A4;
        }
        let clamped = note.clamp(0.0, 127.0);
        let low = clamped.floor();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let at = low as usize;
        let next = (at + 1).min(127);
        let fraction = clamped - low;
        let pitch = (self.pitches[next] - self.pitches[at]).mul_add(fraction, self.pitches[at]);
        // ⚠ Past either end of the keyboard, equal steps beyond it.
        pitch + (note - clamped)
    }

    /// The frequency of a pitch position in this tuning's concert pitch.
    #[must_use]
    pub fn hz(&self, pitch: f64) -> f64 {
        hz(pitch, self.concert)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a4_is_440_and_an_octave_doubles() {
        let tuning = Tuning::default();
        assert!((tuning.hz(tuning.pitch_of(69.0)) - 440.0).abs() < 1e-9);
        assert!((tuning.hz(tuning.pitch_of(81.0)) - 880.0).abs() < 1e-9);
        assert!((tuning.hz(tuning.pitch_of(60.0)) - 261.625_565_300_6).abs() < 1e-6);
    }

    #[test]
    fn a_table_tuning_lands_on_its_own_frequencies() {
        let mut frequencies = [0.0; 128];
        for (note, frequency) in frequencies.iter_mut().enumerate() {
            // Seven equal steps an octave, A4 kept.
            *frequency = 440.0 * ((note as f64 - 69.0) / 7.0).exp2();
        }
        let tuning = Tuning::from_table(&frequencies, 440.0).expect("a sound table");
        for note in [0_usize, 30, 69, 76, 127] {
            let got = tuning.hz(tuning.pitch_of(note as f64));
            assert!((got / frequencies[note] - 1.0).abs() < 1e-12, "{note}");
        }
        frequencies[3] = f64::NAN;
        assert!(Tuning::from_table(&frequencies, 440.0).is_none());
    }
}
