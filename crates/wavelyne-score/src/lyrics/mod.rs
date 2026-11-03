//! Lyrics on the sheets (owner instructions 92 and 99; PRD FR-091): words
//! typed with their syllables marked, a line to a bar, fitted to a part's
//! notes — the classics' own public-domain words or the producer's.
//!
//! - `-` between a word's syllables (`Ma-ry`), spaces between words;
//! - `_` holds the syllable before it over one more note (a melisma, `lamb_`);
//! - a word may cross a bar line: `Ma-` ends a line, `-ry` begins the next
//!   (a word opening with a hold, `_ry`, goes on too);
//! - a line is a bar; it may end with `/` (a rapper's bar line, dropped), with
//!   `.` (kept, as punctuation) or with neither.
//!
//! Each syllable takes the next onset of its bar — the top note where notes
//! stack. What does not fit is said, never forced: a line with more syllables
//! than its bar has notes (long by *n*), one with fewer (*n* notes free), a
//! line past the song's last bar, and a word whose syllables a rest of a beat
//! or more parts.
//!
//! ⛔ The page's `src/lyrics/fit.ts` is this, rule for rule: it answers as the
//! producer types, and `core/tests/golden_lyrics.rs` holds the two to one
//! answer over shared fixtures.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub mod craft;
pub mod dict;

use crate::model::{bar_ticks, PlayedNote};

/// The most a part's words may be (characters), and the most lines.
pub const MAX_CHARS: usize = 4_000;
pub const MAX_LINES: usize = 64;

/// One sung syllable, placed on its note.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Placed {
    /// The syllable as typed, its marks taken off.
    pub text: String,
    /// The note it is sung on: the top note of its onset.
    pub note_id: u32,
    pub tick: u32,
    /// Where it stops sounding: the end of its last note, held ones included.
    pub end_tick: u32,
    /// It begins a word.
    pub word_start: bool,
    /// Another syllable of its word follows (a hyphen after it).
    pub hyphen: bool,
    /// It is held over more notes than its own (an extender line after it).
    pub held: bool,
    /// Its line — its bar — from 0.
    pub line: u16,
}

/// How a line sits in its bar (owner instruction 99's counter).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LineStatus {
    /// As many syllables and holds as the bar has notes.
    Fits,
    /// More than the bar has notes: the rest are not sung.
    Long { by: u16 },
    /// Fewer: the bar's last notes have no words.
    Free { notes: u16 },
    /// A line past the song's last bar.
    NoBar,
}

/// One line's count: the bar it fills, what it asks for and what the bar has.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LineFit {
    pub bar: u16,
    /// Syllables and holds: the notes the line takes.
    pub syllables: u16,
    /// The bar's onsets.
    pub notes: u16,
    pub status: LineStatus,
}

/// A word whose syllables a rest of a beat or more parts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BrokenWord {
    pub line: u16,
    /// The word, its syllables joined.
    pub word: String,
}

/// Words fitted to a part.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Fit {
    pub placed: Vec<Placed>,
    pub lines: Vec<LineFit>,
    pub broken: Vec<BrokenWord>,
}

impl Fit {
    /// Every line in its bar — a bar's last notes may go without words — and no word broken.
    pub fn fits(&self) -> bool {
        self.broken.is_empty()
            && self
                .lines
                .iter()
                .all(|l| matches!(l.status, LineStatus::Fits | LineStatus::Free { .. }))
    }
}

/// What a line asks of its bar, in order.
#[derive(Debug, PartialEq)]
enum Token {
    Syllable {
        text: String,
        word_start: bool,
        hyphen: bool,
    },
    Hold,
}

/// A line's syllables and holds: a word's characters read in order, `-`
/// ending a syllable and `_` ending one and holding it over a note. A word
/// opening with `-` goes on from the line before; one closing with `-` goes
/// on into the next.
fn tokens(line: &str) -> Vec<Token> {
    let line = line.trim_end();
    let line = line.strip_suffix('/').unwrap_or(line);
    let mut out = Vec::new();
    for word in line.split_whitespace() {
        let continues = word.starts_with(['-', '_']);
        let goes_on = word.ends_with('-');
        // The word's syllables and holds, before its hyphens are known.
        let mut items: Vec<Option<String>> = Vec::new();
        let mut text = String::new();
        for c in word.chars() {
            if c == '-' || c == '_' {
                if !text.is_empty() {
                    items.push(Some(std::mem::take(&mut text)));
                }
                if c == '_' {
                    items.push(None);
                }
            } else {
                text.push(c);
            }
        }
        if !text.is_empty() {
            items.push(Some(text));
        }
        let last = items.iter().rposition(Option::is_some);
        let first = items.iter().position(Option::is_some);
        for (i, item) in items.into_iter().enumerate() {
            out.push(match item {
                Some(text) => Token::Syllable {
                    text,
                    word_start: Some(i) == first && !continues,
                    hyphen: last.is_some_and(|l| i < l || goes_on),
                },
                None => Token::Hold,
            });
        }
    }
    out
}

/// An onset: where notes start together, its top note, and that note's end.
struct Onset {
    tick: u32,
    note_id: u32,
    end: u32,
}

/// A part's onsets, in time.
fn onsets(notes: &[PlayedNote]) -> Vec<Onset> {
    let mut sorted: Vec<&PlayedNote> = notes.iter().collect();
    sorted.sort_by_key(|n| (n.start_tick, std::cmp::Reverse(n.pitch), n.id));
    let mut out: Vec<Onset> = Vec::new();
    for n in sorted {
        if out.last().is_some_and(|o| o.tick == n.start_tick) {
            continue;
        }
        out.push(Onset {
            tick: n.start_tick,
            note_id: n.id,
            end: n.start_tick + n.len_ticks.max(1),
        });
    }
    out
}

/// Fit `text` to `notes`, a song of `bars` bars in `time_sig`.
pub fn fit(text: &str, notes: &[PlayedNote], time_sig: (u8, u8), bars: u16) -> Fit {
    fit_lines(text, notes, time_sig, bars, MAX_LINES)
}

/// [`fit`] over at most `most` lines: a whole song's words (the hit-readiness grade's, a line
/// to each of its bars) run past a loop's [`MAX_LINES`].
pub fn fit_lines(
    text: &str,
    notes: &[PlayedNote],
    time_sig: (u8, u8),
    bars: u16,
    most: usize,
) -> Fit {
    let bar = bar_ticks(time_sig);
    let beat = crate::model::beat_ticks(time_sig);
    let onsets = onsets(notes);
    let mut out = Fit::default();
    for (index, line) in text.lines().take(most).enumerate() {
        let index = index as u16;
        let here: Vec<&Onset> = onsets
            .iter()
            .filter(|o| o.tick / bar == u32::from(index))
            .collect();
        fit_line(&mut out, index, tokens(line), &here, beat, index >= bars);
    }
    out
}

/// One line of words that covers its own ticks, `from` to `to` (exclusive) — a line of
/// Wavelyne's Lyric Lane, which is not a bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span<'a> {
    /// The line as typed, its marks in it.
    pub text: &'a str,
    /// Where it starts.
    pub from: u32,
    /// Where it ends: ⚠ exclusive, as a lyric line's end is.
    pub to: u32,
}

/// ⛔ **[`fit_lines`]' rule, a line to its own span rather than to a bar** (Wavelyne's Lyric
/// Lane, TASK-395): each line's syllables take the onsets its span covers, in order — the top
/// note where notes stack — `_` holding one over the next, and what does not fit is said, as
/// [`fit_lines`] says it. ⚠ A [`LineFit`]'s `bar` is the line's index here, and a line is never
/// [`LineStatus::NoBar`]: a span covers whatever notes it covers, none included. A word a rest
/// of a beat or more parts is broken across lines too, as across bars.
pub fn fit_spans(lines: &[Span<'_>], notes: &[PlayedNote], time_sig: (u8, u8)) -> Fit {
    let beat = crate::model::beat_ticks(time_sig);
    let onsets = onsets(notes);
    let mut out = Fit::default();
    for (index, line) in lines.iter().take(usize::from(u16::MAX)).enumerate() {
        let index = index as u16;
        // ⚠ The onsets are in time order: the span's are one run of them.
        let first = onsets.partition_point(|o| o.tick < line.from);
        let last = onsets.partition_point(|o| o.tick < line.to).max(first);
        let here: Vec<&Onset> = onsets[first..last].iter().collect();
        fit_line(&mut out, index, tokens(line.text), &here, beat, false);
    }
    out
}

/// ⛔ **One line's words onto `here`, its onsets** — the one rule [`fit_lines`] and
/// [`fit_spans`] share: the count, then each syllable on its onset and each hold lengthening
/// the syllable before it.
fn fit_line(
    out: &mut Fit,
    index: u16,
    wanted: Vec<Token>,
    here: &[&Onset],
    beat: u32,
    no_bar: bool,
) {
    let asks = wanted.len() as u16;
    let has = here.len() as u16;
    let status = if no_bar {
        LineStatus::NoBar
    } else if asks > has {
        LineStatus::Long { by: asks - has }
    } else if asks < has {
        LineStatus::Free { notes: has - asks }
    } else {
        LineStatus::Fits
    };
    out.lines.push(LineFit {
        bar: index,
        syllables: asks,
        notes: has,
        status,
    });
    if no_bar {
        return;
    }
    for (token, onset) in wanted.iter().zip(here) {
        match token {
            Token::Syllable {
                text,
                word_start,
                hyphen,
            } => {
                // A word's next syllable after a rest of a beat or more: the word is broken.
                if let Some(before) = out.placed.last() {
                    if !word_start && before.hyphen && onset.tick >= before.end_tick + beat {
                        let word = word_of(&out.placed, text);
                        out.broken.push(BrokenWord { line: index, word });
                    }
                }
                out.placed.push(Placed {
                    text: text.clone(),
                    note_id: onset.note_id,
                    tick: onset.tick,
                    end_tick: onset.end,
                    word_start: *word_start,
                    hyphen: *hyphen,
                    held: false,
                    line: index,
                });
            }
            Token::Hold => {
                if let Some(last) = out.placed.last_mut() {
                    last.end_tick = onset.end;
                    last.held = true;
                }
            }
        }
    }
}

/// One sung syllable of a typed line, read from its marks alone — no notes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Marked {
    /// The syllable as typed, its marks taken off.
    pub text: String,
    /// It begins a word.
    pub word_start: bool,
    /// Another syllable of its word follows (a hyphen after it).
    pub hyphen: bool,
    /// How many notes more it is held over (`_` after it).
    pub holds: u16,
}

/// ⛔ **A typed line's syllables, as [`fit_lines`] reads them** — `-` between a word's
/// syllables, `_` holding the one before over a note more — for what needs the words' shape
/// without their notes (the Lyric Lane's stresses, TASK-395). ⚠ A hold before any syllable (a
/// line opening `_ry`) holds nothing here, as it holds nothing when fitted to a line of its own.
pub fn marked(line: &str) -> Vec<Marked> {
    let mut out: Vec<Marked> = Vec::new();
    for token in tokens(line) {
        match token {
            Token::Syllable {
                text,
                word_start,
                hyphen,
            } => out.push(Marked {
                text,
                word_start,
                hyphen,
                holds: 0,
            }),
            Token::Hold => {
                if let Some(last) = out.last_mut() {
                    last.holds = last.holds.saturating_add(1);
                }
            }
        }
    }
    out
}

/// The word a syllable `next` continues: the placed syllables back to its start, and it.
fn word_of(placed: &[Placed], next: &str) -> String {
    let start = placed.iter().rposition(|p| p.word_start).unwrap_or(0);
    let mut word: String = placed[start..].iter().map(|p| p.text.as_str()).collect();
    word.push_str(next);
    word
}

/// The words sung from `tick` on: the word sounding there (or the last one
/// begun before it) and the `more` after it — the timeline preview's caption
/// (owner instruction 103). Before the first word, the first ones.
pub fn words_at(placed: &[Placed], tick: u32, more: usize) -> Vec<String> {
    let mut words: Vec<(u32, String)> = Vec::new();
    for p in placed {
        if p.word_start || words.is_empty() {
            words.push((p.tick, p.text.clone()));
        } else if let Some(last) = words.last_mut() {
            last.1.push_str(&p.text);
        }
    }
    let from = words.iter().rposition(|(t, _)| *t <= tick).unwrap_or(0);
    words
        .into_iter()
        .skip(from)
        .take(more + 1)
        .map(|(_, w)| w)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_reads_into_syllables_and_holds() {
        assert_eq!(
            tokens("Ma-ry had a lamb__ /"),
            vec![
                Token::Syllable {
                    text: "Ma".into(),
                    word_start: true,
                    hyphen: true
                },
                Token::Syllable {
                    text: "ry".into(),
                    word_start: false,
                    hyphen: false
                },
                Token::Syllable {
                    text: "had".into(),
                    word_start: true,
                    hyphen: false
                },
                Token::Syllable {
                    text: "a".into(),
                    word_start: true,
                    hyphen: false
                },
                Token::Syllable {
                    text: "lamb".into(),
                    word_start: true,
                    hyphen: false
                },
                Token::Hold,
                Token::Hold,
            ]
        );
        // A full stop is the words' own; a lone `_` is a hold.
        assert_eq!(tokens("so. _").len(), 2);
    }

    fn note(id: u32, start_tick: u32, len_ticks: u32, pitch: u8) -> PlayedNote {
        PlayedNote::new(id, start_tick, len_ticks, pitch, 100)
    }

    #[test]
    fn a_line_with_its_own_span_takes_the_onsets_it_covers() {
        // Five quarter notes; a chord on the third, its top note the one sung.
        let notes = [
            note(1, 0, 960, 60),
            note(2, 960, 960, 62),
            note(3, 1920, 960, 64),
            note(4, 1920, 960, 67),
            note(5, 2880, 960, 65),
            note(6, 5000, 480, 60),
        ];
        let lines = [
            Span {
                text: "Hel-lo dark_",
                from: 0,
                to: 3840,
            },
            Span {
                text: "my old friend",
                from: 4800,
                to: 7680,
            },
        ];
        let fit = fit_spans(&lines, &notes, (4, 4));
        let at: Vec<(&str, u32, u32, bool)> = fit
            .placed
            .iter()
            .map(|p| (p.text.as_str(), p.note_id, p.tick, p.held))
            .collect();
        assert_eq!(
            at,
            vec![
                ("Hel", 1, 0, false),
                ("lo", 2, 960, false),
                // ⛔ The top note of the chord, and held over the next.
                ("dark", 4, 1920, true),
                ("my", 6, 5000, false),
            ]
        );
        assert_eq!(
            fit.placed[2].end_tick, 3840,
            "held to the end of the note it is held over"
        );
        assert_eq!(fit.lines[0].status, LineStatus::Fits);
        assert_eq!(fit.lines[0].bar, 0, "a span's `bar` is its line");
        assert_eq!(fit.lines[1].status, LineStatus::Long { by: 2 });
        assert_eq!((fit.lines[1].syllables, fit.lines[1].notes), (3, 1));
        // ⚠ A note past every span is no line's.
        assert_eq!(fit.lines.len(), 2);
    }

    #[test]
    fn a_span_with_notes_left_over_leaves_them_free_and_a_rest_breaks_a_word() {
        let notes = [
            note(1, 0, 480, 60),
            note(2, 2880, 480, 62),
            note(3, 3360, 480, 64),
        ];
        let fit = fit_spans(
            &[Span {
                text: "Ma-ry",
                from: 0,
                to: 3840,
            }],
            &notes,
            (4, 4),
        );
        assert_eq!(fit.lines[0].status, LineStatus::Free { notes: 1 });
        assert_eq!(
            fit.broken,
            vec![BrokenWord {
                line: 0,
                word: "Mary".into()
            }],
            "a rest of more than a beat parts Ma- and -ry"
        );
        assert!(!fit.fits());
    }

    #[test]
    fn a_line_reads_into_its_marked_syllables() {
        let read = marked("Ma-ry had a lamb__ /");
        let shape: Vec<(&str, bool, bool, u16)> = read
            .iter()
            .map(|m| (m.text.as_str(), m.word_start, m.hyphen, m.holds))
            .collect();
        assert_eq!(
            shape,
            vec![
                ("Ma", true, true, 0),
                ("ry", false, false, 0),
                ("had", true, false, 0),
                ("a", true, false, 0),
                ("lamb", true, false, 2),
            ]
        );
        assert!(
            marked("_ /").is_empty(),
            "a hold with nothing before it holds nothing"
        );
    }
}
