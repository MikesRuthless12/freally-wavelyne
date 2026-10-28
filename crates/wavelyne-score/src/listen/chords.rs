//! Chords (FR-159): a strum's or a struck chord's onset chroma ([`super::chroma`]) and its bass
//! handed on as [`Detected::Chord`], and named from it — its root and its quality — by harmonic
//! templates ([`name_over`], off the audio thread: the Listen dialog's readout).
//!
//! - **The templates:** for each root and each quality ([`Quality`]: major, minor, 7, maj7, m7,
//!   dim, aug, sus2, sus4, power), each chord tone with its 2nd to 4th harmonics, weighted
//!   ([`CHORD_HARMONICS`](super::CHORD_HARMONICS)): the 2nd and 4th on the tone's own name, the
//!   3rd on its fifth. The chroma's cosine with each is its score.
//! - **Unsure** when the best is less than [`CHORD_MARGIN`](super::CHORD_MARGIN) ahead of the
//!   best chord of other names — a readout says *unsure* rather than guess.
//! - **The same names, another root** (a D sus4 is a G sus2; an augmented triad is three):
//!   the bass decides when it is one of the roots, else the strongest of them.
//! - **When it is handed on:** for [`ListenKind::Chords`](super::ListenKind::Chords) at every
//!   strum or strike; for [`ListenKind::Notes`](super::ListenKind::Notes) only where an onset
//!   holds more than one note at least [`CHORD_STRONG`](super::CHORD_STRONG) of the strongest
//!   (a single note keeps to [`Detected::Note`]). The onsets of one strum's strings, closer than
//!   [`STRUM_MS`](super::STRUM_MS), are one chord, at its first string.

use std::sync::OnceLock;

use super::chroma::{Chroma, Strike};
use super::frames::{samples, Frames};
use super::onsets::Onset;
use super::{Detected, CHORD_HARMONICS, CHORD_MARGIN, CHORD_NAMES, CHORD_STRONG};

/// A chord's quality.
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

/// A chord named: its root's pitch class (0 = C) and its quality.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChordName {
    pub root: u8,
    pub quality: Quality,
}

/// The pitch classes of `root`'s `quality`, as twelve bits from C.
fn names(root: u8, quality: Quality) -> u16 {
    quality
        .intervals()
        .iter()
        .fold(0, |m, &i| m | 1 << ((root + i) % 12))
}

/// The template of the pitch classes `set`: each tone with its 2nd–4th harmonics, unit length.
fn template(set: u16) -> [f32; 12] {
    let [h1, h2, h3, h4] = CHORD_HARMONICS;
    let mut t = [0.0f32; 12];
    for pc in 0..12 {
        if set & 1 << pc != 0 {
            t[pc] += h1 + h2 + h4;
            t[(pc + 7) % 12] += h3;
        }
    }
    let norm = t.iter().map(|v| v * v).sum::<f32>().sqrt();
    t.map(|v| v / norm)
}

/// Every set of names a chord holds, once (a D sus4's are a G sus2's; an augmented triad's are
/// three roots'), in the qualities' order, with its template — made the first time it is asked.
fn templates() -> &'static [(u16, [f32; 12])] {
    static TEMPLATES: OnceLock<Vec<(u16, [f32; 12])>> = OnceLock::new();
    TEMPLATES.get_or_init(|| {
        let mut table: Vec<(u16, [f32; 12])> = Vec::new();
        for quality in Quality::ALL {
            for root in 0..12 {
                let set = names(root, quality);
                if !table.iter().any(|s| s.0 == set) {
                    table.push((set, template(set)));
                }
            }
        }
        table
    })
}

/// The chord `chroma` (twelve strengths from C, any scale) sounds, or `None` when unsure (or
/// silent) — between chords of the same names (a D sus4 and a G sus2), the one on `bass` (its
/// pitch class, when it is known). Its templates are made the first time: never on the audio
/// thread.
pub fn name_over(chroma: &[f32; 12], bass: Option<u8>) -> Option<ChordName> {
    let length = chroma.iter().map(|v| v * v).sum::<f32>().sqrt();
    if length <= 0.0 {
        return None;
    }
    // Every set of names, and its score.
    let scores = || {
        templates().iter().map(|(set, t)| {
            let score = chroma.iter().zip(t).map(|(c, t)| c * t).sum::<f32>() / length;
            (*set, score)
        })
    };
    let (set, score) = scores().max_by(|a, b| a.1.total_cmp(&b.1))?;
    // The rival: the best of other names that neither holds these nor is held by them — a
    // seventh's own triad (or a sus chord's power chord) is told from it by whether the added
    // name sounds, which the score already weighs.
    let nested = |other: u16| other & set == other || other & set == set;
    let rival = scores()
        .filter(|s| !nested(s.0))
        .fold(0.0f32, |m, s| m.max(s.1));
    if score - rival < CHORD_MARGIN {
        return None;
    }
    // The chords of those names: on the bass, else on the strongest root.
    let mut pick: Option<(u8, Quality)> = None;
    for quality in Quality::ALL {
        for root in 0..12u8 {
            if names(root, quality) != set {
                continue;
            }
            let better = match pick {
                None => true,
                Some((r, _)) => {
                    let on_bass = |x: u8| bass == Some(x);
                    (on_bass(root) && !on_bass(r))
                        || (on_bass(root) == on_bass(r)
                            && chroma[root as usize] > chroma[r as usize])
                }
            };
            if better {
                pick = Some((root, quality));
            }
        }
    }
    let (root, quality) = pick?;
    Some(ChordName { root, quality })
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

#[cfg(test)]
mod tests {
    use super::*;

    fn chroma_of(root: u8, quality: Quality) -> [f32; 12] {
        let mut c = [0.0f32; 12];
        for &i in quality.intervals() {
            c[usize::from((root + i) % 12)] = 1.0;
        }
        c
    }

    /// Every quality in every key, its names alone, named right on its root as the bass — and,
    /// without a bass, right up to the chords of the same names (a sus4 is a sus2 inverted, an
    /// augmented triad three).
    #[test]
    fn every_quality_in_every_key() {
        for quality in Quality::ALL {
            for root in 0..12u8 {
                let c = chroma_of(root, quality);
                let n = name_over(&c, Some(root)).expect("a clean chord is sure");
                assert_eq!(
                    (n.root, n.quality),
                    (root, quality),
                    "{root} {}",
                    quality.label()
                );
                let any = name_over(&c, None).expect("sure without a bass");
                assert_eq!(names(any.root, any.quality), names(root, quality));
            }
        }
    }

    /// A seventh's added name decides it against its own triad; two triads' names half each is
    /// unsure; silence names nothing.
    #[test]
    fn the_margin_and_the_added_name() {
        let name = |c: &[f32; 12]| name_over(c, None);
        let mut c = chroma_of(0, Quality::Major);
        c[11] = 0.8;
        assert_eq!(name(&c).map(|n| n.quality), Some(Quality::MajorSeventh));
        c[11] = 0.1;
        assert_eq!(name(&c).map(|n| n.quality), Some(Quality::Major));
        // C major and F# major at once: no chord of those names.
        let mut c = chroma_of(0, Quality::Major);
        for &i in Quality::Major.intervals() {
            c[usize::from((6 + i) % 12)] = 1.0;
        }
        assert_eq!(name(&c), None);
        assert_eq!(name(&[0.0; 12]), None);
    }
}
