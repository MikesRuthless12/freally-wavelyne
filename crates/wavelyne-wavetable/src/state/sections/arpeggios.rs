//! `ARPS` — the arpeggiator's bank of twelve step patterns (TASK-670).
//!
//! ▶ A pattern is seven **lanes**, each its own length (one to [`MAX_STEPS`] steps), so they run
//! against each other polymetrically: a three-step velocity lane over a sixteen-step rhythm.
//!
//! | lane | a step's value |
//! |---|---|
//! | [`Lane::Trigger`] | `0` a rest, `1` a note, `2` a tie (the note before holds through this step) |
//! | [`Lane::Velocity`] | `1 ..= 127` |
//! | [`Lane::Chance`] | `0 ..= 100` percent |
//! | [`Lane::Octave`] | `-4 ..= 4` octaves |
//! | [`Lane::Transpose`] | `-24 ..= 24` semitones |
//! | [`Lane::Length`] | `10 ..= 400` percent of the gate |
//! | [`Lane::Key`] | `0` (the mode's order) or `1 ..= 32`: that held key, low to high (the *Steps* mode) |
//!
//! ```text
//! patterns u8; per pattern: index u8, then per lane (seven): length u8, length × i16
//! ```
//!
//! Only patterns that differ from the plain one (a note every step at full velocity) are written.

use super::reader::Reader;
use super::SectionError;

/// How many patterns a bank holds.
pub const PATTERNS: usize = 12;

/// ⛔ The most steps a lane may have.
pub const MAX_STEPS: usize = 32;

/// How many lanes a pattern has.
pub const LANES: usize = 7;

/// ⛔ **A pattern's lanes.** ⚠ Order is the section's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    /// Rest, note or tie.
    Trigger,
    /// The step's velocity.
    Velocity,
    /// How likely the step is to sound.
    Chance,
    /// Octaves the step's note moves.
    Octave,
    /// Semitones the step's note moves.
    Transpose,
    /// The step's length, against the gate.
    Length,
    /// Which held key the step plays (the *Steps* mode).
    Key,
}

impl Lane {
    /// Every lane, in order.
    pub const ALL: [Self; LANES] = [
        Self::Trigger,
        Self::Velocity,
        Self::Chance,
        Self::Octave,
        Self::Transpose,
        Self::Length,
        Self::Key,
    ];

    /// ⛔ The values a step of this lane may hold.
    #[must_use]
    pub const fn range(self) -> (i16, i16) {
        match self {
            Self::Trigger => (0, 2),
            Self::Velocity => (1, 127),
            Self::Chance => (0, 100),
            Self::Octave => (-4, 4),
            Self::Transpose => (-24, 24),
            Self::Length => (10, 400),
            Self::Key => (0, 32),
        }
    }

    /// The plain value: a note, at full velocity, always, unmoved, the gate's length, the mode's
    /// order.
    #[must_use]
    pub const fn plain(self) -> i16 {
        match self {
            Self::Trigger => 1,
            Self::Velocity => 127,
            Self::Chance | Self::Length => 100,
            Self::Octave | Self::Transpose | Self::Key => 0,
        }
    }
}

/// A rest.
pub const REST: i16 = 0;
/// A note.
pub const NOTE: i16 = 1;
/// A tie: the note before holds through this step.
pub const TIE: i16 = 2;

/// ⛔ **One lane**: its own length and its steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Steps {
    /// How many steps, `1 ..= MAX_STEPS`.
    length: u8,
    /// The steps; past `length` unused (kept at the plain value).
    values: [i16; MAX_STEPS],
}

impl Steps {
    /// The plain lane of `lane`: one step at its plain value.
    #[must_use]
    pub const fn plain(lane: Lane) -> Self {
        Self {
            length: 1,
            values: [lane.plain(); MAX_STEPS],
        }
    }

    /// ⛔ A lane from its steps, checked: one to [`MAX_STEPS`] of them, each in `lane`'s range.
    #[must_use]
    pub fn new(lane: Lane, values: &[i16]) -> Option<Self> {
        let (low, high) = lane.range();
        if values.is_empty()
            || values.len() > MAX_STEPS
            || values.iter().any(|value| *value < low || *value > high)
        {
            return None;
        }
        let mut steps = Self::plain(lane);
        steps.values[..values.len()].copy_from_slice(values);
        steps.length = u8::try_from(values.len()).ok()?;
        Some(steps)
    }

    /// How many steps.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.length as usize
    }

    /// Never: a lane has at least one step.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.length == 0
    }

    /// ⛔ **Step `step` of an endless run** — the lane wrapping at its own length.
    #[must_use]
    pub const fn at(&self, step: u64) -> i16 {
        let length = if self.length == 0 {
            1
        } else {
            self.length as u64
        };
        self.values[(step % length) as usize]
    }

    /// The steps.
    #[must_use]
    pub fn values(&self) -> &[i16] {
        &self.values[..self.len()]
    }
}

/// ⛔ **One pattern**: its seven lanes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pattern {
    /// Each lane, in [`Lane::ALL`]'s order.
    lanes: [Steps; LANES],
}

impl Default for Pattern {
    fn default() -> Self {
        let mut lanes = [Steps::plain(Lane::Trigger); LANES];
        for (steps, lane) in lanes.iter_mut().zip(Lane::ALL) {
            *steps = Steps::plain(lane);
        }
        Self { lanes }
    }
}

impl Pattern {
    /// Lane `lane`.
    #[must_use]
    pub const fn lane(&self, lane: Lane) -> &Steps {
        &self.lanes[lane as usize]
    }

    /// ⛔ The same pattern with lane `lane` replaced.
    #[must_use]
    pub const fn with(mut self, lane: Lane, steps: Steps) -> Self {
        self.lanes[lane as usize] = steps;
        self
    }
}

/// ⛔ **The bank of twelve patterns.**
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Arpeggios {
    /// Each pattern.
    pub patterns: [Pattern; PATTERNS],
}

impl Arpeggios {
    /// Pattern `index` (`0 ..= 11`), or the plain one past the end.
    #[must_use]
    pub fn pattern(&self, index: usize) -> Pattern {
        self.patterns.get(index).copied().unwrap_or_default()
    }

    /// ⛔ Reads its payload whole, or refuses it.
    ///
    /// # Errors
    ///
    /// A pattern index past the bank or twice; a lane of no steps, past [`MAX_STEPS`], or with a
    /// value outside its range; a length past the end; bytes left over.
    pub fn decode(bytes: &[u8]) -> Result<Self, SectionError> {
        if bytes.is_empty() {
            return Ok(Self::default());
        }
        let mut read = Reader::new(bytes);
        let count = usize::from(read.u8()?);
        if count == 0 || count > PATTERNS {
            return Err(SectionError);
        }
        let mut bank = Self::default();
        let mut seen = [false; PATTERNS];
        let mut values = [0_i16; MAX_STEPS];
        for _ in 0..count {
            let index = usize::from(read.u8()?);
            if index >= PATTERNS || seen[index] {
                return Err(SectionError);
            }
            seen[index] = true;
            let mut pattern = Pattern::default();
            for lane in Lane::ALL {
                let length = usize::from(read.u8()?);
                if length == 0 || length > MAX_STEPS {
                    return Err(SectionError);
                }
                for value in &mut values[..length] {
                    *value = read.i16()?;
                }
                let steps = Steps::new(lane, &values[..length]).ok_or(SectionError)?;
                pattern = pattern.with(lane, steps);
            }
            bank.patterns[index] = pattern;
        }
        if !read.finished() {
            return Err(SectionError);
        }
        Ok(bank)
    }

    /// Its payload: only the patterns that are not plain; nothing when none is.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let changed: Vec<usize> = (0..PATTERNS)
            .filter(|index| self.patterns[*index] != Pattern::default())
            .collect();
        if changed.is_empty() {
            return Vec::new();
        }
        let mut out = vec![u8::try_from(changed.len()).unwrap_or(0)];
        for index in changed {
            out.push(u8::try_from(index).unwrap_or(0));
            for lane in Lane::ALL {
                let steps = self.patterns[index].lane(lane);
                out.push(steps.length);
                for value in steps.values() {
                    out.extend_from_slice(&value.to_le_bytes());
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Arpeggios {
        let mut bank = Arpeggios::default();
        bank.patterns[0] = Pattern::default()
            .with(
                Lane::Trigger,
                Steps::new(Lane::Trigger, &[NOTE, REST, NOTE, TIE]).expect("a rhythm"),
            )
            .with(
                Lane::Velocity,
                Steps::new(Lane::Velocity, &[127, 64, 96]).expect("accents"),
            );
        bank.patterns[11] = Pattern::default().with(
            Lane::Octave,
            Steps::new(Lane::Octave, &[0, 1, -1, 2, -4, 4]).expect("octaves"),
        );
        bank
    }

    #[test]
    fn a_bank_round_trips_and_every_truncation_is_refused() {
        let bank = sample();
        let bytes = bank.encode();
        assert_eq!(Arpeggios::decode(&bytes), Ok(bank));
        for cut in 1..bytes.len() {
            assert!(Arpeggios::decode(&bytes[..cut]).is_err(), "cut at {cut}");
        }
        let mut long = bytes.clone();
        long.push(0);
        assert!(Arpeggios::decode(&long).is_err());
        assert!(Arpeggios::default().encode().is_empty());
        assert_eq!(Arpeggios::decode(&[]), Ok(Arpeggios::default()));
        // A lane wraps at its own length.
        let lane = bank.patterns[0].lane(Lane::Velocity);
        assert_eq!([lane.at(0), lane.at(3), lane.at(5)], [127, 127, 96]);
    }

    #[test]
    fn a_hostile_bank_is_refused() {
        let good = sample().encode();
        // A pattern past the bank, a pattern twice, no patterns, too many.
        let mut past = good.clone();
        past[1] = 12;
        assert!(Arpeggios::decode(&past).is_err());
        let mut twice = good.clone();
        let second = good.len() - (1 + 7 + 2 * 6 + 2 * 6);
        twice[second] = 0;
        assert!(Arpeggios::decode(&twice).is_err());
        assert!(Arpeggios::decode(&[0]).is_err());
        assert!(Arpeggios::decode(&[13]).is_err());
        // A lane of no steps, of too many, a value out of its range.
        let mut empty = good.clone();
        empty[2] = 0;
        assert!(Arpeggios::decode(&empty).is_err());
        let mut many = good.clone();
        many[2] = 33;
        assert!(Arpeggios::decode(&many).is_err());
        let mut loud = good;
        loud[3] = 9; // a trigger of nine
        assert!(Arpeggios::decode(&loud).is_err());
        assert!(Steps::new(Lane::Velocity, &[0]).is_none());
        assert!(Steps::new(Lane::Key, &[]).is_none());
        assert!(Steps::new(Lane::Key, &[0; 33]).is_none());
    }
}
