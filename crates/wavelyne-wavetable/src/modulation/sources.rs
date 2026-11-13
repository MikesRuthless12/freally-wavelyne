//! ⛔ **Every modulation source, by a stable id** — what a matrix slot stores.
//!
//! ⛔ An id is in a saved patch, so it never changes. Each family has a reserved range; a builder
//! adds a source inside its family's range and teaches [`SourceId::is_known`] about it.
//!
//! | ids | family | built by |
//! |---|---|---|
//! | 0 | none | — |
//! | 1–4 | envelopes 1–4 | 1 the core; 2–4 TASK-669 |
//! | 8–17 | LFOs 1–10 | 1 the core; 2–10 TASK-669 |
//! | 24–31 | macros 1–8 | the core |
//! | 32–47 | the note and the player | the core (32–42); TASK-669 (43–47: release velocity, gate, the voice table's index and two values) |
//! | 48–63 | the multi-segment envelopes (48–51), random (52–55), math (56–59), trackers (60–63) | TASK-669 |
//! | 64–79 | the voice's own signals followed (64–70: oscillators 1–3, sub, noise, filters 1–2); the keyboard (71–74: voices sounding, lowest, highest and latest key) | TASK-669 |
//! | 80–95 | the arpeggiator and the clips' lanes | TASK-670 |
//! | 96–127 | layers, MPE extras, anything later | TASK-672 and after |
//! | 128–137 | the LFOs' second axis (a path's X; every other shape a quarter cycle on) | TASK-669 |

/// A source's id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceId(pub u16);

impl SourceId {
    /// Nothing.
    pub const NONE: Self = Self(0);
    /// Envelope 1 — the amp's; envelope `n` is `ENV1 + n − 1`.
    pub const ENV1: Self = Self(1);
    /// Envelope 4.
    pub const ENV4: Self = Self(4);
    /// LFO 1; LFO `n` is `LFO1 + n − 1`.
    pub const LFO1: Self = Self(8);
    /// LFO 10.
    pub const LFO10: Self = Self(17);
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
    /// How fast the key came up, `0 ..= 1` (0 while it is held).
    pub const RELEASE_VELOCITY: Self = Self(43);
    /// One while the key is held, zero after.
    pub const GATE: Self = Self(44);
    /// ⛔ Where the voice sits in the voice table, `0 ..= 1` (the notes struck, counted round
    /// the table's length).
    pub const VOICE_INDEX: Self = Self(45);
    /// The voice table's first value at the voice's index, `-1 ..= 1`.
    pub const VOICE_VALUE1: Self = Self(46);
    /// Its second.
    pub const VOICE_VALUE2: Self = Self(47);
    /// Multi-segment envelope 1; `n` is `MSEG1 + n − 1`.
    pub const MSEG1: Self = Self(48);
    /// Random source 1; `n` is `RANDOM1 + n − 1`.
    pub const RANDOM1: Self = Self(52);
    /// Math unit 1; `n` is `MATH1 + n − 1`.
    pub const MATH1: Self = Self(56);
    /// Tracker 1 (a source through a drawn curve); `n` is `TRACKER1 + n − 1`.
    pub const TRACKER1: Self = Self(60);
    /// Oscillator 1's own signal, followed (`0 ..= 1`); the seven signals run 64–70 in the
    /// voice's tap order: oscillators 1–3, the sub, the noise, filters 1–2.
    pub const FOLLOW_OSC1: Self = Self(64);
    /// Filter 2's output, followed.
    pub const FOLLOW_FILTER2: Self = Self(70);
    /// How many voices are sounding, `0 ..= 1` of the 32.
    pub const VOICE_COUNT: Self = Self(71);
    /// The lowest key held, `0 ..= 1` across the keyboard.
    pub const LOWEST_KEY: Self = Self(72);
    /// The highest key held.
    pub const HIGHEST_KEY: Self = Self(73);
    /// The key struck last.
    pub const LATEST_KEY: Self = Self(74);
    /// LFO 1's second axis; LFO `n`'s is `LFO1_X + n − 1`.
    pub const LFO1_X: Self = Self(128);
    /// LFO 10's second axis.
    pub const LFO10_X: Self = Self(137);

    /// ⛔ **Whether this build has the source.** A slot naming anything else is refused.
    #[must_use]
    pub const fn is_known(self) -> bool {
        matches!(self.0, 0..=4 | 8..=17 | 24..=74 | 128..=137)
    }

    /// ⛔ Whether its value is one per voice (`true`) or one for the whole synth.
    #[must_use]
    pub const fn per_voice(self) -> bool {
        !matches!(self.0, 0 | 24..=31 | 34 | 35 | 36 | 42 | 71..=74)
    }

    /// ⛔ Whether it swings both ways (`-1 ..= 1`) rather than `0 ..= 1`.
    #[must_use]
    pub const fn bipolar(self) -> bool {
        matches!(
            self.0,
            8..=17 | 36 | 37 | 39 | 40 | 41 | 46 | 47 | 48..=63 | 128..=137
        )
    }

    /// The number of a source within its family (envelope 3 → 2), or `None` outside `family`.
    #[must_use]
    pub const fn within(self, first: Self, count: u16) -> Option<usize> {
        if self.0 >= first.0 && self.0 < first.0 + count {
            Some((self.0 - first.0) as usize)
        } else {
            None
        }
    }
}

/// ⛔ **The sources a selector offers** (a random unit's sample-and-hold input, a math unit's
/// two inputs, a tracker's input), named — `params::modulation`'s selectors take
/// [`SOURCE_NAMES`] and read the id at the same place here. ⚠ Append only: a selector's index is
/// saved. Choice labels are our own plain English (clean-room checked, not translated).
pub const SOURCE_NAMES: &[&str] = &[
    "None",
    "Envelope 1",
    "Envelope 2",
    "Envelope 3",
    "Envelope 4",
    "LFO 1",
    "LFO 2",
    "LFO 3",
    "LFO 4",
    "LFO 5",
    "LFO 6",
    "LFO 7",
    "LFO 8",
    "LFO 9",
    "LFO 10",
    "Macro 1",
    "Macro 2",
    "Macro 3",
    "Macro 4",
    "Macro 5",
    "Macro 6",
    "Macro 7",
    "Macro 8",
    "Velocity",
    "Note",
    "Mod Wheel",
    "Aftertouch",
    "Pitch Wheel",
    "MPE Timbre",
    "MPE Pressure",
    "MPE Bend",
    "Note Random",
    "Alternate",
    "Constant",
    "Release Velocity",
    "Gate",
    "Voice Index",
    "Voice Value 1",
    "Voice Value 2",
    "Multi-Segment 1",
    "Multi-Segment 2",
    "Multi-Segment 3",
    "Multi-Segment 4",
    "Random 1",
    "Random 2",
    "Random 3",
    "Random 4",
    "Math 1",
    "Math 2",
    "Math 3",
    "Math 4",
    "Tracker 1",
    "Tracker 2",
    "Tracker 3",
    "Tracker 4",
    "Osc 1 Follower",
    "Osc 2 Follower",
    "Osc 3 Follower",
    "Sub Follower",
    "Noise Follower",
    "Filter 1 Follower",
    "Filter 2 Follower",
    "Voice Count",
    "Lowest Key",
    "Highest Key",
    "Latest Key",
    "LFO 1 X",
    "LFO 2 X",
    "LFO 3 X",
    "LFO 4 X",
    "LFO 5 X",
    "LFO 6 X",
    "LFO 7 X",
    "LFO 8 X",
    "LFO 9 X",
    "LFO 10 X",
];

/// The id behind each of [`SOURCE_NAMES`], at the same place.
pub const SOURCE_IDS: [SourceId; 76] = {
    let mut out = [SourceId::NONE; 76];
    // Envelopes 1–4, LFOs 1–10, macros 1–8: three runs of consecutive ids.
    let mut at = 1;
    while at <= 4 {
        out[at] = SourceId(at as u16);
        at += 1;
    }
    while at <= 14 {
        out[at] = SourceId(8 + (at - 5) as u16);
        at += 1;
    }
    while at <= 22 {
        out[at] = SourceId(24 + (at - 15) as u16);
        at += 1;
    }
    // The note and the player, then the families after it: ids 32–74 in order.
    while at <= 65 {
        out[at] = SourceId(32 + (at - 23) as u16);
        at += 1;
    }
    while at < 76 {
        out[at] = SourceId(128 + (at - 66) as u16);
        at += 1;
    }
    out
};

/// ⛔ The source a selector's value names (past the end, or not a number, is none).
#[must_use]
pub fn source_at(value: f64) -> SourceId {
    if !value.is_finite() || value < 0.0 {
        return SourceId::NONE;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let index = value.round() as usize;
    SOURCE_IDS.get(index).copied().unwrap_or(SourceId::NONE)
}

/// The selector's index of `source`, if it offers it.
#[must_use]
pub fn choice_of(source: SourceId) -> Option<usize> {
    SOURCE_IDS.iter().position(|id| *id == source)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_sources_are_known_and_the_reserved_ones_are_not() {
        for id in [
            1, 2, 4, 8, 9, 17, 24, 31, 32, 42, 43, 47, 48, 63, 64, 74, 128, 137,
        ] {
            assert!(SourceId(id).is_known(), "{id}");
        }
        for id in [5, 7, 18, 23, 75, 79, 80, 96, 127, 138, 999] {
            assert!(!SourceId(id).is_known(), "{id}");
        }
        assert!(SourceId::ENV1.per_voice());
        assert!(!SourceId::MACRO1.per_voice());
        assert!(!SourceId::VOICE_COUNT.per_voice());
        assert!(SourceId::LFO1.bipolar());
        assert!(SourceId::LFO10_X.bipolar());
        assert!(!SourceId::VELOCITY.bipolar());
        assert!(!SourceId::FOLLOW_OSC1.bipolar());
        assert_eq!(SourceId(3).within(SourceId::ENV1, 4), Some(2));
        assert_eq!(SourceId(8).within(SourceId::ENV1, 4), None);
    }

    #[test]
    fn every_name_a_selector_offers_is_a_known_source_once() {
        assert_eq!(SOURCE_NAMES.len(), SOURCE_IDS.len());
        let mut seen = std::collections::HashSet::new();
        for (name, id) in SOURCE_NAMES.iter().zip(SOURCE_IDS) {
            assert!(id.is_known(), "{name}");
            assert!(seen.insert(id), "{name} twice");
        }
        // Spot checks that each run landed where its name says.
        let named = |name: &str| SOURCE_IDS[SOURCE_NAMES.iter().position(|n| *n == name).unwrap()];
        assert_eq!(named("None"), SourceId::NONE);
        assert_eq!(named("Envelope 4"), SourceId::ENV4);
        assert_eq!(named("LFO 1"), SourceId::LFO1);
        assert_eq!(named("LFO 10"), SourceId::LFO10);
        assert_eq!(named("Macro 8"), SourceId(31));
        assert_eq!(named("Velocity"), SourceId::VELOCITY);
        assert_eq!(named("Constant"), SourceId::CONSTANT);
        assert_eq!(named("Voice Value 2"), SourceId::VOICE_VALUE2);
        assert_eq!(named("Multi-Segment 1"), SourceId::MSEG1);
        assert_eq!(named("Tracker 1"), SourceId::TRACKER1);
        assert_eq!(named("Filter 2 Follower"), SourceId::FOLLOW_FILTER2);
        assert_eq!(named("Latest Key"), SourceId::LATEST_KEY);
        assert_eq!(named("LFO 1 X"), SourceId::LFO1_X);
        assert_eq!(named("LFO 10 X"), SourceId::LFO10_X);
        // Every known source but none is offered.
        let offered = (1..200).filter(|id| SourceId(*id).is_known()).count();
        assert_eq!(offered, SOURCE_IDS.len() - 1);
        assert_eq!(source_at(4.0), SourceId::ENV4);
        assert_eq!(source_at(f64::NAN), SourceId::NONE);
        assert_eq!(source_at(1e9), SourceId::NONE);
        assert_eq!(choice_of(SourceId::LFO1), Some(5));
    }
}
