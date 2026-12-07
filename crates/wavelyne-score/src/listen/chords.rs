//! Chords (FR-159): a strum's or a struck chord's onset chroma ([`super::chroma`]) and its bass
//! handed on as [`Detected::Chord`]: which notes' names sounded, each by its measured strength.
//!
//! ⛔⛔ **Never named** (2026-12-05, the owner's word): naming a chord by comparing a chroma with
//! stored chord templates is what Sunhouse's US 10,283,101 B2 claims (in force to 2035-09-25).
//! The templates and their naming went; a lesson checks the asked chord's notes one by one
//! (`follow::heard`), and the Listen dialog shows the notes heard. [`Quality`] stays for chords
//! *written* by name (TAB's `Bbm7`), never for what is heard.
//!
//! - **When it is handed on:** for [`ListenKind::Chords`](super::ListenKind::Chords) at every
//!   strum or strike; for [`ListenKind::Notes`](super::ListenKind::Notes) only where an onset
//!   holds more than one note at least [`CHORD_STRONG`](super::CHORD_STRONG) of the strongest
//!   (a single note keeps to [`Detected::Note`]). The onsets of one strum's strings, closer than
//!   [`STRUM_MS`](super::STRUM_MS), are one chord, at its first string.

use super::chroma::{Chroma, Strike};
use super::frames::{samples, Frames};
use super::onsets::Onset;
use super::{Detected, CHORD_NAMES, CHORD_STRONG};

/// A chord's quality, as a chord is *written* (TAB's names) — never named from what is heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Quality {
    Major,
    Minor,
    Seventh,
    MajorSeventh,
    MinorSeventh,
    Diminished,
    Augmented,
    Sus2,
    Sus4,
    /// A power chord: the root and its fifth.
    Power,
}

impl Quality {
    /// Every quality, in the templates' order.
    pub const ALL: [Self; 10] = [
        Self::Major,
        Self::Minor,
        Self::Seventh,
        Self::MajorSeventh,
        Self::MinorSeventh,
        Self::Diminished,
        Self::Augmented,
        Self::Sus2,
        Self::Sus4,
        Self::Power,
    ];

    /// Its tones, in semitones above the root.
    pub fn intervals(self) -> &'static [u8] {
        match self {
            Self::Major => &[0, 4, 7],
            Self::Minor => &[0, 3, 7],
            Self::Seventh => &[0, 4, 7, 10],
            Self::MajorSeventh => &[0, 4, 7, 11],
            Self::MinorSeventh => &[0, 3, 7, 10],
            Self::Diminished => &[0, 3, 6],
            Self::Augmented => &[0, 4, 8],
            Self::Sus2 => &[0, 2, 7],
            Self::Sus4 => &[0, 5, 7],
            Self::Power => &[0, 7],
        }
    }

    /// Its short name: `maj`, `min`, `7`, `maj7`, `m7`, `dim`, `aug`, `sus2`, `sus4`, `5`.
    pub fn label(self) -> &'static str {
        match self {
            Self::Major => "maj",
            Self::Minor => "min",
            Self::Seventh => "7",
            Self::MajorSeventh => "maj7",
            Self::MinorSeventh => "m7",
            Self::Diminished => "dim",
            Self::Augmented => "aug",
            Self::Sus2 => "sus2",
            Self::Sus4 => "sus4",
            Self::Power => "5",
        }
    }
}

/// What an onset was heard to strike, for the notes to follow (Notes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Struck {
    /// A chord, handed on: where its onset was.
    Chord(u64),
    /// One note only: where its onset was, and that note's frequency (Hz).
    One { at: u64, hz: f32 },
}

/// The onsets' chords, as one kind hands them on.
pub struct Chords {
    chroma: Chroma,
    /// An onset this soon after the open one is the same strum's.
    merge: u64,
    /// Every onset's chord (Chords), or only those of more than one note (Notes).
    every: bool,
    level_db: i8,
    /// What the last onset told struck (Notes).
    struck: Option<Struck>,
}

impl Chords {
    /// Chords at `rate` heard by `strike` (the table's [`STRUMS`](super::STRUMS) or
    /// [`KEYS`](super::KEYS)), onsets within `merge_ms` of one another
    /// one chord; `every` onset's, or only those of more than one note. Allocates.
    pub fn new(rate: f32, strike: Strike, merge_ms: f32, every: bool) -> Self {
        Self {
            chroma: Chroma::new(rate, strike),
            merge: samples(merge_ms, rate) as u64,
            every,
            level_db: 0,
            struck: None,
        }
    }

    /// How many past samples it reads, its onsets heard up to `lag` samples late.
    pub fn reach(&self, lag: u64) -> usize {
        self.chroma.reach(lag)
    }

    /// An onset, handed on by the onset detector (in order): the chord before it (its window
    /// cut short here) is told, and its own window opens — unless it is a later string of the
    /// strum open.
    pub fn onset(&mut self, frames: &Frames, onset: Onset, out: &mut impl FnMut(Detected)) {
        if let Some(at) = self.chroma.opened() {
            if onset.at < at + self.merge {
                return;
            }
            self.tell(frames, onset.at, out);
        }
        self.chroma.open(frames, onset.at);
        self.level_db = onset.level_db;
    }

    /// One hop, after its onsets: the open chord's analysis goes on a stage, and it is told once
    /// its window has been heard and every onset before its end has been handed on (`horizon`).
    pub fn hop(&mut self, frames: &Frames, horizon: u64, out: &mut impl FnMut(Detected)) {
        self.chroma.prepare(frames);
        if let Some(at) = self.chroma.opened() {
            let until = at + self.chroma.window();
            if horizon >= until {
                self.tell(frames, until, out);
            }
        }
    }

    fn tell(&mut self, frames: &Frames, until: u64, out: &mut impl FnMut(Detected)) {
        let Some(c) = self.chroma.close(frames, until) else {
            return;
        };
        let strong = c.strong(CHORD_STRONG);
        if !self.every && strong == 1 {
            self.struck = Some(Struck::One {
                at: c.at,
                hz: c.top,
            });
        }
        // More names than a chord holds is noise (a room's, or the input opening on it).
        if strong > CHORD_NAMES || (!self.every && strong < 2) {
            return;
        }
        if !self.every {
            self.struck = Some(Struck::Chord(c.at));
        }
        out(Detected::Chord {
            at: c.at,
            chroma: c.bytes(),
            bass: c.bass,
            level_db: self.level_db,
        });
    }

    /// What the last onset told was heard to strike, since this was last asked (Notes): a chord
    /// (the note its onset begins is the chord's), or one note only (what a pitch heard over
    /// keys still ringing is checked against).
    pub fn take_struck(&mut self) -> Option<Struck> {
        self.struck.take()
    }

    /// A4's frequency (Hz) the chords are named against.
    pub fn set_a4(&mut self, a4: f32) {
        self.chroma.set_a4(a4);
    }

    /// Forgets everything heard.
    pub fn reset(&mut self) {
        self.chroma.reset();
        self.struck = None;
    }
}
