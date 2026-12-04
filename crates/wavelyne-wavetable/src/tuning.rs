//! ⛔ **From a note to a pitch — the one function** (TASK-672).
//!
//! ▶ Every pitch in the engine is a position in equal-tempered semitones (69 is A4), so octave,
//! semitone, coarse, bend, glide and modulation all add in one unit. [`Tuning::note_target`] is
//! the one place a played note becomes that position and [`Tuning::hz_of`] the one place a
//! position becomes hertz: equal temperament, or a Scala scale on a keyboard map
//! ([`scala`], read from the state blob's `TUNE` section and built into a table off the audio
//! thread by [`Tuning::from_table`]).
//!
//! ## Two ways a scale applies
//!
//! - **At the note** (the default): the played note sounds its scale pitch, and a pitch bend and
//!   a glide are equal-tempered on top, as on most microtonal synths — the bend wheel's semitone
//!   is a semitone whatever the scale.
//! - **After modulation** ([`Tuning::after_modulation`]): the voice works in note numbers, and
//!   the final position — bends, glides and modulation included — is read through the scale, so
//!   a semitone of bend is one step of the scale.
//!
//! ⚠ **The concert pitch** scales the whole table: a scale file's frequencies are kept against
//! A4 = 440 Hz and moved by the *Concert Pitch* control's ratio, so 432 Hz retunes a just scale as
//! it retunes equal temperament. [`hz`] turns a position into hertz.

pub mod scala;

/// Where A4 sits in the engine's pitch positions.
pub const A4: f64 = 69.0;

/// The concert pitch every table is kept against.
pub const STANDARD_CONCERT: f64 = 440.0;

/// ⛔ **A pitch position to hertz**, against `concert` (A4's frequency).
#[must_use]
pub fn hz(pitch: f64, concert: f64) -> f64 {
    concert * ((pitch - A4) / 12.0).exp2()
}

/// ⛔ **The tuning a voice plays in**: each of the 128 MIDI notes' pitch position, which of them
/// play, where A4 is, and whether the scale applies after modulation.
#[derive(Clone, Debug, PartialEq)]
pub struct Tuning {
    /// Each note's pitch position, in equal-tempered semitones against A4 = 440 Hz.
    pitches: [f64; 128],
    /// A4's frequency, in hertz.
    concert: f64,
    /// ⛔ Which notes start a voice: a keyboard map's `x` keys and the keys outside its range
    /// do not.
    plays: u128,
    /// ⛔ Whether positions are note numbers read through the scale at the end.
    after_modulation: bool,
}

impl Default for Tuning {
    fn default() -> Self {
        Self::equal(STANDARD_CONCERT)
    }
}

/// A usable concert pitch, or the standard one.
fn usable_concert(concert: f64) -> f64 {
    if concert.is_finite() && concert > 0.0 {
        concert
    } else {
        STANDARD_CONCERT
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
            concert: usable_concert(concert),
            plays: u128::MAX,
            after_modulation: false,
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
        Some(Self {
            pitches,
            concert,
            plays: u128::MAX,
            after_modulation: false,
        })
    }

    /// ⛔⛔ **A Scala scale on a keyboard map**, kept against A4 = 440 Hz. Off the audio thread.
    ///
    /// # Errors
    ///
    /// The map's or the table's refusal ([`scala::frequencies`]).
    pub fn from_scale(
        scale: &scala::Scale,
        map: &scala::KeyboardMap,
    ) -> Result<Self, scala::ScalaError> {
        let (frequencies, plays) = scala::frequencies(scale, map)?;
        let mut tuning = Self::from_table(&frequencies, STANDARD_CONCERT)
            .ok_or(scala::ScalaError::Unplayable)?;
        tuning.plays = plays;
        Ok(tuning)
    }

    /// ⛔ **This tuning as the controls ask**: at `concert` hertz for A4 (the table moved by its
    /// ratio to 440), applied at the note or after modulation.
    #[must_use]
    pub fn applied(&self, concert: f64, after_modulation: bool) -> Self {
        Self {
            pitches: self.pitches,
            concert: usable_concert(concert) * self.concert / STANDARD_CONCERT,
            plays: self.plays,
            after_modulation,
        }
    }

    /// A4's frequency.
    #[must_use]
    pub const fn concert(&self) -> f64 {
        self.concert
    }

    /// Whether the scale is read after modulation.
    #[must_use]
    pub const fn after_modulation(&self) -> bool {
        self.after_modulation
    }

    /// ⛔ Whether `note` starts a voice (a keyboard map's unmapped keys do not).
    #[must_use]
    pub const fn plays(&self, note: u8) -> bool {
        note < 128 && self.plays & (1_u128 << note) != 0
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

    /// ⛔ **Where a struck note's glide aims**: its scale position, or — after modulation — the
    /// note number itself, read through the scale at the end ([`Self::hz_of`]).
    #[must_use]
    pub fn note_target(&self, note: u8) -> f64 {
        if self.after_modulation {
            f64::from(note)
        } else {
            self.pitch_of(f64::from(note))
        }
    }

    /// ⛔ **A voice's final position in hertz** — read through the scale first when the scale
    /// applies after modulation. Once a tick, never per sample.
    #[must_use]
    pub fn hz_of(&self, position: f64) -> f64 {
        if self.after_modulation {
            hz(self.pitch_of(position), self.concert)
        } else {
            hz(position, self.concert)
        }
    }

    /// ⛔ **`steps` steps of the scale above `note`**, as a distance in positions — an
    /// oscillator's semitone control read in the scale's own steps. In equal temperament, and
    /// after modulation (where positions are note numbers), a step is a semitone.
    #[must_use]
    pub fn steps(&self, note: u8, steps: f64) -> f64 {
        if self.after_modulation {
            return steps;
        }
        let from = f64::from(note);
        self.pitch_of(from + steps) - self.pitch_of(from)
    }

    /// The frequency of a pitch position in this tuning's concert pitch.
    #[must_use]
    pub fn hz(&self, pitch: f64) -> f64 {
        hz(pitch, self.concert)
    }
}

#[cfg(test)]
mod tests {
    use super::scala::{KeyboardMap, Scale};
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

    /// Cents between two frequencies.
    fn cents(a: f64, b: f64) -> f64 {
        1_200.0 * (a / b).log2()
    }

    #[test]
    fn a_scala_scale_plays_within_a_tenth_of_a_cent_at_any_concert_pitch() {
        // ⛔ TASK-672's Verify at the table: nineteen equal steps to the octave on the standard
        // map, every key within a tenth of a cent of its closed form — at 440 and at 432.
        let text = (1..=19).fold("19-EDO\n19\n".to_owned(), |text, n| {
            text + &format!("{:.6}\n", 1_200.0 * f64::from(n) / 19.0)
        });
        let scale = Scale::parse(&text).expect("a scale");
        let file = Tuning::from_scale(&scale, &KeyboardMap::default()).expect("a tuning");
        for concert in [440.0, 432.0] {
            let tuning = file.applied(concert, false);
            for key in 0..=127_u8 {
                let expected =
                    scala::MIDDLE_C_HZ * concert / 440.0 * ((f64::from(key) - 60.0) / 19.0).exp2();
                let got = tuning.hz_of(tuning.note_target(key));
                assert!(cents(got, expected).abs() < 0.1, "{key} at {concert}");
            }
        }
    }

    #[test]
    fn after_modulation_a_semitone_is_a_step_of_the_scale() {
        let scale = Scale::equal(5, 1_200.0);
        let file = Tuning::from_scale(&scale, &KeyboardMap::default()).expect("a tuning");
        let at_note = file.applied(440.0, false);
        let after = file.applied(440.0, true);
        // The same note sounds the same either way.
        let c = at_note.hz_of(at_note.note_target(60));
        assert!(cents(after.hz_of(after.note_target(60)), c).abs() < 1e-9);
        // One semitone of bend: equal-tempered at the note, a fifth of an octave after.
        let bent_at_note = at_note.hz_of(at_note.note_target(60) + 1.0);
        let bent_after = after.hz_of(after.note_target(60) + 1.0);
        assert!((cents(bent_at_note, c) - 100.0).abs() < 1e-9);
        assert!((cents(bent_after, c) - 240.0).abs() < 1e-9);
        // Steps: two steps of a five-step scale are 480 cents at the note.
        assert!((at_note.steps(60, 2.0) * 100.0 - 480.0).abs() < 1e-9);
        assert_eq!(after.steps(60, 2.0), 2.0);
        assert_eq!(Tuning::default().steps(60, 7.0), 7.0);
    }

    #[test]
    fn an_unmapped_key_does_not_play() {
        let map = KeyboardMap::parse(
            "12\n0\n127\n60\n69\n440.0\n12\n0\nx\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n",
        )
        .expect("a map");
        let tuning = Tuning::from_scale(&Scale::default(), &map).expect("a tuning");
        assert!(tuning.plays(60));
        assert!(!tuning.plays(61));
        assert!(!tuning.plays(73));
        assert!(Tuning::default().plays(61));
        assert!(!Tuning::default().plays(200));
    }
}
