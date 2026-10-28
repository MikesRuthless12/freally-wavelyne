//! The hit-readiness grade (owner instruction 99; PRD FR-121; roadmap TASK-361): a whole song
//! scored **by rule**, A to F and out of 100, from twelve craft checks on its arrangement, its
//! parts and its words. Each check is listed with its weight, what it measured and what it
//! aims for, so the grade teaches.
//!
//! ⛔ **Never a probability or a prediction.** Nothing here was trained on charts or knows
//! which songs became hits: each check is a songwriter's rule of thumb measured on the song's
//! own notes. The page, the PDF and the site call it *hit-readiness*, never a chance (the gate
//! in `src/components/Grade/grade.test.ts`).
//!
//! The same song always gets the same grade: a pure function of the song, its words and its
//! style's tempo range. A check that has nothing to read (no words typed yet, no style to set
//! a tempo against) is *not graded*, and its weight is left out of the score.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::lyrics::{fit_lines, LineStatus};
use crate::model::{Arrangement, PartKind, PlayedNote};
use crate::song::{SectionKind, SongDoc};

/// One check's name.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CheckId {
    HookReturns,
    ChorusEarly,
    IntroLength,
    Variety,
    Contrast,
    Tempo,
    HookStrength,
    MelodyRange,
    MelodyContour,
    Syllables,
    Rhyme,
    Refrain,
}

/// What a check reads: the song's form, its parts' notes, or its words.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Group {
    Arrangement,
    Parts,
    Words,
}

impl CheckId {
    /// Its share of the 100 points: the twelve sum to 100.
    pub const fn weight(self) -> u8 {
        match self {
            Self::HookReturns | Self::HookStrength => 12,
            Self::ChorusEarly | Self::Contrast => 10,
            Self::IntroLength
            | Self::Variety
            | Self::MelodyRange
            | Self::MelodyContour
            | Self::Syllables => 8,
            Self::Tempo | Self::Rhyme => 6,
            Self::Refrain => 4,
        }
    }

    pub const fn group(self) -> Group {
        match self {
            Self::HookReturns
            | Self::ChorusEarly
            | Self::IntroLength
            | Self::Variety
            | Self::Contrast
            | Self::Tempo => Group::Arrangement,
            Self::HookStrength | Self::MelodyRange | Self::MelodyContour => Group::Parts,
            Self::Syllables | Self::Rhyme | Self::Refrain => Group::Words,
        }
    }
}

/// How a check came out: its whole weight, half of it, none, or not graded at all.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Pass,
    Partly,
    Miss,
    NotGraded,
}

/// What a check found missing from the song, where it could not measure.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
// ⚠ Every name says what is missing (`NoHook` …), and the names are the wire's:
// renaming them to please the lint changes what a saved grade and the page read.
#[allow(clippy::enum_variant_names)]
pub enum Missing {
    NoHook,
    NoVerse,
    NoMelody,
    NoWords,
    NoStyle,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub id: CheckId,
    pub group: Group,
    pub weight: u8,
    pub points: u8,
    pub outcome: Outcome,
    /// What it measured, by name, for its sentence: whole seconds, semitones, per cent, BPM.
    pub found: BTreeMap<String, i32>,
    /// What it could not measure, when the song lacks what it reads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub missing: Option<Missing>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum Letter {
    A,
    B,
    C,
    D,
    F,
}

impl Letter {
    /// A from 90, B from 80, C from 70, D from 60, else F.
    pub const fn of(score: u8) -> Self {
        match score {
            90.. => Self::A,
            80..=89 => Self::B,
            70..=79 => Self::C,
            60..=69 => Self::D,
            _ => Self::F,
        }
    }
}

/// A song's hit-readiness: its score out of 100 (the points its graded checks earned over
/// their weight), its letter and every check.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Grade {
    pub score: u8,
    pub letter: Letter,
    pub checks: Vec<Check>,
}

/// `doc` graded, `tempo` its style's range; `None` for a song with no sections yet.
///
/// ⚠ **The range comes only from the caller now.** Handscore's `style_tempo`
/// read it from its style roster (MIDI Master's dataset, compiled in); no
/// dataset came into Wavelyne (Phase M1, TASK-315), so with no range the
/// tempo check is *not graded*, as for a song with no style. A song from the
/// bundled MIDI Master can carry its style's range when its drag lands (M2).
pub fn grade(doc: &SongDoc, tempo: Option<(f32, f32)>) -> Option<Grade> {
    if doc.song.sections.is_empty() {
        return None;
    }
    // ⛔ Graded on the notes as written: the Playable voicing moves phrases by octaves and
    // thins the drums for two hands, which is how they are played, not how they are written.
    let stage = doc.stage_as(None, crate::model::Voicing::Raw);
    let at = At::new(doc, stage.as_ref());
    let checks = vec![
        at.hook_returns(),
        at.chorus_early(),
        at.intro_length(),
        at.variety(),
        at.contrast(),
        at.tempo(tempo),
        at.hook_strength(),
        at.melody_range(),
        at.melody_contour(),
        at.syllables(),
        at.rhyme(),
        at.refrain(),
    ];
    let graded: u32 = checks
        .iter()
        .filter(|c| c.outcome != Outcome::NotGraded)
        .map(|c| u32::from(c.weight))
        .sum();
    let earned: u32 = checks.iter().map(|c| u32::from(c.points)).sum();
    let score = (earned * 100 + graded / 2)
        .checked_div(graded)
        .map_or(0, |s| u8::try_from(s).unwrap_or(100));
    Some(Grade {
        score,
        letter: Letter::of(score),
        checks,
    })
}

fn check(id: CheckId, outcome: Outcome, found: &[(&str, i32)], missing: Option<Missing>) -> Check {
    let weight = id.weight();
    Check {
        id,
        group: id.group(),
        weight,
        points: match outcome {
            Outcome::Pass => weight,
            Outcome::Partly => weight / 2,
            Outcome::Miss | Outcome::NotGraded => 0,
        },
        outcome,
        found: found.iter().map(|&(k, v)| (k.to_owned(), v)).collect(),
        missing,
    }
}

fn not_graded(id: CheckId, missing: Missing) -> Check {
    check(id, Outcome::NotGraded, &[], Some(missing))
}

/// Pass when both hold, partly when one does.
fn both(a: bool, b: bool) -> Outcome {
    match (a, b) {
        (true, true) => Outcome::Pass,
        (false, false) => Outcome::Miss,
        _ => Outcome::Partly,
    }
}

/// Pass inside `pass`, partly inside `partly`, else a miss.
fn within(value: i32, pass: (i32, i32), partly: (i32, i32)) -> Outcome {
    if (pass.0..=pass.1).contains(&value) {
        Outcome::Pass
    } else if (partly.0..=partly.1).contains(&value) {
        Outcome::Partly
    } else {
        Outcome::Miss
    }
}

/// A count as its sentence shows it.
fn count(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

#[allow(clippy::cast_possible_truncation)]
fn whole(value: f32) -> i32 {
    value.round() as i32
}

/// `of` out of `out_of`, in whole per cent.
#[allow(clippy::cast_precision_loss)]
fn share(of: usize, out_of: usize) -> i32 {
    if out_of == 0 {
        0
    } else {
        whole(of as f32 * 100.0 / out_of as f32)
    }
}

#[allow(clippy::cast_precision_loss)]
fn mean(values: &[f32]) -> Option<f32> {
    (!values.is_empty()).then(|| values.iter().sum::<f32>() / values.len() as f32)
}

const ALL: [PartKind; 4] = [
    PartKind::Chords,
    PartKind::Melody,
    PartKind::Counter,
    PartKind::Bass,
];

/// The song as the checks read it.
struct At<'a> {
    doc: &'a SongDoc,
    stage: Option<&'a Arrangement>,
    melody: &'a [PlayedNote],
    bar: u32,
}

impl<'a> At<'a> {
    fn new(doc: &'a SongDoc, stage: Option<&'a Arrangement>) -> Self {
        let melody = stage
            .and_then(|a| a.parts.iter().find(|p| p.kind == PartKind::Melody))
            .map_or(&[][..], |p| p.notes.as_slice());
        Self {
            doc,
            stage,
            melody,
            bar: doc.song.ticks_per_bar().max(1),
        }
    }

    /// Whole seconds from the song's start to bar `bar`.
    #[allow(clippy::cast_precision_loss)]
    fn seconds(&self, bar: u32) -> i32 {
        let song = &self.doc.song;
        let quarters =
            f32::from(song.time_sig_num.max(1)) * 4.0 / f32::from(song.time_sig_den.max(1));
        whole(bar as f32 * quarters * 60.0 / song.bpm.max(1.0))
    }

    /// The spans (ticks) of every section of `kind`.
    fn spans(&self, kind: SectionKind) -> Vec<(u32, u32)> {
        let song = &self.doc.song;
        (0..song.sections.len())
            .filter(|&i| song.sections[i].kind == kind)
            .filter_map(|i| song.section_span(i))
            .map(|r| (r.from_tick, r.to_tick))
            .collect()
    }

    /// The notes of `kinds` (and the drums' hits, with `drums`) starting inside `spans`.
    fn notes_in(
        &self,
        spans: &[(u32, u32)],
        kinds: &[PartKind],
        drums: bool,
    ) -> Vec<&'a PlayedNote> {
        let Some(stage) = self.stage else {
            return Vec::new();
        };
        let parts = stage
            .parts
            .iter()
            .filter(|p| kinds.contains(&p.kind))
            .flat_map(|p| p.notes.iter());
        let hits = stage
            .drums
            .as_ref()
            .filter(|_| drums)
            .into_iter()
            .flat_map(|d| d.notes.iter());
        parts
            .chain(hits)
            .filter(|n| inside(spans, n.start_tick))
            .collect()
    }

    /// The hook comes back: three times is the common form, twice is half of it.
    fn hook_returns(&self) -> Check {
        let hooks = self.spans(SectionKind::Hook).len();
        let outcome = match hooks {
            3.. => Outcome::Pass,
            2 => Outcome::Partly,
            _ => Outcome::Miss,
        };
        check(
            CheckId::HookReturns,
            outcome,
            &[("count", count(hooks))],
            None,
        )
    }

    /// The first hook by the first minute.
    fn chorus_early(&self) -> Check {
        let Some(first) = self
            .doc
            .song
            .sections
            .iter()
            .find(|s| s.kind == SectionKind::Hook)
        else {
            return check(
                CheckId::ChorusEarly,
                Outcome::Miss,
                &[],
                Some(Missing::NoHook),
            );
        };
        let seconds = self.seconds(first.start_bar);
        let outcome = within(seconds, (0, 60), (0, 75));
        check(CheckId::ChorusEarly, outcome, &[("seconds", seconds)], None)
    }

    /// The intro under about 15 seconds (none at all passes).
    fn intro_length(&self) -> Check {
        let bars: u32 = self
            .doc
            .song
            .sections
            .iter()
            .take_while(|s| s.kind == SectionKind::Intro)
            .map(|s| u32::from(s.bars))
            .sum();
        let seconds = self.seconds(bars);
        let outcome = within(seconds, (0, 15), (0, 25));
        check(CheckId::IntroLength, outcome, &[("seconds", seconds)], None)
    }

    /// Repetition and variety: a clip that comes back in another section, and at least three
    /// kinds of section.
    fn variety(&self) -> Check {
        let song = &self.doc.song;
        let mut kinds: Vec<SectionKind> = Vec::new();
        let mut plays: BTreeMap<&str, usize> = BTreeMap::new();
        for section in &song.sections {
            if !kinds.contains(&section.kind) {
                kinds.push(section.kind);
            }
            let mut ids: Vec<&str> = section
                .patterns
                .values()
                .map(|r| r.pattern_id.as_str())
                .collect();
            ids.sort_unstable();
            ids.dedup();
            for id in ids {
                *plays.entry(id).or_default() += 1;
            }
        }
        let shared = plays.values().filter(|&&n| n > 1).count();
        check(
            CheckId::Variety,
            both(kinds.len() >= 3, shared >= 1),
            &[("kinds", count(kinds.len())), ("shared", count(shared))],
            None,
        )
    }

    /// The hook set apart from the verses: louder or softer (energy), higher or lower
    /// (register), busier or sparer (density) — two of the three pass.
    fn contrast(&self) -> Check {
        let (hooks, verses) = (
            self.spans(SectionKind::Hook),
            self.spans(SectionKind::Verse),
        );
        if hooks.is_empty() {
            return not_graded(CheckId::Contrast, Missing::NoHook);
        }
        if verses.is_empty() {
            return not_graded(CheckId::Contrast, Missing::NoVerse);
        }
        let velocity = |spans: &[(u32, u32)]| {
            let v: Vec<f32> = self
                .notes_in(spans, &ALL, false)
                .iter()
                .map(|n| f32::from(n.vel))
                .collect();
            mean(&v)
        };
        let pitch = |spans: &[(u32, u32)], kinds: &[PartKind]| {
            let p: Vec<f32> = self
                .notes_in(spans, kinds, false)
                .iter()
                .map(|n| f32::from(n.pitch))
                .collect();
            mean(&p)
        };
        let height =
            |spans: &[(u32, u32)]| pitch(spans, &[PartKind::Melody]).or_else(|| pitch(spans, &ALL));
        #[allow(clippy::cast_precision_loss)]
        let density = |spans: &[(u32, u32)]| {
            let bars: u32 = spans.iter().map(|&(a, b)| (b - a) / self.bar).sum();
            self.notes_in(spans, &ALL, true).len() as f32 / bars.max(1) as f32
        };
        let delta = |h: Option<f32>, v: Option<f32>| match (h, v) {
            (Some(h), Some(v)) => h - v,
            _ => 0.0,
        };
        let energy = delta(velocity(&hooks), velocity(&verses));
        let register = delta(height(&hooks), height(&verses));
        let (h, v) = (density(&hooks), density(&verses));
        let busier = (h - v) * 100.0 / v.max(1.0);
        let differ = [
            energy.abs() >= 4.0,
            register.abs() >= 2.0,
            busier.abs() >= 15.0,
        ]
        .iter()
        .filter(|&&b| b)
        .count();
        let outcome = match differ {
            2.. => Outcome::Pass,
            1 => Outcome::Partly,
            _ => Outcome::Miss,
        };
        check(
            CheckId::Contrast,
            outcome,
            &[
                ("count", count(differ)),
                ("energy", whole(energy)),
                ("register", whole(register)),
                ("density", whole(busier)),
            ],
            None,
        )
    }

    /// The tempo inside the style's own range (5% either side passes, 15% is half).
    fn tempo(&self, range: Option<(f32, f32)>) -> Check {
        let Some((low, high)) = range else {
            return not_graded(CheckId::Tempo, Missing::NoStyle);
        };
        let bpm = self.doc.song.bpm;
        let outcome = if (low * 0.95..=high * 1.05).contains(&bpm) {
            Outcome::Pass
        } else if (low * 0.85..=high * 1.15).contains(&bpm) {
            Outcome::Partly
        } else {
            Outcome::Miss
        };
        check(
            CheckId::Tempo,
            outcome,
            &[
                ("bpm", whole(bpm)),
                ("low", whole(low)),
                ("high", whole(high)),
            ],
            None,
        )
    }

    /// The hook as the song's catch: a figure it repeats (half its bars or more share a
    /// rhythm with another of its bars) and a lift (its top note at least the rest of the
    /// melody's).
    fn hook_strength(&self) -> Check {
        let hooks = self.spans(SectionKind::Hook);
        let Some(&(from, to)) = hooks.first() else {
            return check(
                CheckId::HookStrength,
                Outcome::Miss,
                &[],
                Some(Missing::NoHook),
            );
        };
        let hook: Vec<&PlayedNote> = self
            .melody
            .iter()
            .filter(|n| n.start_tick >= from && n.start_tick < to)
            .collect();
        if hook.is_empty() {
            return not_graded(CheckId::HookStrength, Missing::NoMelody);
        }
        // Each bar's rhythm: its onsets from the bar's start.
        let mut bars: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for n in &hook {
            let at = n.start_tick - from;
            bars.entry(at / self.bar).or_default().push(at % self.bar);
        }
        let rhythms: Vec<Vec<u32>> = bars
            .into_values()
            .map(|mut onsets| {
                onsets.sort_unstable();
                onsets.dedup();
                onsets
            })
            .collect();
        let repeated = (0..rhythms.len())
            .filter(|&i| (0..rhythms.len()).any(|j| j != i && rhythms[j] == rhythms[i]))
            .count();
        let figure = share(repeated, rhythms.len());
        let top = hook.iter().map(|n| n.pitch).max().unwrap_or(0);
        let rest = self
            .melody
            .iter()
            .filter(|n| !inside(&hooks, n.start_tick))
            .map(|n| n.pitch)
            .max();
        let lift = rest.map_or(0, |r| i32::from(top) - i32::from(r));
        check(
            CheckId::HookStrength,
            both(figure >= 50, lift >= 0),
            &[("figure", figure), ("lift", lift)],
            None,
        )
    }

    /// About an octave to an octave and a half, top to bottom.
    fn melody_range(&self) -> Check {
        let (Some(low), Some(high)) = (
            self.melody.iter().map(|n| n.pitch).min(),
            self.melody.iter().map(|n| n.pitch).max(),
        ) else {
            return not_graded(CheckId::MelodyRange, Missing::NoMelody);
        };
        let span = i32::from(high) - i32::from(low);
        let outcome = within(span, (10, 19), (7, 24));
        check(CheckId::MelodyRange, outcome, &[("span", span)], None)
    }

    /// A singable line: mostly steps with some leaps (40–85% of its moves a step of a tone or
    /// less), and no more than half its notes the one before again.
    fn melody_contour(&self) -> Check {
        let mut tops: BTreeMap<u32, u8> = BTreeMap::new();
        for n in self.melody {
            let top = tops.entry(n.start_tick).or_insert(n.pitch);
            *top = (*top).max(n.pitch);
        }
        let line: Vec<i32> = tops.values().map(|&p| i32::from(p)).collect();
        if line.len() < 3 {
            return not_graded(CheckId::MelodyContour, Missing::NoMelody);
        }
        let moves: Vec<i32> = line.windows(2).map(|w| w[1] - w[0]).collect();
        let repeats = moves.iter().filter(|&&d| d == 0).count();
        let steps = moves.iter().filter(|&&d| d != 0 && d.abs() <= 2).count();
        let steps = share(steps, moves.len() - repeats);
        let repeats = share(repeats, moves.len());
        check(
            CheckId::MelodyContour,
            both((40..=85).contains(&steps), repeats <= 50),
            &[("steps", steps), ("repeats", repeats)],
            None,
        )
    }

    /// The song's words, if any are typed.
    fn words(&self) -> Option<&'a str> {
        self.doc.words.as_deref().filter(|w| !w.trim().is_empty())
    }

    /// The words' lines, a line to a bar from bar 1: each fills its bar's notes (or leaves
    /// at most two free), and no word is broken by a rest.
    fn syllables(&self) -> Check {
        let Some(words) = self.words() else {
            return not_graded(CheckId::Syllables, Missing::NoWords);
        };
        if self.melody.is_empty() {
            return not_graded(CheckId::Syllables, Missing::NoMelody);
        }
        let song = &self.doc.song;
        let bars = u16::try_from(song.total_bars()).unwrap_or(u16::MAX);
        let fit = fit_lines(
            words,
            self.melody,
            (song.time_sig_num, song.time_sig_den),
            bars,
            usize::from(bars),
        );
        let sung: Vec<_> = fit.lines.iter().filter(|l| l.syllables > 0).collect();
        let fitting = sung
            .iter()
            .filter(|l| match l.status {
                LineStatus::Fits => true,
                LineStatus::Free { notes } => notes <= 2,
                _ => false,
            })
            .count();
        let fits = share(fitting, sung.len());
        let outcome = if fits >= 80 && fit.broken.is_empty() {
            Outcome::Pass
        } else if fits >= 50 {
            Outcome::Partly
        } else {
            Outcome::Miss
        };
        check(
            CheckId::Syllables,
            outcome,
            &[("fits", fits), ("broken", count(fit.broken.len()))],
            None,
        )
    }

    /// Lines that rhyme with one of the two before or after them (by spelling: the last
    /// word's ending from its last vowel) — half of them passes.
    fn rhyme(&self) -> Check {
        let Some(words) = self.words() else {
            return not_graded(CheckId::Rhyme, Missing::NoWords);
        };
        let rimes: Vec<String> = sung_lines(words, self.doc.song.total_bars())
            .iter()
            .filter_map(|l| l.split_whitespace().last().map(rime))
            .filter(|r| !r.is_empty())
            .collect();
        let rhyming = (0..rimes.len())
            .filter(|&i| {
                (i.saturating_sub(2)..(i + 3).min(rimes.len()))
                    .any(|j| j != i && rimes[j] == rimes[i])
            })
            .count();
        let rhymes = share(rhyming, rimes.len());
        let outcome = within(rhymes, (50, 100), (25, 100));
        check(CheckId::Rhyme, outcome, &[("rhymes", rhymes)], None)
    }

    /// A line that comes back word for word: the refrain a listener sings along to.
    fn refrain(&self) -> Check {
        let Some(words) = self.words() else {
            return not_graded(CheckId::Refrain, Missing::NoWords);
        };
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        for line in sung_lines(words, self.doc.song.total_bars()) {
            let plain: Vec<String> = line
                .split_whitespace()
                .map(letters)
                .filter(|w| !w.is_empty())
                .collect();
            if !plain.is_empty() {
                *seen.entry(plain.join(" ")).or_default() += 1;
            }
        }
        let returning = seen.values().filter(|&&n| n > 1).count();
        let outcome = if returning >= 1 {
            Outcome::Pass
        } else {
            Outcome::Miss
        };
        check(
            CheckId::Refrain,
            outcome,
            &[("count", count(returning))],
            None,
        )
    }
}

fn inside(spans: &[(u32, u32)], tick: u32) -> bool {
    spans.iter().any(|&(a, b)| tick >= a && tick < b)
}

/// The words' sung lines: every line with a letter in it of the first `bars` (a line a bar,
/// none past the song's end), its bar line (`/`) taken off.
fn sung_lines(words: &str, bars: u32) -> Vec<&str> {
    words
        .lines()
        .take(usize::try_from(bars).unwrap_or(usize::MAX))
        .map(|l| l.trim().trim_end_matches(['/', '.']).trim())
        .filter(|l| l.chars().any(char::is_alphabetic))
        .collect()
}

/// A word as its letters, lower case: the syllable marks (`-`, `_`) and punctuation gone.
fn letters(word: &str) -> String {
    word.chars()
        .filter(|c| c.is_alphabetic())
        .flat_map(char::to_lowercase)
        .collect()
}

const VOWELS: &str = "aeiouyàáâãäåæèéêëìíîïòóôõöøœùúûüýÿıăơưạảấầẩẫậắằẳẵặẹẻẽếềểễệỉịọỏốồổỗộớờởỡợụủứừửữựỳỵỷỹаеёиоуыэюяіїє";

fn is_vowel(c: char) -> bool {
    VOWELS.contains(c)
}

/// A word's rhyme by spelling: from the start of its last vowel run to its end — a silent
/// final `e` reaching back to the vowel before it (*time*, *rhyme*), `y` read as `i`, doubled
/// letters once. A word in a script without these vowels rhymes by its last letter.
fn rime(word: &str) -> String {
    let chars: Vec<char> = letters(word)
        .chars()
        .map(|c| if c == 'y' { 'i' } else { c })
        .collect();
    let Some(mut last) = chars.iter().rposition(|&c| is_vowel(c)) else {
        return chars.last().map(char::to_string).unwrap_or_default();
    };
    let silent_e = chars.len() >= 4
        && last == chars.len() - 1
        && chars[last] == 'e'
        && !is_vowel(chars[last - 1]);
    if silent_e {
        if let Some(before) = chars[..last - 1].iter().rposition(|&c| is_vowel(c)) {
            last = before;
        }
    }
    let mut start = last;
    while start > 0 && is_vowel(chars[start - 1]) {
        start -= 1;
    }
    let mut out: Vec<char> = chars[start..].to_vec();
    out.dedup();
    out.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_words_rhyme_is_read_from_its_spelling() {
        assert_eq!(rime("time"), rime("rhyme"));
        assert_eq!(rime("love"), rime("above"));
        assert_eq!(rime("free"), rime("me"));
        assert_eq!(rime("ball"), rime("call"));
        assert_eq!(rime("corazón"), rime("razón"));
        assert_ne!(rime("night"), rime("day"));
        assert_eq!(rime("Ma-ry,"), rime("ma_ry"));
    }

    #[test]
    fn the_letters_follow_the_score() {
        assert_eq!(Letter::of(100), Letter::A);
        assert_eq!(Letter::of(90), Letter::A);
        assert_eq!(Letter::of(89), Letter::B);
        assert_eq!(Letter::of(70), Letter::C);
        assert_eq!(Letter::of(60), Letter::D);
        assert_eq!(Letter::of(59), Letter::F);
    }

    #[test]
    fn the_twelve_weights_sum_to_a_hundred() {
        let all = [
            CheckId::HookReturns,
            CheckId::ChorusEarly,
            CheckId::IntroLength,
            CheckId::Variety,
            CheckId::Contrast,
            CheckId::Tempo,
            CheckId::HookStrength,
            CheckId::MelodyRange,
            CheckId::MelodyContour,
            CheckId::Syllables,
            CheckId::Rhyme,
            CheckId::Refrain,
        ];
        assert_eq!(all.iter().map(|c| u32::from(c.weight())).sum::<u32>(), 100);
    }
}
