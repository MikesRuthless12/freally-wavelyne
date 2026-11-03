//! ⛔⛔ **`lyrics_craft`: THE LYRIC LANE'S CHECKS, READ FROM ITS OWN SHEET** —
//! TASK-395, FR-109 (Freally Handscore's FR-091, FR-128 and FR-130).
//!
//! The Lyric Lane is the home of the words (owner, 2026-11-02, TASK-390), so
//! Handscore's lyric checks read **its** sheet — the one linked to the selected
//! track — rather than a song's words box:
//!
//! 1. **The fit check** (FR-091): each line's syllables (`-` between them, `_`
//!    holding one over the next note) against the onsets of the linked track's
//!    notes **inside the line's own span** (`wavelyne_score::lyrics::fit_spans`
//!    — Handscore's rule, a line to its span rather than to a bar): it fits,
//!    runs long by *n*, or leaves *n* notes free, and a word a rest of a beat or
//!    more parts is named. ⚠ Only where the track plays notes ([`LyricCraft::notes`]):
//!    an audio vocal has none, and its lines are never called long.
//! 2. **Where the syllables go** ([`LyricLineCraft::place`]): one tick per sung
//!    syllable, each its note's onset — what the lane's split writes into the
//!    line's `LyricSyllable`s, so ⛔ **ticks stay the truth** and the highlight
//!    stays computed. ⚠ Empty for a line longer than its notes: what does not
//!    fit is said, never forced.
//! 3. **Stress marks** (FR-128): which syllable of each word of two or more the
//!    CMU Pronouncing Dictionary stresses (`craft::sung_words`).
//! 4. **Rhymes and schemes** (FR-128): each line's last word against the
//!    earlier lines of its section (`craft::rhyme`: perfect, family, additive,
//!    subtractive, assonance, consonance), the section's scheme (`AABB`,
//!    `ABAB`, `XAXA` …) and the stock phrases on it (`craft::cliches`).
//!    ⛔ **A section is the project's markers'**, the grade's own rule
//!    (`score::grade`, rule 2, `section_marks`): a named marker opens one (its
//!    name trimmed; one with no name opens nothing), the lines before the first
//!    are one of their own, and with no markers every line is in one.
//! 5. **The flow grid and the pocket** (FR-130), and the prosody (FR-128),
//!    from ⛔ **the syllables as the sheet stores them** — their own ticks, not a
//!    fit made here — so the grid shows what the prompter lights.
//!
//! ⛔ **An analysis, never a generation**: it reads the sheet and the notes and
//! writes nothing — a [`Kind::Read`](super::Kind::Read). ⚠ English
//! pronunciations (CMUdict, and a spelling rule for a word it lacks), as
//! Handscore's; the fit and the flow are language-blind.
//!
//! ⚠ **One metre and one tempo**: the flow grid's bars and the pocket's
//! milliseconds are read in the metre and tempo at the song's top, as the
//! stage reads a song (`score::stage`, rule 4) — the one reading *Rap it*
//! takes too (`crate::lyrics::opening`).
//!
//! ⛔ **The notes are the ones the track's sheet shows**, numbered as it
//! numbers them (`score::stage::numbered_notes`): the piano's keys for a
//! melodic track, every voice for a drum track, two clips' notes of one pitch
//! at one moment one note.

use wavelyne_project::lyrics::{LyricLine, LyricTrack};
use wavelyne_project::project::Project;
use wavelyne_project::track::Track;
use wavelyne_project::TrackId;
use wavelyne_score::lyrics::craft::{self, Line, Rhyme};
use wavelyne_score::lyrics::{fit_spans, marked, LineStatus, Marked, Placed, Span};
use wavelyne_score::model::{bar_ticks, PlayedNote};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::grade::section_marks;
use super::registry::Reading;
use super::stage::numbered_notes;
use super::wire::BridgeError;

/// ⚠ The most notes of the linked track read — far past any vocal line, and a
/// bound on what a hostile project can make the lane's read walk.
pub const MAX_NOTES: usize = 200_000;

/// The most bars the flow grid spans.
pub const MAX_FLOW_BARS: u32 = 4_096;

/// The kind of rhyme two line ends make (Handscore's `core::lyrics::rhyme`).
///
/// ⚠ **Its own type rather than `wavelyne_score`'s**, which is written into
/// `src/bindings/score.ts` alone: exported from here, ts-rs would write a second
/// `Rhyme.ts` beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum LyricRhyme {
    /// The stressed vowel and all after it the same, the sounds before it not.
    Perfect,
    /// The same vowel, the consonants after it of one family.
    Family,
    /// The same vowel, the second word adding a consonant.
    Additive,
    /// The same vowel, the second word dropping one.
    Subtractive,
    /// The same vowel only.
    Assonance,
    /// The same consonants after different vowels.
    Consonance,
}

impl From<Rhyme> for LyricRhyme {
    fn from(rhyme: Rhyme) -> Self {
        match rhyme {
            Rhyme::Perfect => Self::Perfect,
            Rhyme::Family => Self::Family,
            Rhyme::Additive => Self::Additive,
            Rhyme::Subtractive => Self::Subtractive,
            Rhyme::Assonance => Self::Assonance,
            Rhyme::Consonance => Self::Consonance,
        }
    }
}

/// How a line sits on the notes its span covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum LyricFit {
    /// As many syllables and holds as notes.
    Fits,
    /// More than the notes: the rest are not sung.
    Long {
        /// How many more.
        by: u32,
    },
    /// Fewer: the span's last notes have no words.
    Free {
        /// How many notes go without.
        notes: u32,
    },
}

/// A line's last word, rhyming with an earlier line of its section.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct LyricRhymed {
    /// The kind of rhyme.
    pub kind: LyricRhyme,
    /// The line it rhymes with, by index into the sheet.
    pub with: u32,
}

/// ⛔ **One line's checks.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct LyricLineCraft {
    /// The notes the line's words ask for: its syllables and its holds.
    pub asks: u32,
    /// The onsets its span covers (notes struck together count once).
    pub notes: u32,
    /// How the words sit on them — `None` where the track plays no notes.
    pub fit: Option<LyricFit>,
    /// ⛔ **Where its syllables go**: one tick per sung syllable (holds take
    /// none), its note's onset. ⚠ Empty for a line longer than its notes, or
    /// with no notes under it.
    #[ts(type = "number[]")]
    pub place: Vec<u64>,
    /// Whether its stored syllables sit there already.
    pub fitted: bool,
    /// ⛔ **Which of its syllables carries a word's stress**, by index among
    /// the syllables its words ask for (holds left out) — words of two or more.
    pub stressed: Vec<u32>,
    /// Its last word's rhyme with an earlier line of its section.
    pub rhyme: Option<LyricRhymed>,
    /// Its letter in its section's scheme (`X` for one that rhymes with none).
    pub letter: Option<String>,
    /// The stock phrases and stock rhyme pairs on it — "common", never wrong.
    pub common: Vec<String>,
    /// The words a rest of a beat or more parts on it.
    pub broken: Vec<String>,
}

/// One section of the sheet: a marker's, or the lines before the first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct LyricSection {
    /// Its first line, by index into the sheet.
    pub first: u32,
    /// Its last line.
    pub last: u32,
    /// The marker's name, or `None` before the first marker.
    pub name: Option<String>,
    /// Its rhyme scheme, a letter a line.
    pub scheme: String,
}

/// One syllable in the flow grid.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct LyricCell {
    /// Its sixteenth of the bar (0–15 in 4/4).
    pub cell: u32,
    /// The syllable.
    pub text: String,
    /// The rhyme its line's last word makes, on that word's syllables.
    pub rhyme: Option<LyricRhyme>,
    /// Its line, by index into the sheet.
    pub line: u32,
}

/// One bar of the flow grid (FR-130).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct LyricFlowBar {
    /// The bar, from 0.
    pub bar: u32,
    /// Its syllables, each in its cell.
    pub cells: Vec<LyricCell>,
    /// How many.
    pub syllables: u32,
    /// The bar's last syllable lands on its last beat.
    pub ends_on_four: bool,
}

/// How far the syllables sit off the sixteenth grid, in ms (FR-130).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct LyricPocket {
    /// The mean offset: behind the grid positive, ahead negative.
    pub lean: f32,
    /// The mean distance off it.
    pub off: f32,
}

/// A word whose stress falls weak, and its line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct LyricWeak {
    /// The word.
    pub word: String,
    /// Its line, by index into the sheet.
    pub line: u32,
}

/// Where the stresses fall on the notes (FR-128's prosody).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct LyricProsody {
    /// The share of stresses on a strong beat, a long note or a peak, per cent.
    pub percent: u32,
    /// The words whose stress does not.
    pub weak: Vec<LyricWeak>,
}

/// ⛔⛔ **WHAT `lyrics_craft` ANSWERS** — the lane's checks for one track's
/// sheet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct LyricCraft {
    /// The track asked about.
    pub track: String,
    /// The sheet read, or `None` when the track has no words.
    pub sheet: Option<String>,
    /// ⛔ Whether the track plays notes: the fit check and the fitting only then.
    pub notes: bool,
    /// One per line of the sheet, in its order.
    pub lines: Vec<LyricLineCraft>,
    /// The sections, in order.
    pub sections: Vec<LyricSection>,
    /// The bars the stored syllables are sung in.
    pub flow: Vec<LyricFlowBar>,
    /// The metre the grid is read in, `[beats, beat]`.
    pub meter: (u8, u8),
    /// Where the stored syllables sit against the grid.
    pub pocket: LyricPocket,
    /// Where the stresses fall.
    pub prosody: LyricProsody,
}

/// A tick as the score's model counts them.
fn tick32(tick: u64) -> u32 {
    u32::try_from(tick).unwrap_or(u32::MAX)
}

/// ⛔ **The notes the track's sheet shows, numbered as it numbers them** —
/// see the module note. ⚠ At most [`MAX_NOTES`], the first in time.
fn notes_of(project: &Project, track: &Track) -> Vec<PlayedNote> {
    let mut notes = numbered_notes(project, track);
    notes.truncate(MAX_NOTES);
    notes
}

/// ⛔ **Which of a line's syllables carry a word's stress** — by index among
/// `marks`, words of two syllables or more (Handscore's own rule:
/// `stressed: syllables > 1 && i == stressed`).
fn stresses(marks: &[Marked]) -> Vec<u32> {
    let shaped: Vec<Placed> = marks.iter().map(|m| shaped(m, 0, 0, 0, 0)).collect();
    let mut out = Vec::new();
    let mut at = 0_u32;
    for word in craft::sung_words(&shaped) {
        let n = u32::try_from(word.syllables.len()).unwrap_or(u32::MAX);
        if n > 1 {
            out.push(at.saturating_add(u32::try_from(word.stressed).unwrap_or(0)));
        }
        at = at.saturating_add(n);
    }
    out
}

/// One marked syllable as the score's checks take it.
fn shaped(mark: &Marked, note_id: u32, tick: u32, end_tick: u32, line: u16) -> Placed {
    Placed {
        text: mark.text.clone(),
        note_id,
        tick,
        end_tick,
        word_start: mark.word_start,
        hyphen: mark.hyphen,
        held: mark.holds > 0,
        line,
    }
}

/// ⛔ **The syllables as the sheet stores them**, shaped for the grid, the
/// pocket and the prosody: each its own tick (ticks are the truth), lasting to
/// the next one or the line's end, on the note that starts there where one
/// does. ⚠ Where the stored syllables are not the typed line's (an enhanced
/// `.lrc` imported its own), each piece is read for itself: a word where a
/// space ended the piece before it.
fn stored(lines: &[LyricLine], marks: &[Vec<Marked>], notes: &[PlayedNote]) -> Vec<Placed> {
    let note_at = |tick: u32| -> u32 {
        let first = notes.partition_point(|n| n.start_tick < tick);
        // ⚠ The top note where notes start together — the one sung.
        notes[first..]
            .iter()
            .take_while(|n| n.start_tick == tick)
            .max_by_key(|n| n.pitch)
            .map_or(u32::MAX, |n| n.id)
    };
    let mut out = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let index16 = u16::try_from(index).unwrap_or(u16::MAX);
        let count = line.syllables.len();
        for (k, syllable) in line.syllables.iter().enumerate() {
            let tick = tick32(syllable.tick);
            let end = line
                .syllables
                .get(k + 1)
                .map_or(line.end_tick, |next| next.tick);
            let end = tick32(end).max(tick.saturating_add(1));
            let mark = match marks.get(index) {
                Some(marks) if marks.len() == count => marks.get(k).cloned(),
                _ => None,
            };
            let mark = mark.unwrap_or_else(|| {
                let text = syllable.text.trim().to_owned();
                let word_start =
                    k == 0 || line.syllables[k - 1].text.ends_with(char::is_whitespace);
                let ends_word = syllable.text.ends_with(char::is_whitespace) || k + 1 == count;
                Marked {
                    text,
                    word_start,
                    hyphen: !ends_word,
                    holds: 0,
                }
            });
            out.push(shaped(&mark, note_at(tick), tick, end, index16));
        }
    }
    out.sort_by_key(|placed| placed.tick);
    out
}

/// ⛔ **The checks for `track`'s sheet** — see the module note. `None` for a
/// track the project does not have.
#[must_use]
pub fn craft_of(project: &Project, track: TrackId) -> Option<LyricCraft> {
    let held = project.track(track)?;
    let (meter, bpm) = crate::lyrics::opening(project);
    let empty = LyricCraft {
        track: track.to_string(),
        sheet: None,
        notes: false,
        lines: Vec::new(),
        sections: Vec::new(),
        flow: Vec::new(),
        meter,
        pocket: LyricPocket {
            lean: 0.0,
            off: 0.0,
        },
        prosody: LyricProsody {
            percent: 100,
            weak: Vec::new(),
        },
    };
    let Some(sheet) = project.lyrics_for(track) else {
        return Some(empty);
    };
    let notes = notes_of(project, held);
    let lines = &sheet.lines;
    let marks: Vec<Vec<Marked>> = lines.iter().map(|line| marked(&line.text)).collect();

    // ── 1, 2: the fit, and where the syllables go ──────────────────────────
    let spans: Vec<Span<'_>> = lines
        .iter()
        .map(|line| Span {
            text: &line.text,
            from: tick32(line.start_tick),
            to: tick32(line.end_tick),
        })
        .collect();
    let fit = fit_spans(&spans, &notes, meter);
    let playing = !notes.is_empty();

    // ── 4: the sections, their schemes, rhymes and stock phrases ──────────
    let (sections, rhymes, letters, common) = sections_of(project, sheet);

    let mut out_lines = Vec::with_capacity(lines.len());
    for (index, line) in lines.iter().enumerate() {
        let index16 = u16::try_from(index).unwrap_or(u16::MAX);
        let counted = fit.lines.get(index);
        let asks = counted.map_or(0, |c| u32::from(c.syllables));
        let has = counted.map_or(0, |c| u32::from(c.notes));
        let status = counted.map(|c| c.status.clone());
        let place: Vec<u64> = match status {
            Some(LineStatus::Fits | LineStatus::Free { .. }) if playing => fit
                .placed
                .iter()
                .filter(|p| p.line == index16)
                .map(|p| u64::from(p.tick))
                .collect(),
            _ => Vec::new(),
        };
        let fitted = !place.is_empty()
            && place.len() == line.syllables.len()
            && place
                .iter()
                .zip(&line.syllables)
                .all(|(tick, syllable)| *tick == syllable.tick);
        out_lines.push(LyricLineCraft {
            asks,
            notes: has,
            fit: playing
                .then_some(status)
                .flatten()
                .map(|status| match status {
                    LineStatus::Long { by } => LyricFit::Long { by: u32::from(by) },
                    LineStatus::Free { notes } => LyricFit::Free {
                        notes: u32::from(notes),
                    },
                    LineStatus::Fits | LineStatus::NoBar => LyricFit::Fits,
                }),
            place,
            fitted,
            stressed: marks.get(index).map_or_else(Vec::new, |m| stresses(m)),
            rhyme: rhymes.get(index).cloned().flatten(),
            letter: letters.get(index).cloned().flatten(),
            common: common.get(index).cloned().unwrap_or_default(),
            broken: if playing {
                fit.broken
                    .iter()
                    .filter(|b| b.line == index16)
                    .map(|b| b.word.clone())
                    .collect()
            } else {
                Vec::new()
            },
        });
    }

    // ── 5: the flow grid, the pocket and the prosody, from the stored ticks ─
    let placed = stored(lines, &marks, &notes);
    let typed: Vec<bool> = lines
        .iter()
        .zip(&marks)
        .map(|(line, marks)| line.syllables.len() == marks.len())
        .collect();
    let flow = flow_of(&placed, &marks, &typed, &out_lines, meter);
    let onsets: Vec<u32> = placed.iter().map(|p| p.tick).collect();
    let (lean, off) = craft::pocket(&onsets, bpm);
    let pitches = |id: u32| notes.get(usize::try_from(id).ok()?).map(|n| n.pitch);
    let prosody = craft::prosody(&placed, pitches, meter);

    Some(LyricCraft {
        sheet: Some(sheet.id.to_string()),
        notes: playing,
        lines: out_lines,
        sections,
        flow,
        pocket: LyricPocket { lean, off },
        prosody: LyricProsody {
            percent: u32::from(prosody.percent()),
            weak: prosody
                .weak
                .into_iter()
                .map(|(word, line)| LyricWeak {
                    word,
                    line: u32::from(line),
                })
                .collect(),
        },
        ..empty
    })
}

/// Each line's rhyme, its scheme letter and its stock phrases, and the
/// sections they were read in.
type Sectioned = (
    Vec<LyricSection>,
    Vec<Option<LyricRhymed>>,
    Vec<Option<String>>,
    Vec<Vec<String>>,
);

/// ⛔ **The sections, a marker's each** (the grade's rule), and in each its
/// lines' rhymes, scheme letters and stock phrases.
fn sections_of(project: &Project, sheet: &LyricTrack) -> Sectioned {
    let markers = section_marks(project.markers());
    let lines = &sheet.lines;
    let mut rhymes = vec![None; lines.len()];
    let mut letters = vec![None; lines.len()];
    let mut common = vec![Vec::new(); lines.len()];
    let mut sections = Vec::new();
    let section_of =
        |line: &LyricLine| markers.partition_point(|&(tick, _)| tick <= line.start_tick);
    let mut first = 0;
    while first < lines.len() {
        let which = section_of(&lines[first]);
        let mut last = first;
        while last + 1 < lines.len() && section_of(&lines[last + 1]) == which {
            last += 1;
        }
        let read: Vec<Line> = lines[first..=last]
            .iter()
            .map(|line| Line {
                first_bar: 0,
                last_bar: 0,
                text: line.text.clone(),
            })
            .collect();
        let scheme = craft::scheme(&read);
        let ends: Vec<Option<String>> = read.iter().map(Line::last_word).collect();
        for (i, end) in ends.iter().enumerate() {
            let at = first + i;
            letters[at] = scheme.chars().nth(i).map(String::from);
            let Some(end) = end else { continue };
            rhymes[at] = ends[..i].iter().enumerate().rev().find_map(|(j, before)| {
                let before = before.as_ref()?;
                craft::rhyme(before, end).map(|kind| LyricRhymed {
                    kind: kind.into(),
                    with: u32::try_from(first + j).unwrap_or(u32::MAX),
                })
            });
        }
        for stock in craft::cliches(&read) {
            if let Some(phrases) = common.get_mut(first + usize::from(stock.line)) {
                phrases.push(stock.phrase);
            }
        }
        sections.push(LyricSection {
            first: u32::try_from(first).unwrap_or(u32::MAX),
            last: u32::try_from(last).unwrap_or(u32::MAX),
            name: which
                .checked_sub(1)
                .and_then(|m| markers.get(m))
                .map(|&(_, name)| name.to_owned()),
            scheme,
        });
        first = last + 1;
    }
    (sections, rhymes, letters, common)
}

/// ⛔ **The flow grid**: the bars the stored syllables are sung in, each
/// syllable in its sixteenth (`craft::flow`), a line's last word in its
/// rhyme's colour.
fn flow_of(
    placed: &[Placed],
    marks: &[Vec<Marked>],
    typed: &[bool],
    lines: &[LyricLineCraft],
    meter: (u8, u8),
) -> Vec<LyricFlowBar> {
    let (Some(first), Some(last)) = (placed.first(), placed.last()) else {
        return Vec::new();
    };
    let bar = bar_ticks(meter).max(1);
    let from = first.tick / bar;
    let to = (last.tick / bar)
        .saturating_add(1)
        .min(from.saturating_add(MAX_FLOW_BARS));
    // ⚠ Where each line's last word starts, among its syllables.
    let last_word: Vec<usize> = marks
        .iter()
        .map(|m| m.iter().rposition(|s| s.word_start).unwrap_or(0))
        .collect();
    // ⚠ Each stored syllable's place among its line's, in the order `placed` holds them.
    let mut nth = vec![0_usize; lines.len()];
    let at: Vec<usize> = placed
        .iter()
        .map(|p| {
            let line = usize::from(p.line);
            let k = nth.get(line).copied().unwrap_or(0);
            if let Some(n) = nth.get_mut(line) {
                *n += 1;
            }
            k
        })
        .collect();
    let u16_of = |bar: u32| u16::try_from(bar).unwrap_or(u16::MAX);
    let start = |b: u32| placed.partition_point(|p| p.tick < b.saturating_mul(bar));
    craft::flow(placed, meter, u16_of(from), u16_of(to))
        .into_iter()
        .filter(|row| row.syllables > 0)
        .map(|row| {
            let b = u32::from(row.bar);
            let begin = start(b);
            let cells = row
                .cells
                .into_iter()
                .enumerate()
                .map(|(i, (cell, text))| {
                    let k = begin + i;
                    let line = placed.get(k).map_or(0, |p| usize::from(p.line));
                    // ⚠ Only where the stored syllables are the typed line's:
                    // an imported `.lrc`'s own pieces are not its marks.
                    let in_last_word = typed.get(line).copied().unwrap_or(false)
                        && at
                            .get(k)
                            .is_some_and(|&n| last_word.get(line).is_some_and(|&from| n >= from));
                    LyricCell {
                        cell: u32::from(cell),
                        text,
                        rhyme: if in_last_word {
                            lines
                                .get(line)
                                .and_then(|l| l.rhyme.as_ref())
                                .map(|r| r.kind)
                        } else {
                            None
                        },
                        line: u32::try_from(line).unwrap_or(u32::MAX),
                    }
                })
                .collect();
            LyricFlowBar {
                bar: b,
                cells,
                syllables: u32::from(row.syllables),
                ends_on_four: row.ends_on_four,
            }
        })
        .collect()
}

/// What `lyrics_craft` takes.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Asked {
    /// The track whose sheet to read.
    track: String,
}

/// ⛔ **`lyrics_craft`**: the checks for one track's sheet.
pub(super) fn answer(reading: &Reading<'_>, args: Option<&Value>) -> Result<Value, BridgeError> {
    let refused = || BridgeError::bad_args("lyrics_craft");
    let asked = args
        .and_then(|args| Asked::deserialize(args).ok())
        .ok_or_else(refused)?;
    let track = TrackId::parse(&asked.track).ok_or_else(refused)?;
    let craft = craft_of(reading.session.project(), track).ok_or_else(refused)?;
    serde_json::to_value(craft).map_err(|_| refused())
}
