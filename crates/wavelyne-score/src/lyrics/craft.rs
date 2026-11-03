//! The lyric checks (PRD FR-128, FR-130): what a song's words do, measured by rule — the type
//! of rhyme two line ends make, a section's rhyme scheme, its multisyllabic rhymes, the stock
//! phrases it uses, the person it speaks in, where its stressed syllables land against the
//! melody (prosody), and a rap's flow on the sixteenth grid. English, from the pronouncing
//! dictionary (`dict`). Each describes; none judges (a learner may mark any of them intended).
//!
//! **Lines.** The words are typed a line to a bar (FR-091). A lyric line may run over several
//! bars: where a section's bars end any of their words with a mark (`. , ! ? ; : /`), a bar
//! whose words end without one runs on into the next; where none does, every bar is a line.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::dict::{self, Phone};
use super::Placed;
use crate::model::PPQ;

/// One lyric line of a section: its bars (0-based, inclusive) and its words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub first_bar: u16,
    pub last_bar: u16,
    pub text: String,
}

impl Line {
    /// Its words, their syllable marks taken off (`Ma-ry` is `Mary`).
    pub fn words(&self) -> Vec<String> {
        words_of(&self.text)
    }

    /// The word it ends on.
    pub fn last_word(&self) -> Option<String> {
        self.words().pop()
    }
}

/// The words of a text, each its syllable marks (`-`, `_`) joined up, the punctuation dropped.
pub fn words_of(text: &str) -> Vec<String> {
    // A word split across a bar line (`Ma-` / `-ry`) is one word.
    let joined = text.replace("- -", "").replace("-\n-", "");
    joined
        .split_whitespace()
        .map(|w| {
            w.replace(['-', '_'], "")
                .trim_matches(|c: char| !c.is_alphanumeric() && c != '\'')
                .to_string()
        })
        .filter(|w| !w.is_empty())
        .collect()
}

const MARKS: [char; 7] = ['.', ',', '!', '?', ';', ':', '/'];

/// The lyric lines in bars `from..to` of a song's words (a line to a bar from bar 1).
pub fn lines(words: &str, from: u16, to: u16) -> Vec<Line> {
    let bars: Vec<(u16, &str)> = words
        .lines()
        .enumerate()
        .map(|(i, l)| (i as u16, l.trim()))
        .filter(|(i, _)| (from..to).contains(i))
        .collect();
    let marked = bars.iter().any(|(_, l)| l.ends_with(MARKS));
    let mut out: Vec<Line> = Vec::new();
    let mut open: Option<Line> = None;
    for (bar, text) in bars {
        if text.is_empty() {
            if let Some(line) = open.take() {
                out.push(line);
            }
            continue;
        }
        let line = open.get_or_insert(Line {
            first_bar: bar,
            last_bar: bar,
            text: String::new(),
        });
        if !line.text.is_empty() {
            line.text.push(' ');
        }
        line.text.push_str(text);
        line.last_bar = bar;
        if !marked || text.ends_with(MARKS) {
            out.extend(open.take());
        }
    }
    out.extend(open);
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Rhyme {
    /// The stressed vowel and all after it the same, the sounds before it different.
    Perfect,
    /// The same vowel, the consonants after it of the same family (b d g, p t k, v z …).
    Family,
    /// The same vowel, the second word adding a consonant at the end (*free* / *freed*).
    Additive,
    /// The same vowel, the second word dropping one (*freed* / *free*).
    Subtractive,
    /// The same vowel only.
    Assonance,
    /// The same consonants after different vowels.
    Consonance,
}

/// From the word's last stressed vowel to its end (the part a rhyme compares), and the
/// consonants just before it (its onset, back to the vowel before or the word's start).
fn tail(phones: &[Phone]) -> Option<(Vec<&'static str>, Vec<&'static str>)> {
    let at = phones
        .iter()
        .rposition(|p| matches!(p.stress, Some(1 | 2)))
        .or_else(|| phones.iter().rposition(|p| p.vowel()))?;
    let onset_from = phones[..at]
        .iter()
        .rposition(|p| p.vowel())
        .map_or(0, |v| v + 1);
    let onset = phones[onset_from..at].iter().map(|p| p.sym).collect();
    Some((onset, phones[at..].iter().map(|p| p.sym).collect()))
}

/// A consonant's family: the plosives voiced and unvoiced, the fricatives voiced and unvoiced,
/// the nasals; the rest each their own.
fn family(sym: &str) -> &str {
    match sym {
        "B" | "D" | "G" => "voiced-stop",
        "P" | "T" | "K" => "stop",
        "V" | "DH" | "Z" | "ZH" | "JH" => "voiced-fricative",
        "F" | "TH" | "S" | "SH" | "CH" => "fricative",
        "M" | "N" | "NG" => "nasal",
        other => other,
    }
}

/// The rhyme two words make, if any (a word with itself makes none).
pub fn rhyme(a: &str, b: &str) -> Option<Rhyme> {
    if dict::key(a) == dict::key(b) {
        return None;
    }
    let (pa, pb) = (dict::pronounce(a).0, dict::pronounce(b).0);
    let ((before_a, ta), (before_b, tb)) = (tail(&pa)?, tail(&pb)?);
    if ta == tb {
        // The same onset as well is an identity (*rain* / *reign*), not a rhyme.
        return (before_a != before_b).then_some(Rhyme::Perfect);
    }
    let (va, ca) = (ta[0], &ta[1..]);
    let (vb, cb) = (tb[0], &tb[1..]);
    if va == vb {
        if cb.len() > ca.len() && cb.starts_with(ca) {
            return Some(Rhyme::Additive);
        }
        if ca.len() > cb.len() && ca.starts_with(cb) {
            return Some(Rhyme::Subtractive);
        }
        if ca.len() == cb.len() && ca.iter().zip(cb).all(|(x, y)| family(x) == family(y)) {
            return Some(Rhyme::Family);
        }
        return Some(Rhyme::Assonance);
    }
    (!ca.is_empty() && ca == cb).then_some(Rhyme::Consonance)
}

/// Whether two words rhyme closely enough to share a letter in a scheme (all but consonance).
fn rhymes(a: &str, b: &str) -> bool {
    rhyme(a, b).is_some_and(|r| r != Rhyme::Consonance)
}

/// A section's rhyme scheme from its line ends: a letter for each group of lines that rhyme,
/// in order of first appearance; `X` for a line that rhymes with no other.
pub fn scheme(lines: &[Line]) -> String {
    let ends: Vec<Option<String>> = lines.iter().map(Line::last_word).collect();
    let mut group: Vec<Option<usize>> = vec![None; ends.len()];
    let mut groups = 0;
    for i in 0..ends.len() {
        let Some(a) = &ends[i] else { continue };
        if group[i].is_some() {
            continue;
        }
        let mates: Vec<usize> = (i + 1..ends.len())
            .filter(|&j| group[j].is_none() && ends[j].as_ref().is_some_and(|b| rhymes(a, b)))
            .collect();
        if !mates.is_empty() {
            group[i] = Some(groups);
            for j in mates {
                group[j] = Some(groups);
            }
            groups += 1;
        }
    }
    group
        .iter()
        .map(|g| g.map_or('X', |g| char::from(b'A' + (g % 26) as u8)))
        .collect()
}

/// The vowels of a word, stress dropped.
fn vowels(word: &str) -> Vec<&'static str> {
    dict::pronounce(word)
        .0
        .iter()
        .filter(|p| p.vowel())
        .map(|p| p.sym)
        .collect()
}

/// How many trailing vowels two phrases share (the end of each line's last words): two or more,
/// the stressed one among them, is a multisyllabic rhyme.
pub fn shared_vowels(a: &[String], b: &[String]) -> usize {
    let tail = |words: &[String]| -> Vec<&'static str> {
        words
            .iter()
            .rev()
            .take(3)
            .rev()
            .flat_map(|w| vowels(w))
            .collect()
    };
    let (ta, tb) = (tail(a), tail(b));
    ta.iter()
        .rev()
        .zip(tb.iter().rev())
        .take_while(|(x, y)| x == y)
        .count()
}

/// The multisyllabic rhymes between the lines' ends: pairs of lines whose last words share two
/// or more vowels from the end, their last words rhyming.
pub fn multis(lines: &[Line]) -> usize {
    let words: Vec<Vec<String>> = lines.iter().map(Line::words).collect();
    let mut n = 0;
    for i in 0..words.len() {
        for j in i + 1..words.len() {
            let (Some(a), Some(b)) = (words[i].last(), words[j].last()) else {
                continue;
            };
            if shared_vowels(&words[i], &words[j]) >= 2 && rhyme(a, b).is_some() {
                n += 1;
            }
        }
    }
    n
}

/// Handscore's own list of stock phrases: what lyrics have said so often that a listener hears
/// it coming. Matching one says "this is common", never "this is bad".
const STOCK_PHRASES: [&str; 64] = [
    "heart of gold",
    "tears in my eyes",
    "end of the road",
    "set me free",
    "break my heart",
    "broken heart",
    "on my mind",
    "all night long",
    "dance the night away",
    "touch the sky",
    "reach for the stars",
    "shining star",
    "light up the night",
    "burning desire",
    "falling apart",
    "lost without you",
    "can't live without you",
    "meant to be",
    "forever and ever",
    "till the end of time",
    "the rest of my life",
    "you and me",
    "baby baby",
    "here and now",
    "deep inside",
    "deep down inside",
    "in the dark",
    "out of the blue",
    "like a fire",
    "like a river",
    "rain on my parade",
    "storm in my heart",
    "rise above",
    "against all odds",
    "one more time",
    "never let you go",
    "hold me tight",
    "take my hand",
    "by my side",
    "say goodbye",
    "shoulder to cry on",
    "cold as ice",
    "time stood still",
    "lonely night",
    "my everything",
    "the one for me",
    "nothing else matters",
    "fly away",
    "wings to fly",
    "spread my wings",
    "edge of the world",
    "top of the world",
    "walk away",
    "turn the page",
    "new beginning",
    "second chance",
    "only you",
    "made for each other",
    "love is blind",
    "follow your heart",
    "fire in my soul",
    "light at the end of the tunnel",
    "run away",
    "chasing dreams",
];

/// And its stock rhyme pairs: line ends heard together so often the second is no surprise.
const STOCK_PAIRS: [(&str, &str); 24] = [
    ("fire", "desire"),
    ("heart", "apart"),
    ("heart", "start"),
    ("love", "above"),
    ("love", "of"),
    ("eyes", "lies"),
    ("eyes", "skies"),
    ("night", "light"),
    ("night", "tight"),
    ("pain", "rain"),
    ("day", "way"),
    ("you", "true"),
    ("me", "free"),
    ("me", "be"),
    ("soul", "whole"),
    ("arms", "charms"),
    ("kiss", "miss"),
    ("cry", "goodbye"),
    ("sky", "fly"),
    ("dream", "seem"),
    ("tears", "years"),
    ("girl", "world"),
    ("baby", "maybe"),
    ("forever", "together"),
];

/// One stock phrase or pair found: what it is and the line it is on (from 0).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Stock {
    pub line: u16,
    pub phrase: String,
}

fn plain(text: &str) -> String {
    format!(" {} ", words_of(text).join(" ").to_lowercase())
}

/// The stock phrases and stock rhyme pairs in a section's lines.
pub fn cliches(lines: &[Line]) -> Vec<Stock> {
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let text = plain(&l.text);
        for p in STOCK_PHRASES {
            if text.contains(&format!(" {p} ")) {
                out.push(Stock {
                    line: i as u16,
                    phrase: p.to_string(),
                });
            }
        }
    }
    let ends: Vec<Option<String>> = lines
        .iter()
        .map(|l| l.last_word().map(|w| dict::key(&w)))
        .collect();
    for i in 0..ends.len() {
        for j in i + 1..ends.len() {
            if let (Some(a), Some(b)) = (&ends[i], &ends[j]) {
                if STOCK_PAIRS
                    .iter()
                    .any(|(x, y)| (a == x && b == y) || (a == y && b == x))
                {
                    out.push(Stock {
                        line: j as u16,
                        phrase: format!("{a} / {b}"),
                    });
                }
            }
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Person {
    First,
    Second,
    Third,
}

/// The person a section mostly speaks in, by its pronouns (none: `None`); ties go to the first
/// person counted.
pub fn person(lines: &[Line]) -> Option<Person> {
    let mut counts = [0usize; 3];
    for l in lines {
        for w in l.words() {
            let i = match dict::key(&w).as_str() {
                "i" | "me" | "my" | "mine" | "myself" | "we" | "us" | "our" | "ours"
                | "ourselves" | "i'm" | "i've" | "i'll" | "i'd" | "we're" | "we've" => 0,
                "you" | "your" | "yours" | "yourself" | "yourselves" | "you're" | "you've"
                | "you'll" | "you'd" | "ya" => 1,
                "he" | "she" | "they" | "him" | "her" | "them" | "his" | "hers" | "their"
                | "theirs" | "he's" | "she's" | "they're" => 2,
                _ => continue,
            };
            counts[i] += 1;
        }
    }
    let best = (0..3).max_by_key(|&i| (counts[i], 2 - i))?;
    (counts[best] > 0).then(|| [Person::First, Person::Second, Person::Third][best])
}

/// One-syllable words sung weak (articles, short prepositions, conjunctions, pronouns and helping
/// verbs); every other one-syllable word is sung strong.
const FUNCTION: [&str; 48] = [
    "a", "an", "the", "of", "to", "in", "on", "at", "by", "for", "from", "with", "and", "but",
    "or", "nor", "so", "as", "if", "than", "that", "is", "are", "was", "were", "be", "been", "am",
    "do", "does", "did", "has", "have", "had", "can", "will", "would", "could", "should", "it",
    "its", "my", "your", "his", "her", "our", "their", "up",
];

/// Whether a one-syllable word is a function word.
pub fn function_word(word: &str) -> bool {
    FUNCTION.contains(&dict::key(word).as_str())
}

/// A word as sung: its syllables (placed on their notes) and which of them carries the stress.
#[derive(Clone, Debug)]
pub struct SungWord<'a> {
    pub word: String,
    pub syllables: Vec<&'a Placed>,
    /// The syllable the dictionary stresses, by its place in `syllables`.
    pub stressed: usize,
}

/// The placed syllables grouped into words, each with its stressed syllable: the dictionary's
/// primary stress, mapped onto the syllables as the learner marked them.
pub fn sung_words(placed: &[Placed]) -> Vec<SungWord<'_>> {
    let mut words: Vec<Vec<&Placed>> = Vec::new();
    for p in placed {
        if p.word_start || words.is_empty() {
            words.push(vec![p]);
        } else if let Some(w) = words.last_mut() {
            w.push(p);
        }
    }
    words
        .into_iter()
        .map(|syllables| {
            let word: String = syllables.iter().map(|p| p.text.as_str()).collect();
            let phones = dict::pronounce(&word).0;
            let stresses: Vec<u8> = phones.iter().filter_map(|p| p.stress).collect();
            let primary = stresses.iter().position(|&s| s == 1).unwrap_or(0);
            let n = syllables.len().max(1);
            let stressed = if stresses.len() == n {
                primary
            } else {
                (primary * n / stresses.len().max(1)).min(n - 1)
            };
            SungWord {
                word,
                syllables,
                stressed,
            }
        })
        .collect()
}

/// How the stressed syllables sit on the melody (FR-128's prosody): of the words of two or more
/// syllables, how many put their stress on a strong position — a strong beat (beat one, and the
/// middle of a four-beat bar), a note longer than the melody's average, or a peak of the melody
/// line — and the words that do not.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Prosody {
    pub words: u16,
    pub strong: u16,
    /// The words whose stress falls weak: the word and its bar (from 0).
    pub weak: Vec<(String, u16)>,
}

impl Prosody {
    /// The share on strong positions, per cent (100 with nothing to measure).
    pub fn percent(&self) -> u8 {
        if self.words == 0 {
            100
        } else {
            (u32::from(self.strong) * 100 / u32::from(self.words)) as u8
        }
    }
}

/// The prosody of `placed` over the melody's notes (`pitch_at` gives each syllable's pitch), in
/// `meter`.
pub fn prosody(
    placed: &[Placed],
    pitch_at: impl Fn(u32) -> Option<u8>,
    meter: (u8, u8),
) -> Prosody {
    let bar = crate::model::bar_ticks(meter);
    let beat = crate::model::beat_ticks(meter);
    let mean = if placed.is_empty() {
        0
    } else {
        placed.iter().map(|p| p.end_tick - p.tick).sum::<u32>() / placed.len() as u32
    };
    let strong_beat = |tick: u32| {
        let at = tick % bar;
        at == 0 || (meter.0 == 4 && at == 2 * beat) || (meter == (6, 8) && at == bar / 2)
    };
    let mut out = Prosody::default();
    for w in &sung_words(placed) {
        if w.syllables.len() < 2 {
            continue;
        }
        let s = w.syllables[w.stressed];
        let pitch = pitch_at(s.note_id);
        let neighbours: Vec<u8> = w
            .syllables
            .iter()
            .filter(|p| p.note_id != s.note_id)
            .filter_map(|p| pitch_at(p.note_id))
            .collect();
        let peak =
            pitch.is_some_and(|p| !neighbours.is_empty() && neighbours.iter().all(|&n| p > n));
        let long = s.end_tick - s.tick > mean;
        out.words += 1;
        if strong_beat(s.tick) || long || peak {
            out.strong += 1;
        } else {
            out.weak.push((w.word.clone(), s.line));
        }
    }
    out
}

/// A bar of a rap's flow on the sixteenth grid (FR-130).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FlowBar {
    pub bar: u16,
    /// Each syllable's sixteenth (0–15 in 4/4) and its text.
    pub cells: Vec<(u16, String)>,
    pub syllables: u16,
    /// The bar's last syllable falls on beat four.
    pub ends_on_four: bool,
}

/// The flow of the syllables placed in bars `from..to`.
///
/// Each syllable is in the bar [`grid_cell`] puts it in — ⛔ R3: one in a bar's last 32nd is on
/// the next bar's downbeat, in that bar's run.
pub fn flow(placed: &[Placed], meter: (u8, u8), from: u16, to: u16) -> Vec<FlowBar> {
    let bar = crate::model::bar_ticks(meter).max(1);
    let beat = crate::model::beat_ticks(meter);
    // The syllables are in tick order, as fitted, and `grid_cell`'s bar never goes back as the
    // tick goes on: each bar's are one run of them.
    let at = |b: u16| placed.partition_point(|p| grid_cell(p.tick, bar).0 < u32::from(b));
    (from..to)
        .map(|b| {
            let here = &placed[at(b)..at(b.saturating_add(1))];
            let cells = here
                .iter()
                .map(|p| (grid_cell(p.tick, bar).1 as u16, p.text.clone()))
                .collect();
            let last_beat = bar.saturating_sub(beat);
            // ⚠ From this bar's top: a syllable carried in from the bar before is on its
            // downbeat, not on its four.
            let top = u32::from(b) * bar;
            FlowBar {
                bar: b,
                cells,
                syllables: here.len() as u16,
                ends_on_four: here
                    .last()
                    .and_then(|p| p.tick.checked_sub(top))
                    .is_some_and(|into| into >= last_beat),
            }
        })
        .collect()
}

/// ⛔⛔ **The flow grid's bar and cell for `tick`** — the sixteenth of its bar (`bar` ticks
/// long) it is nearest (0–15 in 4/4), and the bar that is.
///
/// ⛔ R3, the M4 code review (398.2, 2026-11-02): a tick nearer the next bar's downbeat than its
/// own bar's last sixteenth — its last 32nd, 3780 of a 4/4 bar at PPQ 960 — rounded to cell 16
/// of 16, a cell no grid draws, so the syllable vanished from the flow and from *Rap it*. ⚠ It
/// carries into the next bar's cell 0, where it is heard. The cells a bar holds are the page's
/// (`cellsPerBar`): its sixteenths, rounded.
pub fn grid_cell(tick: u32, bar: u32) -> (u32, u32) {
    let sixteenth = PPQ / 4;
    let bar = bar.max(1);
    let cells = ((bar + sixteenth / 2) / sixteenth).max(1);
    let at = (tick % bar + sixteenth / 2) / sixteenth;
    if at >= cells {
        (tick / bar + 1, 0)
    } else {
        (tick / bar, at)
    }
}

/// How far, on average, `onsets` (ticks) sit from the sixteenth grid, in ms at `bpm`: positive
/// behind the grid, negative ahead of it (the pocket, FR-130).
pub fn pocket(onsets: &[u32], bpm: f32) -> (f32, f32) {
    if onsets.is_empty() || bpm <= 0.0 {
        return (0.0, 0.0);
    }
    let sixteenth = f64::from(PPQ / 4);
    let ms_per_tick = 60_000.0 / f64::from(bpm) / f64::from(PPQ);
    let offsets: Vec<f64> = onsets
        .iter()
        .map(|&t| {
            let t = f64::from(t);
            (t - (t / sixteenth).round() * sixteenth) * ms_per_tick
        })
        .collect();
    let n = offsets.len() as f64;
    let mean = offsets.iter().sum::<f64>() / n;
    let mean_abs = offsets.iter().map(|o| o.abs()).sum::<f64>() / n;
    (mean as f32, mean_abs as f32)
}

/// A rapped take timed against the placed syllables (FR-161).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rapped {
    /// Each placed syllable's offset, ms (late positive): `None` where nothing was heard for it.
    pub offsets: Vec<Option<f32>>,
    /// The pocket the onsets matched to a syllable sit in, as [`pocket`] reads it: their mean
    /// offset from the sixteenth grid and their mean distance from it (ms).
    pub lean: f32,
    pub off: f32,
    /// How many syllables an onset was heard for.
    pub matched: usize,
}

/// A rapped take's onsets (`heard`, ticks, in the order heard) matched in order to the placed
/// syllables' onsets (`placed`, ticks, in order) at `bpm` (FR-161): each syllable takes the
/// nearest onset after the last one taken that falls within its reach — up to a sixteenth, and
/// never past halfway to its neighbour; an onset nothing reaches (a breath, an ad-lib) is left
/// over, a syllable no onset reaches is unheard.
pub fn pocket_against(placed: &[u32], heard: &[u32], bpm: f32) -> Rapped {
    if bpm <= 0.0 {
        return Rapped {
            offsets: vec![None; placed.len()],
            ..Rapped::default()
        };
    }
    let sixteenth = i64::from(PPQ / 4);
    let ms_per_tick = crate::model::ms_per_tick(bpm);
    let mut offsets = Vec::with_capacity(placed.len());
    let mut taken = Vec::new();
    let mut next = 0;
    for (i, &at) in placed.iter().enumerate() {
        let at = i64::from(at);
        let gap = |other: Option<&u32>| other.map_or(sixteenth, |&o| (at - i64::from(o)).abs() / 2);
        let before = sixteenth.min(gap(i.checked_sub(1).and_then(|j| placed.get(j))));
        let after = sixteenth.min(gap(placed.get(i + 1)));
        let reach = |h: u32| {
            let d = i64::from(h) - at;
            -before <= d && d <= after
        };
        // The onsets are in time order: past the first beyond its reach, none is in it.
        let best = heard[next.min(heard.len())..]
            .iter()
            .take_while(|&&h| i64::from(h) - at <= after)
            .enumerate()
            .filter(|(_, h)| reach(**h))
            .min_by_key(|(_, h)| (i64::from(**h) - at).abs());
        match best {
            Some((k, h)) => {
                let h = *h;
                next += k + 1;
                taken.push(h);
                #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
                offsets.push(Some(((i64::from(h) - at) as f64 * ms_per_tick) as f32));
            }
            None => offsets.push(None),
        }
    }
    let (lean, off) = pocket(&taken, bpm);
    Rapped {
        offsets,
        lean,
        off,
        matched: taken.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str) -> Line {
        Line {
            first_bar: 0,
            last_bar: 0,
            text: text.into(),
        }
    }

    #[test]
    fn rhymes_are_told_apart_by_their_sounds() {
        assert_eq!(rhyme("light", "night"), Some(Rhyme::Perfect));
        assert_eq!(rhyme("cat", "cap"), Some(Rhyme::Family));
        assert_eq!(rhyme("free", "freed"), Some(Rhyme::Additive));
        assert_eq!(rhyme("freed", "free"), Some(Rhyme::Subtractive));
        assert_eq!(rhyme("lake", "fade"), Some(Rhyme::Assonance));
        assert_eq!(rhyme("pressed", "lost"), Some(Rhyme::Consonance));
        assert_eq!(rhyme("light", "light"), None);
        assert_eq!(rhyme("table", "orange"), None);
    }

    #[test]
    fn a_section_is_labelled_by_its_scheme() {
        let ab = [
            "The kettle starts to sing",
            "the window holds the light",
            "I hear the doorbell ring",
            "and then it's late at night",
        ];
        assert_eq!(scheme(&ab.map(line)), "ABAB");
        let aabb = [
            "Morning on the train",
            "faces in the rain",
            "nobody looks up",
            "coffee in a cup",
        ];
        assert_eq!(scheme(&aabb.map(line)), "AABB");
        let xaxa = [
            "Somewhere past the station",
            "the streetlights hum and blink",
            "a dog barks at the traffic",
            "and nobody stops to think",
        ];
        assert_eq!(scheme(&xaxa.map(line)), "XAXA");
    }

    #[test]
    fn lines_run_over_bars_only_where_the_section_marks_its_ends() {
        let words = "Walking down the\nstreet tonight,\nwatching all the\ncity lights.";
        let l = lines(words, 0, 4);
        assert_eq!(l.len(), 2);
        assert_eq!((l[0].first_bar, l[0].last_bar), (0, 1));
        assert_eq!(l[1].last_word().as_deref(), Some("lights"));
        let unmarked = lines("one\ntwo\nthree", 0, 3);
        assert_eq!(unmarked.len(), 3);
    }

    #[test]
    fn stock_phrases_and_pairs_are_found_and_the_person_counted() {
        let l = [
            "You set me free",
            "you broke your heart",
            "now you're falling apart",
        ]
        .map(line);
        let found: Vec<String> = cliches(&l).into_iter().map(|s| s.phrase).collect();
        assert!(found.contains(&"set me free".to_string()));
        assert!(found.contains(&"falling apart".to_string()));
        assert!(found.contains(&"heart / apart".to_string()));
        assert_eq!(person(&l), Some(Person::Second));
        assert_eq!(
            person(&["Rain on the road".to_string()].map(|t| line(&t))),
            None
        );
    }

    #[test]
    fn multisyllabic_rhymes_share_their_last_vowels() {
        let l = ["I keep it in the station", "with a little bit of patience"].map(line);
        assert!(shared_vowels(&l[0].words(), &l[1].words()) >= 2);
        assert_eq!(multis(&l), 1);
    }

    #[test]
    fn the_pocket_reads_ahead_and_behind() {
        // At 90 BPM a tick is 60000 / 90 / 960 ms; 30 ticks late on every onset.
        let late: Vec<u32> = (0..8).map(|i| i * 240 + 30).collect();
        let (mean, abs) = pocket(&late, 90.0);
        assert!(mean > 0.0 && (abs - mean).abs() < 0.01);
        let early: Vec<u32> = (1..8).map(|i| i * 240 - 20).collect();
        assert!(pocket(&early, 90.0).0 < 0.0);
    }

    /// A tick's length at 90 BPM, ms.
    const MS: f32 = 60_000.0 / 90.0 / 960.0;

    #[test]
    fn a_rapped_take_is_timed_against_its_placed_syllables() {
        // Eight sixteenths, each rapped 30 ticks late.
        let placed: Vec<u32> = (0..8).map(|i| i * 240).collect();
        let heard: Vec<u32> = placed.iter().map(|t| t + 30).collect();
        let r = pocket_against(&placed, &heard, 90.0);
        assert_eq!(r.matched, 8);
        for o in &r.offsets {
            assert!((o.unwrap() - 30.0 * MS).abs() < 0.01, "{o:?}");
        }
        assert!((r.lean - 30.0 * MS).abs() < 0.01 && (r.off - r.lean).abs() < 0.01);
        // The same as the grid's pocket of what was heard.
        assert_eq!((r.lean, r.off), pocket(&heard, 90.0));
    }

    #[test]
    fn a_rapped_take_leaves_out_breaths_and_marks_what_was_not_heard() {
        let placed = [0, 240, 480, 720, 960];
        // An ad-lib before the first, the third syllable dropped, one early by 20 ticks.
        let heard = [0, 100, 250, 700, 960];
        let r = pocket_against(&placed, &heard, 90.0);
        let ticks: Vec<Option<i32>> = r
            .offsets
            .iter()
            .map(|o| o.map(|ms| (ms / MS).round() as i32))
            .collect();
        assert_eq!(
            ticks,
            [Some(0), Some(10), None, Some(-20), Some(0)],
            "the onset at 100 is nobody's"
        );
        assert_eq!(r.matched, 4);
    }

    /// ⛔⛔ **A SYLLABLE IN A BAR'S LAST 32ND IS ON THE NEXT BAR'S DOWNBEAT** —
    /// R3, the M4 code review (398.2, 2026-11-02). ▶ Rounded to the nearest
    /// sixteenth inside its own bar, tick 3780 of a 4/4 bar was cell 16 of 16:
    /// a cell no grid draws, so the syllable vanished from the flow.
    #[test]
    fn a_syllable_in_a_bars_last_32nd_carries_to_the_next_downbeat() {
        let bar = crate::model::bar_ticks((4, 4));
        assert_eq!(bar, 3840);
        let at = |tick: u32, text: &str| Placed {
            text: text.into(),
            note_id: 0,
            tick,
            end_tick: tick + 60,
            word_start: true,
            hyphen: false,
            held: false,
            line: 0,
        };
        let placed = [at(3600, "on"), at(3780, "time")];
        let grid = flow(&placed, (4, 4), 0, 2);
        assert_eq!(grid[0].cells, vec![(15, "on".to_owned())]);
        assert_eq!(
            grid[1].cells,
            vec![(0, "time".to_owned())],
            "⛔⛔ the syllable at tick 3780 fell off the grid"
        );
        assert_eq!((grid[0].syllables, grid[1].syllables), (1, 1));
        // ⚠ The bar it left still ends on four; the one it carried into does not.
        assert!(grid[0].ends_on_four && !grid[1].ends_on_four);
        // ⚠ And no tick of any bar lands past the cells the grid draws: each is in its own bar,
        // or on the next one's downbeat.
        for meter in [(4, 4), (3, 4), (7, 8), (5, 16), (7, 32)] {
            let bar = crate::model::bar_ticks(meter);
            let beats = u32::from(meter.0) * 16;
            let cells = ((beats + u32::from(meter.1) / 2) / u32::from(meter.1)).max(1);
            for tick in 0..3 * bar {
                let (on, cell) = grid_cell(tick, bar);
                assert!(
                    cell < cells,
                    "{meter:?} tick {tick}: cell {cell} of {cells}"
                );
                assert!(
                    on == tick / bar || (on == tick / bar + 1 && cell == 0),
                    "{meter:?} tick {tick}: bar {on}"
                );
            }
        }
    }

    #[test]
    fn a_rapped_take_never_takes_an_onset_twice_or_out_of_order() {
        // Two syllables close together and one onset between them: the first takes it.
        let r = pocket_against(&[0, 120], &[50], 90.0);
        assert_eq!(r.matched, 1);
        assert!(r.offsets[0].is_some() && r.offsets[1].is_none());
        // Nothing heard: every syllable unheard, no pocket.
        let silent = pocket_against(&[0, 240], &[], 90.0);
        assert_eq!(silent.offsets, [None, None]);
        assert_eq!((silent.lean, silent.off, silent.matched), (0.0, 0.0, 0));
    }
}
