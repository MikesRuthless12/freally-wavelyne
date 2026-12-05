//! Keys and scales (PRD FR-041): which notes Tune pulls a voice to.

/// A scale's notes as pitch classes from its tonic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scale {
    #[default]
    /// The major scale.
    Major,
    /// The natural minor.
    Minor,
    /// Every semitone.
    Chromatic,
}

impl Scale {
    /// Major or (natural) minor.
    pub fn of(minor: bool) -> Self {
        if minor {
            Self::Minor
        } else {
            Self::Major
        }
    }

    /// The scale's steps from its tonic.
    pub fn steps(self) -> &'static [i32] {
        match self {
            Self::Major => &[0, 2, 4, 5, 7, 9, 11],
            Self::Minor => &[0, 2, 3, 5, 7, 8, 10],
            Self::Chromatic => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
        }
    }
}

/// A key: a tonic (pitch class, 0 = C) and a scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Key {
    /// The tonic's pitch class, 0 (C) to 11 (B).
    pub tonic: u8,
    /// The scale built on it.
    pub scale: Scale,
}

/// Chromatic: every semitone is a target.
pub const CHROMATIC: Key = Key {
    tonic: 0,
    scale: Scale::Chromatic,
};

impl Key {
    /// Whether MIDI note `note` is in this key.
    pub fn contains(&self, note: i32) -> bool {
        let pc = (note - i32::from(self.tonic)).rem_euclid(12);
        self.scale.steps().contains(&pc)
    }

    /// The major key with this key's notes, by its tonic (A minor → C).
    pub fn relative_major(&self) -> u8 {
        match self.scale {
            Scale::Minor => (self.tonic + 3) % 12,
            _ => self.tonic,
        }
    }

    /// Whether two keys pull a voice to the same notes (a relative major and
    /// minor do).
    pub fn same_notes(&self, other: &Key) -> bool {
        self.relative_major() == other.relative_major()
    }

    /// The key's place among the twenty-four, `tonic * 2 + minor` — the order
    /// `freally_extract::chroma::key_fits` scores them in.
    pub fn index(&self) -> usize {
        usize::from(self.tonic % 12) * 2 + usize::from(self.scale == Scale::Minor)
    }

    /// The key at [`Key::index`] `i` (taken modulo 24).
    pub fn from_index(i: usize) -> Self {
        let i = i % 24;
        Self {
            tonic: (i / 2) as u8,
            scale: Scale::of(i % 2 == 1),
        }
    }

    /// The key's note nearest `midi` (fractional), ties going up.
    pub fn nearest(&self, midi: f32) -> i32 {
        let base = midi.floor() as i32;
        (base - 6..=base + 7)
            .filter(|&n| self.contains(n))
            .min_by(|&a, &b| {
                let (da, db) = ((midi - a as f32).abs(), (midi - b as f32).abs());
                da.total_cmp(&db).then(b.cmp(&a))
            })
            .unwrap_or(base)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_note_is_in_the_key() {
        let c_major = Key {
            tonic: 0,
            scale: Scale::Major,
        };
        assert_eq!(c_major.nearest(60.9), 60, "C# is not in C major: C…");
        assert_eq!(c_major.nearest(61.2), 62, "…or D");
        assert_eq!(c_major.nearest(61.6), 62);
        assert_eq!(c_major.nearest(66.0), 67, "F# ties F and G: up");
        let a_minor = Key {
            tonic: 9,
            scale: Scale::Minor,
        };
        assert_eq!(a_minor.nearest(67.8), 67, "G# is not in A minor: G");
        assert_eq!(a_minor.nearest(68.4), 69, "…or A");
        assert_eq!(CHROMATIC.nearest(68.4), 68);
        assert!(a_minor.contains(57) && !a_minor.contains(56));
    }

    #[test]
    fn a_relative_major_and_minor_are_the_same_notes() {
        let a_minor = Key {
            tonic: 9,
            scale: Scale::Minor,
        };
        assert_eq!(a_minor.relative_major(), 0);
        assert!(a_minor.same_notes(&Key::default()));
        assert!(!a_minor.same_notes(&Key {
            tonic: 9,
            scale: Scale::Major
        }));
        for i in 0..24 {
            assert_eq!(Key::from_index(i).index(), i);
        }
        assert_eq!(a_minor.index(), 19);
    }
}
