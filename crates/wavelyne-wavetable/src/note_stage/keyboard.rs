//! ⛔ **The keyboard: a transpose, a key and a scale, and what was sounded for every key**
//! (TASK-672's keyboard section, played by TASK-670's stage).
//!
//! - [`SCALES`] — the piano roll's scales (`wavelyne_project::ScaleKind`, in its order), so a
//!   pattern snapped here and a part highlighted there agree on what Dorian is.
//! - [`snap`] — the nearest note of a scale, ties upward.
//! - [`NoteMap`] — per played key, the note it became, so its Off and its per-note expression
//!   reach exactly that note whatever the controls did in between (a key held while the transpose
//!   moved still lets go of the note it started).
//! - [`Holders`] — per sounding note, how many things hold it down, so an Off goes out only when
//!   the last of them lets go: the engine lets every voice of a pitch up on one Off.

/// ⛔ **Each scale's notes above its root**, in [`crate::params::tuning::SCALES`]' order (the
/// piano roll's). The last, Chromatic, moves nothing.
pub const SCALES: [&[u8]; 13] = [
    &[0, 2, 4, 5, 7, 9, 11],
    &[0, 2, 3, 5, 7, 8, 10],
    &[0, 2, 3, 5, 7, 8, 11],
    &[0, 2, 3, 5, 7, 9, 11],
    &[0, 2, 3, 5, 7, 9, 10],
    &[0, 1, 3, 5, 7, 8, 10],
    &[0, 2, 4, 6, 7, 9, 11],
    &[0, 2, 4, 5, 7, 9, 10],
    &[0, 1, 3, 5, 6, 8, 10],
    &[0, 2, 4, 7, 9],
    &[0, 3, 5, 7, 10],
    &[0, 3, 5, 6, 7, 10],
    &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
];

/// The index of Chromatic in [`SCALES`]: nothing snaps.
pub const CHROMATIC: usize = 12;

/// ⛔ Whether `note` belongs to the scale (`root` 0–11, `scale` an index of [`SCALES`]) — what a
/// piano roll folds down to.
#[must_use]
pub fn in_scale(note: u8, root: usize, scale: usize) -> bool {
    let degrees = SCALES.get(scale).copied().unwrap_or(SCALES[CHROMATIC]);
    let relative = (usize::from(note % 12) + 12 - root % 12) % 12;
    degrees
        .iter()
        .any(|degree| usize::from(*degree) == relative)
}

/// ⛔ **The nearest note of the scale to `note`**, ties upward (a tritone from the root sits
/// exactly between two degrees in several scales, and a tie broken by a loop's direction would
/// move the same note two ways). Kept on the keyboard.
#[must_use]
pub fn snap(note: u8, root: usize, scale: usize) -> u8 {
    let note = note.min(127);
    if scale >= CHROMATIC || in_scale(note, root, scale) {
        return note;
    }
    for distance in 1..=6_i16 {
        for moved in [i16::from(note) + distance, i16::from(note) - distance] {
            if let Ok(moved) = u8::try_from(moved) {
                if moved <= 127 && in_scale(moved, root, scale) {
                    return moved;
                }
            }
        }
    }
    note
}

/// ⛔ **Per played key, the note it became.**
#[derive(Clone, Copy, Debug)]
pub struct NoteMap {
    /// Per key, the note it sounds, or `u8::MAX` when it is not down.
    to: [u8; 128],
    /// Per key, how many Ons have not had their Off.
    strikes: [u8; 128],
}

impl Default for NoteMap {
    fn default() -> Self {
        Self {
            to: [u8::MAX; 128],
            strikes: [0; 128],
        }
    }
}

impl NoteMap {
    /// ⛔ Key `key` went down and sounds `note`.
    pub fn press(&mut self, key: u8, note: u8) {
        let at = usize::from(key & 0x7F);
        self.to[at] = note;
        self.strikes[at] = self.strikes[at].saturating_add(1);
    }

    /// ⛔ The note key `key` sounds, while it is down.
    #[must_use]
    pub fn of(&self, key: u8) -> Option<u8> {
        let to = self.to[usize::from(key & 0x7F)];
        (to != u8::MAX).then_some(to)
    }

    /// ⛔ Key `key` came up: the note it sounded, or `None` for a key this stage never saw go
    /// down. ⚠ The mapping is kept until its last strike's Off.
    pub fn release(&mut self, key: u8) -> Option<u8> {
        let at = usize::from(key & 0x7F);
        let to = self.of(key)?;
        self.strikes[at] = self.strikes[at].saturating_sub(1);
        if self.strikes[at] == 0 {
            self.to[at] = u8::MAX;
        }
        Some(to)
    }

    /// Every key up.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// ⛔ **Per sounding note, how many things hold it down.**
#[derive(Clone, Copy, Debug)]
pub struct Holders {
    /// Per note.
    count: [u16; 128],
}

impl Default for Holders {
    fn default() -> Self {
        Self { count: [0; 128] }
    }
}

impl Holders {
    /// Something struck `note`.
    pub fn hold(&mut self, note: u8) {
        let at = usize::from(note & 0x7F);
        self.count[at] = self.count[at].saturating_add(1);
    }

    /// ⛔ Something let `note` up: whether its Off goes out (nothing else still holds it). ⚠ An
    /// Off for a note nobody holds goes out: a stray Off costs nothing, and swallowing one that
    /// belonged to a note struck before this stage existed would strand it.
    pub fn let_up(&mut self, note: u8) -> bool {
        let at = usize::from(note & 0x7F);
        if self.count[at] > 1 {
            self.count[at] -= 1;
            false
        } else {
            self.count[at] = 0;
            true
        }
    }

    /// Whether anything is held.
    #[must_use]
    pub fn any(&self) -> bool {
        self.count.iter().any(|count| *count > 0)
    }

    /// Nothing held.
    pub fn clear(&mut self) {
        self.count = [0; 128];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scales_are_the_piano_rolls_and_a_note_snaps_to_the_nearest_ties_upward() {
        // ⛔ The piano roll's thirteen, in its order (`wavelyne_project::ScaleKind::intervals`).
        assert_eq!(SCALES.len(), crate::params::tuning::SCALES.len());
        assert_eq!(SCALES[6], &[0, 2, 4, 6, 7, 9, 11], "Lydian");
        assert_eq!(SCALES[11], &[0, 3, 5, 6, 7, 10], "Blues");
        for degrees in SCALES {
            assert_eq!(degrees[0], 0);
            assert!(degrees.windows(2).all(|pair| pair[0] < pair[1]));
        }
        // C major: C# → D (a tie, upward), F# → G, B stays, in D major C → C#.
        assert_eq!(snap(61, 0, 0), 62);
        assert_eq!(snap(66, 0, 0), 67);
        assert_eq!(snap(71, 0, 0), 71);
        assert_eq!(snap(60, 2, 0), 61);
        // A minor pentatonic: B → C, F → E (each the nearer).
        assert_eq!(snap(71, 9, 10), 72);
        assert_eq!(snap(65, 9, 10), 64);
        // Chromatic moves nothing; the keyboard's top stays on it.
        assert_eq!(snap(61, 0, CHROMATIC), 61);
        assert_eq!(snap(127, 0, 0), 127);
        assert_eq!(snap(126, 0, 9), 127);
        assert!(in_scale(64, 0, 0));
        assert!(!in_scale(63, 0, 0));
    }

    #[test]
    fn a_key_lets_go_of_the_note_it_started_and_a_shared_note_waits_for_its_last_holder() {
        let mut map = NoteMap::default();
        map.press(60, 72);
        map.press(60, 73); // struck again before its Off
        assert_eq!(map.release(60), Some(73));
        assert_eq!(map.release(60), Some(73));
        assert_eq!(map.release(60), None);
        let mut holders = Holders::default();
        holders.hold(64);
        holders.hold(64);
        assert!(!holders.let_up(64));
        assert!(holders.let_up(64));
        assert!(holders.let_up(64), "a stray Off goes out");
        assert!(!holders.any());
    }
}
