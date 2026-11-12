//! ⛔ **Every modulation source, by a stable id** — what a matrix slot stores.
//!
//! ⛔ An id is in a saved patch, so it never changes. Each family has a reserved range; a builder
//! adds a source inside its family's range and teaches [`SourceId::is_known`] about it.
//!
//! | ids | family | built by |
//! |---|---|---|
//! | 0 | none | — |
//! | 1–4 | envelopes 1–4 | 1 here; 2–4 TASK-669 |
//! | 8–17 | LFOs 1–10 | 1 here; 2–10 TASK-669 |
//! | 24–31 | macros 1–8 | here |
//! | 32–47 | the note and the player | here (32–42); the rest TASK-669 |
//! | 48–63 | the multi-segment envelope, random, sample-and-hold, chaos, math | TASK-669 |
//! | 64–79 | audio-rate: oscillators and filters as sources | TASK-669 |
//! | 80–95 | the arpeggiator and the clips' lanes | TASK-670 |
//! | 96–127 | layers, MPE extras, anything later | TASK-672 and after |

/// A source's id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceId(pub u16);

impl SourceId {
    /// Nothing.
    pub const NONE: Self = Self(0);
    /// Envelope 1 — the amp's.
    pub const ENV1: Self = Self(1);
    /// LFO 1.
    pub const LFO1: Self = Self(8);
    /// Macro 1; macro `n` is `MACRO1 + n − 1`.
    pub const MACRO1: Self = Self(24);
    /// The note's velocity, `0 ..= 1`.
    pub const VELOCITY: Self = Self(32);
    /// The note, `0 ..= 1` across the keyboard (C−1 to G9).
    pub const NOTE: Self = Self(33);
    /// The mod wheel.
    pub const MOD_WHEEL: Self = Self(34);
    /// Channel pressure.
    pub const AFTERTOUCH: Self = Self(35);
    /// The pitch wheel, `-1 ..= 1` across its range.
    pub const PITCH_WHEEL: Self = Self(36);
    /// MPE's Y for the voice's note, `-1 ..= 1`.
    pub const MPE_TIMBRE: Self = Self(37);
    /// MPE's Z for the voice's note.
    pub const MPE_PRESSURE: Self = Self(38);
    /// MPE's X for the voice's note, `-1 ..= 1` across ±48 semitones.
    pub const MPE_BEND: Self = Self(39);
    /// A random value drawn at each note, `-1 ..= 1`, seeded.
    pub const NOTE_RANDOM: Self = Self(40);
    /// `+1` and `-1` on alternate notes.
    pub const ALTERNATE: Self = Self(41);
    /// Always one — for a fixed offset.
    pub const CONSTANT: Self = Self(42);

    /// ⛔ **Whether this build has the source.** A slot naming anything else is refused.
    #[must_use]
    pub const fn is_known(self) -> bool {
        matches!(self.0, 0 | 1 | 8 | 24..=31 | 32..=42)
    }

    /// ⛔ Whether its value is one per voice (`true`) or one for the whole synth.
    #[must_use]
    pub const fn per_voice(self) -> bool {
        !matches!(
            self.0,
            0 | 24..=31 | 34 | 35 | 36 | 42
        )
    }

    /// ⛔ Whether it swings both ways (`-1 ..= 1`) rather than `0 ..= 1`.
    #[must_use]
    pub const fn bipolar(self) -> bool {
        matches!(self.0, 8 | 36 | 37 | 39 | 40 | 41)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_sources_are_known_and_the_reserved_ones_are_not() {
        for id in [1, 8, 24, 31, 32, 42] {
            assert!(SourceId(id).is_known(), "{id}");
        }
        for id in [2, 9, 48, 64, 80, 96, 999] {
            assert!(!SourceId(id).is_known(), "{id}");
        }
        assert!(SourceId::ENV1.per_voice());
        assert!(!SourceId::MACRO1.per_voice());
        assert!(SourceId::LFO1.bipolar());
        assert!(!SourceId::VELOCITY.bipolar());
    }
}
