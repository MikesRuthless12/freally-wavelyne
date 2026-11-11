//! ⛔⛔ **`song_craft`: THE HIT-READINESS GRADE, READ FROM ANY ARRANGEMENT** —
//! TASK-364 (kept, owner 2026-10-28).
//!
//! Handscore graded the song its Song view held: A to F and out of 100, twelve
//! songwriting rules of thumb, each with its weight, what it measured and what
//! it aims for (`wavelyne_score::grade`). ⛔ **The grade is an analysis, never
//! a generation**: nothing here writes a note, and nothing is trained on charts
//! — it is never a chance or a prediction (`src/score/components/Grade/
//! grade.test.ts` holds every string of it to that).
//!
//! Wavelyne has no Song view: Song Mode stays in MIDI Master and its songs are
//! dragged in (TASK-361C). So the grade reads **the arrangement itself**, built
//! here into the `SongDoc` the grade takes, by these rules:
//!
//! 1. **The parts are the stage's** (`score::stage`, rule 1 and 2): the first
//!    four MIDI tracks that hold a note as Chords, Melody, Counter and Bass, and
//!    the first drum kit as the drums — one mapping, never a second. ⚠ The kind
//!    is a slot: the answer names each part's track, so the page can say which
//!    track the melody checks read.
//! 2. **The sections are the project's markers** — the whole-song drop
//!    (TASK-361C) lands Song Mode's sections as markers, and a producer places
//!    their own. ⛔ **Each marker opens a section at the bar line nearest it**
//!    (half a bar rounds later) **that runs to the next one, or to the song's
//!    end** (the bar its last note ends in). A marker with no name, or at or past
//!    the song's end, opens nothing; of two in one bar the first names it. The
//!    bars before the first marker are in no section, and nothing in them is
//!    graded.
//! 3. **A section's kind is its marker's name** ([`named`]), ⛔ **in any of
//!    the 18 languages Wavelyne speaks** (TASK-364A, owner 2026-10-30: *"for
//!    this all languages"*): the first name in it, case-blind, that Handscore's
//!    song model or its arrangement course names — *intro*, *verse*,
//!    *pre-chorus* (and a *build*), *hook* or *chorus* (and a *drop*), *bridge*
//!    (and a *breakdown*), *outro* — in the words of the table beside this file
//!    ([`SECTION_NAMES`]). `Verse 2`, `FINAL CHORUS`, `Pre Chorus`,
//!    `Estribillo`, `Refrain`, `Ritornello` and `サビ` are read so. ⚠ **A name it
//!    does not know is a kind of its own** on the page; the shared song model
//!    has six kinds and no seventh, so for the checks it counts with the
//!    bridges ([`UNKNOWN`]) — neither a verse nor a hook, which is the one
//!    reading that claims nothing about it.
//! 4. **A section's clip of a part is what that part plays inside it**, cut at
//!    the section's edges. ⛔ Two sections whose part plays exactly the same
//!    notes **share one clip**, as a pattern placed twice does — that is what
//!    the *repetition and variety* check counts as a clip coming back.
//! 5. **The words are the Lyric Lane's**: the newest sheet of the melody's
//!    track, else of the first track in the arrangement that has one. ⚠
//!    Handscore's words are *a line to a bar*, so each lyric line is read in the
//!    bar it starts in.
//! 6. **The title is the project's name.**
//! 7. ⛔ **No style tempo range**: Wavelyne keeps none, so the tempo check is
//!    *not graded* and says so (`Missing::NoStyle`), and its weight is left out
//!    of the score.
//!
//! ⛔ **The same project always gets the same grade**: every rule above is a
//! pure function of the project, and the grade is one of the song.
//!
//! # The drops, as suggestions (Handscore's PRD FR-185, never built there)
//!
//! Read from the sections' energy (`song::craft::measure`, 1 to 5) and the
//! arrangement course's own definitions (*"a drop is a Hook named 'Drop'"*,
//! *"the drop is the full groove coming back, the bass most of all"*, *"a
//! drop-out: a beat or two of silence just before the hook, so it lands
//! harder"*). Each is advice; ⛔ **nothing is applied** — the bridge only reads.
//!
//! - **The big drop** ([`BigDrop`]): the section named *Drop* (in any language
//!   the table names one: *Дроп*, *ドロップ*, *드롭*), or else the hook
//!   that rises most in energy from the section before it (the first on a tie,
//!   one level at least) — and what would make it one: the drums and the bass
//!   in, the melody out.
//! - **The drop-outs** ([`DropOut`]): before each hook that follows another
//!   section, whether its last beat is silent, and where the beat of silence
//!   would go.
//! - **A part sitting out** (`sitsOut`): the course's *drop-out* check — a part
//!   that rests a section between two it plays in.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::sync::OnceLock;

use wavelyne_project::project::{Marker, Project};
use wavelyne_score::drums::{lane_of, Lane};
use wavelyne_score::grade::{grade, Grade};
use wavelyne_score::model::{bar_ticks, beat_ticks, Arrangement, Origin, PlayedNote, Voicing};
use wavelyne_score::parts::{engine_part, lane};
use wavelyne_score::song::craft::{self as song_craft, Measure};
use wavelyne_score::song::fill::MAX_CLIP_BARS;
use wavelyne_score::song::{
    part_word, SectionKind, Song, SongDoc, SongPart, MAX_TITLE, MAX_WORDS_BYTES,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::registry::Reading;
use super::stage::{stage_of, Stage, With};
use super::wire::{keys, no_args, BridgeError};

/// ⚠ **The kind a name the grade does not know is counted as** — see the
/// module's rule 3: neither a verse nor a hook.
const UNKNOWN: SectionKind = SectionKind::Bridge;

/// Why a song has no grade.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Ungraded {
    /// No MIDI track holds a note, and no kit a hit.
    NoNotes,
    /// No marker opens a section inside the song.
    NoSections,
    /// A section is longer than a clip may be ([`MAX_CLIP_BARS`]).
    LongSection,
    /// The song is past what the stage reads: its sections, bars or notes.
    TooBig,
}

/// ⛔ **The answer**: the grade, or why there is none, and what it was read from.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Craft {
    /// The grade, or `None` with [`Self::ungraded`] saying why.
    grade: Option<Grade>,
    ungraded: Option<Ungraded>,
    /// The section past [`MAX_CLIP_BARS`], by name, when that is why.
    long: Option<String>,
    /// The bars before the first section, which nothing grades.
    before: u32,
    sections: Vec<SectionRead>,
    /// Which track each part was read from.
    parts: Vec<PartRead>,
    /// The track whose lyric sheet the words came from.
    words: Option<String>,
    /// The song's title: the project's name.
    title: Option<String>,
    drop: Option<BigDrop>,
    drop_outs: Vec<DropOut>,
    /// Whether a part sits out a section between two it plays in.
    sits_out: Option<bool>,
}

impl Craft {
    /// Nothing to read, and why.
    fn ungraded(why: Ungraded) -> Self {
        Self {
            grade: None,
            ungraded: Some(why),
            long: None,
            before: 0,
            sections: Vec::new(),
            parts: Vec::new(),
            words: None,
            title: None,
            drop: None,
            drop_outs: Vec::new(),
            sits_out: None,
        }
    }
}

/// ⛔ **One section the markers open** (rule 2), as the grade read it — and
/// what the song, the big drop and the drop-outs are built from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct SectionRead {
    /// Its marker's name.
    name: String,
    kind: SectionKind,
    /// Whether the name is one the grade knows ([`named`]).
    known: bool,
    /// From 0.
    first_bar: u32,
    bars: u32,
    /// 1 to 5 against the song's other sections, once measured.
    energy: Option<u8>,
    /// ⚠ **Its name names a drop**, in any language, and it is read as a hook
    /// — the big drop's *"the section named Drop"* ([`named`]). Read with its kind, once; the page
    /// reads the drop from [`BigDrop::named`].
    #[serde(skip)]
    drop: bool,
}

/// One part, and the track it was read from.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PartRead {
    /// `chords`, `melody`, `counter`, `bass` or `drums`.
    part: &'static str,
    track: String,
}

/// ⛔ **Where the big drop goes**, and what would make it one.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct BigDrop {
    /// The section, by its place.
    section: usize,
    /// It is named *Drop* already.
    named: bool,
    /// The energy of the section before it, if there is one.
    from: Option<u8>,
    /// Its own.
    to: u8,
    /// The drums and the bass, where the song has them and this does not.
    bring_in: Vec<&'static str>,
    /// The melody, where it plays here.
    take_out: Vec<&'static str>,
}

/// ⛔ **A beat of silence before a hook**: there already, or where it would go.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct DropOut {
    /// The hook, by its place.
    before: usize,
    /// The bar the beat ends (the last of the section before), from 0.
    bar: u32,
    /// Nothing sounds in that beat.
    present: bool,
}

/// A note of a clip: `(start, length, pitch, velocity)` from the section's start.
type Hit = (u32, u32, u8, u8);

/// A clip's notes, lane by lane.
type Lanes = Vec<(Lane, Vec<Hit>)>;

/// ⛔ **What makes two clips one** (rule 4): the part, the length and every note.
type ClipKey = (SongPart, u32, Lanes);

/// The answer to `song_craft`.
pub(super) fn answer(reading: &Reading<'_>, args: Option<&Value>) -> Result<Value, BridgeError> {
    no_args("song_craft", args)?;
    let session = reading.session;
    serde_json::to_value(read(session.project(), session.serial())).map_err(|error| {
        BridgeError::new(keys::REFUSED)
            .with("command", "song_craft")
            .with("reason", error.to_string())
    })
}

/// ⛔ **The project read and graded** — the module's seven rules, in order.
fn read(project: &Project, serial: u64) -> Craft {
    let Some(stage) = stage_of(project, serial, With::Drums) else {
        return Craft::ungraded(Ungraded::NoNotes);
    };
    let arrangement = &stage.arrangement;
    let bar = bar_ticks(arrangement.time_sig);
    let song_bars = u32::from(arrangement.bars);
    let (before, sections) = sections_of(project.markers(), u64::from(bar), song_bars);
    let (words, words_from) = words_of(project, &stage, song_bars, u64::from(bar));
    let mut out = Craft {
        before,
        sections,
        parts: parts_of(&stage),
        words: words_from,
        title: title_of(project),
        ..Craft::ungraded(Ungraded::NoSections)
    };
    if out.sections.is_empty() {
        return out;
    }
    if let Some(long) = out
        .sections
        .iter()
        .find(|s| s.bars > u32::from(MAX_CLIP_BARS))
    {
        out.ungraded = Some(Ungraded::LongSection);
        out.long = Some(long.name.clone());
        return out;
    }
    let Ok(song) = song_of(arrangement, &out.sections) else {
        out.ungraded = Some(Ungraded::TooBig);
        return out;
    };
    let doc = SongDoc {
        song,
        origin: Origin::Hand,
        voicing: Voicing::Raw,
        words,
        title: out.title.clone(),
        versions: None,
    };
    // ⛔ The stage's own bounds first: past them its stage is `None`, and the
    // grade would read a song with no melody rather than say it is too big.
    if doc.check().is_err() {
        out.ungraded = Some(Ungraded::TooBig);
        return out;
    }
    out.ungraded = None;
    // ⛔ No range: the tempo check is not graded (rule 7).
    out.grade = grade(&doc, None);
    if let Some((_, measures)) = song_craft::measure(&doc) {
        for m in &measures {
            if let Some(section) = out.sections.get_mut(usize::from(m.index)) {
                section.energy = Some(m.energy);
            }
        }
        out.drop = drop_of(&out.sections, &measures);
        out.sits_out = Some(song_craft::drop_out(&measures));
    }
    out.drop_outs = drop_outs_of(arrangement, &out.sections);
    out
}

/// ⛔ **The arrangement as the song a lesson's making steps check** — TASK-402
/// (owner, 2026-11-04: *the Song view → the arrangement, its sections as its
/// markers*). The module's own rules, so a songwriting lesson's checks read
/// the scratch project exactly as the grade reads any project. `None` where the
/// grade would have no song: no notes, no section, a section past a clip, or
/// past the stage's bounds.
pub(super) fn song_doc(project: &Project) -> Option<SongDoc> {
    let stage = stage_of(project, 0, With::Drums)?;
    let arrangement = &stage.arrangement;
    let bar = bar_ticks(arrangement.time_sig);
    let song_bars = u32::from(arrangement.bars);
    let (_, sections) = sections_of(project.markers(), u64::from(bar), song_bars);
    if sections.is_empty() || sections.iter().any(|s| s.bars > u32::from(MAX_CLIP_BARS)) {
        return None;
    }
    let (words, _) = words_of(project, &stage, song_bars, u64::from(bar));
    let doc = SongDoc {
        song: song_of(arrangement, &sections).ok()?,
        origin: Origin::Hand,
        voicing: Voicing::Raw,
        words,
        title: title_of(project),
        versions: None,
    };
    doc.check().ok()?;
    Some(doc)
}

/// ⛔⛔ **THE NAMES A SECTION GOES BY, IN EVERY LANGUAGE WAVELYNE SPEAKS** —
/// TASK-364A, the module's rule 3.
///
/// Each language's six kinds start from the `score` catalogs' own words, the
/// ones the page shows (`song.kind.*`, `lessons.word.*`; the tests hold the two
/// together, so a translator who changes a word fails them until the table has
/// it), then the other names a songwriter in that language uses (*Coro*,
/// *Inciso*, *Cメロ*, *후렴*), then its names for a drop, a breakdown and a
/// build — the English words, in many.
///
/// ⚠ **JSON beside this file rather than a Rust table**, as `commands.json`
/// is: one list a language that a translator can read and correct, and the
/// page's own test of its hint (`src/score/section-names.test.ts`) reads the
/// same file.
///
/// ⛔ **Every name is read against every language**, never the reader's: the
/// grade is one of the song, and a project goes from one producer to another.
/// So a word may name one kind only, across all of them (a test holds it).
const SECTION_NAMES: &str = include_str!("section-names.json");

/// The table's shape.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SectionNames {
    /// What the file is, for a reader who opens it first.
    #[allow(dead_code)]
    about: String,
    /// Each language's names, by its locale code.
    languages: BTreeMap<String, Language>,
}

/// One language's names for each kind, lower case.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Language {
    intro: Vec<String>,
    verse: Vec<String>,
    pre_chorus: Vec<String>,
    /// ⛔ The engine's *"`chorus` is an alias for `hook`"*.
    hook: Vec<String>,
    bridge: Vec<String>,
    outro: Vec<String>,
    /// ⛔ The course's *"A drop is a Hook named 'Drop'"*.
    drop: Vec<String>,
    /// ⛔ The course's *"A breakdown is a Bridge named 'Breakdown'"*.
    breakdown: Vec<String>,
    /// ⛔ The course's *"A build is a Pre-Chorus named 'Build'"*.
    build: Vec<String>,
}

impl Language {
    /// Each list, the kind it names, and whether it names a drop.
    fn lists(&self) -> [(&[String], SectionKind, bool); 9] {
        [
            (self.intro.as_slice(), SectionKind::Intro, false),
            (self.verse.as_slice(), SectionKind::Verse, false),
            (self.pre_chorus.as_slice(), SectionKind::PreChorus, false),
            (self.hook.as_slice(), SectionKind::Hook, false),
            (self.bridge.as_slice(), SectionKind::Bridge, false),
            (self.outro.as_slice(), SectionKind::Outro, false),
            (self.drop.as_slice(), SectionKind::Hook, true),
            (self.breakdown.as_slice(), SectionKind::Bridge, false),
            (self.build.as_slice(), SectionKind::PreChorus, false),
        ]
    }
}

/// How a name is found in a marker's.
#[derive(Debug, PartialEq, Eq)]
enum Form {
    /// Word by word: `pre-chorus` is `pre` then `chorus`, and is found in
    /// `Pre Chorus 2`; `drop` is not found in `Raindrops`.
    Words(Vec<String>),
    /// ⚠ **Anywhere in it**: a script written without spaces (Japanese,
    /// Chinese) has no words to split a name into, and `大サビ` is a chorus.
    Run(String),
}

/// One name a section goes by, folded ([`fold`]).
#[derive(Debug)]
struct Name {
    form: Form,
    kind: SectionKind,
    /// It names a drop: the big drop's *"the section named Drop"*.
    drop: bool,
}

impl Name {
    /// `word` as the table writes it; `None` if it holds no word at all.
    fn of(word: &str, kind: SectionKind, drop: bool) -> Option<Self> {
        let folded = fold(word);
        let form = if folded.chars().any(unspaced) {
            Form::Run(folded)
        } else {
            let own: Vec<String> = words(&folded)
                .into_iter()
                .map(|(_, word)| word.to_owned())
                .collect();
            if own.is_empty() {
                return None;
            }
            Form::Words(own)
        };
        Some(Self { form, kind, drop })
    }

    /// Where it is first said in `folded`, whose words are `words`: the byte
    /// it starts at and the bytes it runs.
    fn in_name(&self, folded: &str, words: &[(usize, &str)]) -> Option<(usize, usize)> {
        match &self.form {
            Form::Run(run) => folded.find(run.as_str()).map(|at| (at, run.len())),
            Form::Words(own) => {
                let at = words.windows(own.len()).position(|these| {
                    these
                        .iter()
                        .map(|&(_, word)| word)
                        .eq(own.iter().map(String::as_str))
                })?;
                let (from, _) = words[at];
                let (last, word) = words[at + own.len() - 1];
                Some((from, last + word.len() - from))
            }
        }
    }
}

/// ⛔ **Every name the table holds, read once.**
///
/// ⚠ **An unreadable table is an empty one**, never a panic: every marker is
/// then a kind of its own, which claims nothing about it, and the table's own
/// tests fail loudly on the same file long before a build ships it.
fn names() -> &'static [Name] {
    static NAMES: OnceLock<Vec<Name>> = OnceLock::new();
    NAMES.get_or_init(|| {
        serde_json::from_str::<SectionNames>(SECTION_NAMES)
            .map(|table| {
                table
                    .languages
                    .values()
                    .flat_map(Language::lists)
                    .flat_map(|(words, kind, drop)| {
                        words
                            .iter()
                            .filter_map(move |word| Name::of(word, kind, drop))
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}

/// ⚠ **A combining mark is part of the word it sits on.** Devanagari's virama
/// and nukta (`प्री`, `मुखड़ा`) are marks, not letters, to `char::is_alphabetic`,
/// and a word split at them is not the word; nor is one split at an accent
/// typed apart from its letter, an Arabic vowel sign or a kana voicing mark.
/// The zero-width joiners sit inside a word too.
const MARKS: [RangeInclusive<char>; 9] = [
    '\u{0300}'..='\u{036F}',
    '\u{064B}'..='\u{065F}',
    '\u{0670}'..='\u{0670}',
    '\u{0900}'..='\u{0903}',
    '\u{093A}'..='\u{094F}',
    '\u{0951}'..='\u{0957}',
    '\u{0962}'..='\u{0963}',
    '\u{200C}'..='\u{200D}',
    '\u{3099}'..='\u{309A}',
];

/// Whether `c` belongs to a word: a letter, or a mark on one.
fn in_word(c: char) -> bool {
    c.is_alphabetic() || MARKS.iter().any(|marks| marks.contains(&c))
}

/// Whether `c` is of a script written without spaces: kana, and Han.
const fn unspaced(c: char) -> bool {
    matches!(
        c,
        '\u{3040}'..='\u{30FF}'
            | '\u{3400}'..='\u{4DBF}'
            | '\u{4E00}'..='\u{9FFF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{FF66}'..='\u{FF9F}'
    )
}

/// A name folded for reading: lower case; ⚠ Turkish's dotless `ı` and dotted
/// `İ` as the one `i`, since their capitals fold to the other's (`KITA` is
/// `kıta`, `GİRİŞ` is `giriş`); and full-width Latin, as a Japanese keyboard
/// types it (`Ａメロ`), as Latin.
fn fold(name: &str) -> String {
    name.chars()
        .flat_map(char::to_lowercase)
        .filter_map(|c| match c {
            'ı' => Some('i'),
            // The dot a lower-case `İ` keeps.
            '\u{0307}' => None,
            '\u{FF01}'..='\u{FF5E}' => char::from_u32(u32::from(c) - 0xFEE0),
            _ => Some(c),
        })
        .collect()
}

/// The words of a folded name — its runs of letters — and the byte each
/// starts at. ⚠ A number is not a word: `Chorus2` is `chorus`.
fn words(folded: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut from = None;
    for (at, c) in folded.char_indices() {
        match (in_word(c), from) {
            (true, None) => from = Some(at),
            (false, Some(start)) => {
                out.push((start, &folded[start..at]));
                from = None;
            }
            _ => {}
        }
    }
    if let Some(start) = from {
        out.push((start, &folded[start..]));
    }
    out
}

/// Every name of the table said in `name`: where it starts, the bytes it
/// runs, and which.
fn said(name: &str) -> Vec<(usize, usize, &'static Name)> {
    let folded = fold(name);
    let words = words(&folded);
    names()
        .iter()
        .filter_map(|known| {
            known
                .in_name(&folded, &words)
                .map(|(at, len)| (at, len, known))
        })
        .collect()
}

/// ⛔ **What a marker's name says: its section kind, and whether it names a
/// drop** — read once, from one pass over the table.
///
/// - **The kind** — rule 3: the first name in it the table knows, in any
///   language, or `None`. ⚠ Of two that start together the longer is the one,
///   so a pre-chorus is never read as the hook inside its name — though
///   `Pre-Chorus`, `Pre-estribillo`, `ما قبل اللازمة` and `预副歌` start before
///   their hooks anyway.
/// - ⛔ **A drop**, anywhere in a name read as a hook, in any language — the
///   big drop's *"the section named Drop"*, and the course's *"a drop is a
///   Hook named 'Drop'"*. ▶ `/code-review`, Phase M2 (A2-4): any drop word in
///   any name used to count, so *Build to Drop* was a pre-chorus that was the
///   big drop, and the advice named the build. ⚠ So a name read as anything
///   else names no drop, and a *Pre-Drop* is a build (the table says so).
fn named(name: &str) -> (Option<SectionKind>, bool) {
    let said = said(name);
    let kind = said
        .iter()
        .min_by_key(|&&(at, len, _)| (at, Reverse(len)))
        .map(|&(_, _, known)| known.kind);
    let drop = kind == Some(SectionKind::Hook) && said.iter().any(|&(_, _, known)| known.drop);
    (kind, drop)
}

/// ⛔ **The markers that open sections** — rule 2's reading, the one the
/// grade and the Lyric Lane's checks (`score::lyrics`) both take: a NAMED
/// marker, its name trimmed — one with no name opens nothing — in time order,
/// ⚠ stably, so two markers on one tick keep their order.
pub(super) fn section_marks(markers: &[Marker]) -> Vec<(u64, &str)> {
    let mut sorted: Vec<&Marker> = markers.iter().collect();
    sorted.sort_by_key(|marker| marker.tick);
    sorted
        .into_iter()
        .filter_map(|marker| {
            let name = marker.name.trim();
            (!name.is_empty()).then_some((marker.tick, name))
        })
        .collect()
}

/// ⛔ **The sections the markers open** — rule 2 — and the bars before the
/// first, in a song `song_bars` long of `bar` ticks a bar.
fn sections_of(markers: &[Marker], bar: u64, song_bars: u32) -> (u32, Vec<SectionRead>) {
    let bar = bar.max(1);
    let mut opens: Vec<(u32, &str)> = Vec::new();
    for (tick, name) in section_marks(markers) {
        // The bar line nearest the marker; half a bar rounds later.
        let Ok(at) = u32::try_from(tick.saturating_add(bar / 2) / bar) else {
            continue;
        };
        if at >= song_bars || opens.last().is_some_and(|&(last, _)| last == at) {
            continue;
        }
        opens.push((at, name));
    }
    let before = opens.first().map_or(song_bars, |&(at, _)| at);
    let marked = opens
        .iter()
        .enumerate()
        .map(|(i, &(at, name))| {
            let end = opens.get(i + 1).map_or(song_bars, |&(next, _)| next);
            let (kind, drop) = named(name);
            SectionRead {
                name: name.to_owned(),
                kind: kind.unwrap_or(UNKNOWN),
                known: kind.is_some(),
                first_bar: at,
                bars: end - at,
                energy: None,
                drop,
            }
        })
        .collect();
    (before, marked)
}

/// Each part's track, and the kit's — each part by the shared engine's own
/// word for it (`song::part_word`, the one a clip's id is spelled with).
fn parts_of(stage: &Stage<'_>) -> Vec<PartRead> {
    let parts = stage
        .arrangement
        .parts
        .iter()
        .zip(&stage.part_tracks)
        .map(|(part, track)| PartRead {
            part: part_word(engine_part(part.kind)),
            track: track.name.clone(),
        });
    let drums = stage.drum_track.map(|track| PartRead {
        part: part_word(SongPart::Drums),
        track: track.name.clone(),
    });
    parts.chain(drums).collect()
}

/// `notes` starting inside `from..to`, from `from`, none ringing past `to`.
fn cut(notes: &[PlayedNote], from: u32, to: u32) -> Vec<Hit> {
    notes
        .iter()
        .filter(|n| n.start_tick >= from && n.start_tick < to)
        .map(|n| {
            (
                n.start_tick - from,
                n.len_ticks.min(to - n.start_tick).max(1),
                n.pitch,
                n.vel,
            )
        })
        .collect()
}

/// ⛔ **The arrangement as the shared song** — rule 4: a section a marker, a
/// clip a part a section, one clip for two sections that play the same notes.
///
/// ⚠ Written as the engine's own JSON and read back by its own `Deserialize`,
/// as `wavelyne_score::song::fill` writes a clip: this crate reaches the
/// engine's types only through `wavelyne-score`, which re-exports the song but
/// not its sections.
fn song_of(a: &Arrangement, sections: &[SectionRead]) -> Result<Song, String> {
    let bar = bar_ticks(a.time_sig);
    let mut patterns: BTreeMap<String, Value> = BTreeMap::new();
    let mut seen: BTreeMap<ClipKey, String> = BTreeMap::new();
    let mut clip = |part: SongPart, bars: u32, lanes: Lanes| -> String {
        let key = (part, bars, lanes);
        if let Some(id) = seen.get(&key) {
            return id.clone();
        }
        let id = format!("{}-{}", part_word(part), seen.len() + 1);
        let lanes: Vec<Value> = key
            .2
            .iter()
            .map(|(lane, hits)| {
                let notes: Vec<Value> = hits
                    .iter()
                    .map(|&(start, len, pitch, vel)| {
                        json!({ "startTick": start, "lenTicks": len, "pitch": pitch, "vel": vel })
                    })
                    .collect();
                json!({ "lane": lane, "notes": notes })
            })
            .collect();
        patterns.insert(
            id.clone(),
            json!({
                "id": id,
                "part": part,
                "artistId": "",
                "seed": "0",
                "songSeed": "0",
                "bars": bars,
                "bpm": a.bpm,
                "timeSigNum": a.time_sig.0,
                "timeSigDen": a.time_sig.1,
                "keyRoot": a.key_root,
                "scale": a.scale,
                "lanes": lanes,
                "ppq": a.ppq,
            }),
        );
        seen.insert(key, id.clone());
        id
    };
    let mut rows = Vec::with_capacity(sections.len());
    for s in sections {
        let from = s.first_bar.saturating_mul(bar);
        let to = s.first_bar.saturating_add(s.bars).saturating_mul(bar);
        let mut refs: BTreeMap<SongPart, Value> = BTreeMap::new();
        for part in &a.parts {
            let hits = cut(&part.notes, from, to);
            if !hits.is_empty() {
                let id = clip(
                    engine_part(part.kind),
                    s.bars,
                    vec![(lane(part.kind), hits)],
                );
                refs.insert(engine_part(part.kind), json!({ "patternId": id }));
            }
        }
        if let Some(drums) = &a.drums {
            // ⚠ Each hit on its General MIDI voice's lane; a note no lane is
            // (`drums::lane_of`) is off the kit and left out.
            let mut lanes: BTreeMap<Lane, Vec<Hit>> = BTreeMap::new();
            for hit in cut(&drums.notes, from, to) {
                if let Some(lane) = lane_of(hit.2) {
                    lanes.entry(lane).or_default().push(hit);
                }
            }
            if !lanes.is_empty() {
                let id = clip(SongPart::Drums, s.bars, lanes.into_iter().collect());
                refs.insert(SongPart::Drums, json!({ "patternId": id }));
            }
        }
        rows.push(json!({
            "type": s.kind,
            "startBar": s.first_bar,
            "bars": s.bars,
            "patterns": refs,
            "dropOutBeats": 0,
            "decay": false,
            "markers": [s.name],
        }));
    }
    serde_json::from_value(json!({
        "id": "wavelyne",
        "artistId": "",
        "seed": "0",
        "bpm": a.bpm,
        "keyRoot": a.key_root,
        "scale": a.scale,
        "sections": rows,
        "timeSigNum": a.time_sig.0,
        "timeSigDen": a.time_sig.1,
        "patterns": patterns,
        "ppq": a.ppq,
    }))
    .map_err(|error| error.to_string())
}

/// ⛔ **The words** — rule 5 — and the track whose sheet they are.
fn words_of(
    project: &Project,
    stage: &Stage<'_>,
    bars: u32,
    bar: u64,
) -> (Option<String>, Option<String>) {
    let melody = stage.part_tracks.get(1).copied();
    let Some((track, sheet)) = melody
        .into_iter()
        .chain(project.tracks())
        .find_map(|track| {
            project
                .lyrics_for(track.id)
                .filter(|sheet| !sheet.lines.is_empty())
                .map(|sheet| (track, sheet))
        })
    else {
        return (None, None);
    };
    let mut lines = vec![String::new(); usize::try_from(bars).unwrap_or(0)];
    for line in &sheet.lines {
        let text = line.text.replace(['\r', '\n'], " ");
        let text = text.trim();
        let at = usize::try_from(line.start_tick / bar.max(1)).ok();
        let Some(slot) = at.and_then(|at| lines.get_mut(at)) else {
            continue;
        };
        if text.is_empty() {
            continue;
        }
        if !slot.is_empty() {
            slot.push(' ');
        }
        slot.push_str(text);
    }
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    if lines.is_empty() {
        return (None, None);
    }
    (
        Some(within_bound(lines.join("\n"))),
        Some(track.name.clone()),
    )
}

/// ⛔ **The words inside the song's own bound** ([`MAX_WORDS_BYTES`]), cut
/// after the last whole line that fits.
///
/// ▶ `/code-review`, Phase M2 (A2-1): the cut sliced the `String` at the
/// bound — `words[..MAX_WORDS_BYTES]` — and the bound is a count of bytes, so in
/// kana, Hangul or Devanagari it fell inside a character as often as not. The
/// slice panicked inside the session lock and poisoned it: every command after
/// it, Save included, failed until the app was restarted. ⚠ So the line's end
/// is looked for in the BYTES: `\n` is one byte that is never part of another
/// character, so wherever it is found is a character boundary.
fn within_bound(mut words: String) -> String {
    if words.len() > MAX_WORDS_BYTES {
        // ⚠ Up to and including the bound: a line ending on it fits whole.
        let end = words.as_bytes()[..=MAX_WORDS_BYTES]
            .iter()
            .rposition(|&byte| byte == b'\n')
            // ⚠ No line ends inside the bound: every lyric line that starts in
            // one bar joins that bar's, so a first line can pass it alone. Cut
            // at the last character inside it rather than keep no words.
            .unwrap_or_else(|| words.floor_char_boundary(MAX_WORDS_BYTES));
        words.truncate(end);
    }
    words
}

/// The project's name as the song's title, inside its bound.
fn title_of(project: &Project) -> Option<String> {
    let name = project.name().trim();
    (!name.is_empty()).then(|| name.chars().take(MAX_TITLE).collect())
}

/// ⛔ **The big drop**: the section named *Drop*, or the hook that rises most
/// from the section before it.
fn drop_of(sections: &[SectionRead], measures: &[Measure]) -> Option<BigDrop> {
    let energy = |i: usize| measures.get(i).map(|m| m.energy);
    let named = sections.iter().position(|s| s.drop);
    let (at, named) = match named {
        Some(at) => (at, true),
        None => {
            let mut best: Option<(usize, i16)> = None;
            let hooks = sections
                .iter()
                .enumerate()
                .skip(1)
                .filter(|(_, s)| s.kind == SectionKind::Hook);
            for (i, _) in hooks {
                let (Some(now), Some(was)) = (energy(i), energy(i - 1)) else {
                    continue;
                };
                let rise = i16::from(now) - i16::from(was);
                if rise >= 1 && best.is_none_or(|(_, most)| rise > most) {
                    best = Some((i, rise));
                }
            }
            (best?.0, false)
        }
    };
    let here = measures.get(at)?;
    let anywhere = |part: &str| measures.iter().any(|m| m.parts.iter().any(|p| p == part));
    let plays = |part: &str| here.parts.iter().any(|p| p == part);
    Some(BigDrop {
        section: at,
        named,
        from: at.checked_sub(1).and_then(energy),
        to: here.energy,
        bring_in: ["drums", "bass"]
            .into_iter()
            .filter(|part| anywhere(part) && !plays(part))
            .collect(),
        take_out: ["melody"].into_iter().filter(|part| plays(part)).collect(),
    })
}

/// ⛔ **A beat of silence before each hook that follows another section.**
fn drop_outs_of(a: &Arrangement, sections: &[SectionRead]) -> Vec<DropOut> {
    let bar = bar_ticks(a.time_sig);
    let beat = beat_ticks(a.time_sig);
    let notes: Vec<&PlayedNote> = a
        .parts
        .iter()
        .flat_map(|p| &p.notes)
        .chain(a.drums.iter().flat_map(|d| &d.notes))
        .collect();
    (1..sections.len())
        .filter(|&i| sections[i].kind == SectionKind::Hook)
        .map(|i| {
            let end = sections[i].first_bar.saturating_mul(bar);
            let from = end.saturating_sub(beat);
            let sounding = notes
                .iter()
                .any(|n| n.start_tick < end && n.start_tick.saturating_add(n.len_ticks) > from);
            DropOut {
                before: i,
                bar: sections[i].first_bar - 1,
                present: !sounding,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const BAR: u64 = 3840;

    /// A marker's name as a section kind — [`named`]'s first half.
    fn kind_of(name: &str) -> Option<SectionKind> {
        named(name).0
    }

    /// Whether a name names a drop — [`named`]'s second half.
    fn names_a_drop(name: &str) -> bool {
        named(name).1
    }

    fn marker(tick: u64, name: &str) -> Marker {
        Marker {
            tick,
            name: name.to_owned(),
            color: 0,
            action: wavelyne_project::project::MarkerAction::None,
        }
    }

    #[test]
    fn a_markers_name_is_its_kind_case_blind_in_english_as_before() {
        for (name, kind) in [
            ("Intro", SectionKind::Intro),
            ("verse 2", SectionKind::Verse),
            ("VERSE", SectionKind::Verse),
            ("Pre-Chorus", SectionKind::PreChorus),
            ("pre chorus 1", SectionKind::PreChorus),
            ("PreChorus", SectionKind::PreChorus),
            ("Hook", SectionKind::Hook),
            ("Chorus2", SectionKind::Hook),
            ("Final Chorus", SectionKind::Hook),
            ("Bridge", SectionKind::Bridge),
            ("Outro", SectionKind::Outro),
            // The arrangement course's club names (its day 11).
            ("Build", SectionKind::PreChorus),
            ("Drop", SectionKind::Hook),
            ("Breakdown", SectionKind::Bridge),
            // Two markers on one tick, joined by the drop: the first word wins.
            ("Verse · Hook", SectionKind::Verse),
        ] {
            assert_eq!(kind_of(name), Some(kind), "{name}");
        }
        // ⚠ A name it does not know is its own kind — in any language.
        // (`Strophe` and `Estribillo` were here while the grade read English
        // only; TASK-364A reads them as the verse and the chorus they are.)
        for name in [
            "Section A",
            "Everything",
            "Interlude",
            "Solo",
            "Raindrops",
            "",
            "2",
        ] {
            assert_eq!(kind_of(name), None, "{name}");
        }
    }

    /// The table as checked in.
    fn table() -> SectionNames {
        serde_json::from_str(SECTION_NAMES).expect("section-names.json parses")
    }

    /// ⛔ Every word the table gives `code` reads back as its kind — as
    /// written, in capitals, and numbered — and every pre-chorus as a
    /// pre-chorus, never the hook inside its name.
    fn reads_back(code: &str) {
        let table = table();
        let language = table
            .languages
            .get(code)
            .unwrap_or_else(|| panic!("the table has no {code}"));
        for (words, kind, _) in language.lists() {
            assert!(!words.is_empty(), "{code}: an empty list for {kind:?}");
            for word in words {
                for name in [word.clone(), word.to_uppercase(), format!("{word} 2")] {
                    assert_eq!(kind_of(&name), Some(kind), "{code}: {name}");
                }
            }
        }
    }

    /// ⛔ **A test per language** (TASK-364A): each kind's name, written as a
    /// producer in that language writes it — a capital, a number, a hyphen —
    /// read as its kind, and then every word the table gives the language. ⚠
    /// The names are hand-written, never read from the table, so a table that
    /// drops a word fails here rather than agreeing with itself.
    macro_rules! each_language {
        ($($test:ident($code:literal): [$(($name:literal, $kind:ident)),* $(,)?];)*) => {$(
            #[test]
            fn $test() {
                for (name, kind) in [$(($name, SectionKind::$kind)),*] {
                    assert_eq!(kind_of(name), Some(kind), "{name}");
                }
                reads_back($code);
            }
        )*};
    }

    each_language! {
        names_in_english("en"): [
            ("Intro", Intro), ("Verse 2", Verse), ("Pre-Chorus", PreChorus),
            ("Chorus", Hook), ("Hook", Hook), ("Bridge", Bridge), ("Outro", Outro),
            ("Drop", Hook), ("Breakdown", Bridge), ("Build", PreChorus),
            ("Pre-Hook", PreChorus), ("Post-Chorus", Hook), ("Pre-Drop", PreChorus),
        ];
        names_in_arabic("ar"): [
            ("مقدمة", Intro), ("المقدمة", Intro), ("كوبليه 2", Verse),
            ("ما قبل اللازمة", PreChorus), ("اللازمة", Hook), ("لازمة 2", Hook),
            ("جسر", Bridge), ("خاتمة", Outro),
        ];
        names_in_german("de"): [
            ("Intro", Intro), ("Strophe 2", Verse), ("STROPHE", Verse),
            ("Pre-Chorus", PreChorus), ("Refrain", Hook), ("Refrain 2", Hook),
            ("Bridge", Bridge), ("Mittelteil", Bridge), ("Outro", Outro),
        ];
        names_in_spanish("es"): [
            ("Intro", Intro), ("Estrofa 1", Verse), ("Verso 2", Verse),
            ("Pre-estribillo", PreChorus), ("Precoro", PreChorus), ("Pre-Coro", PreChorus),
            ("Estribillo", Hook), ("ESTRIBILLO FINAL", Hook), ("Coro", Hook),
            ("Puente", Bridge), ("Outro", Outro), ("Subida", PreChorus),
        ];
        names_in_french("fr"): [
            ("Intro", Intro), ("Couplet 1", Verse), ("Pré-refrain", PreChorus),
            ("Pre-refrain", PreChorus), ("PRÉ-REFRAIN", PreChorus), ("Refrain", Hook),
            ("Pont", Bridge), ("Outro", Outro), ("Montée", PreChorus),
        ];
        names_in_hindi("hi"): [
            ("इंट्रो", Intro), ("अंतरा 1", Verse), ("प्री-कोरस", PreChorus),
            ("मुखड़ा", Hook), ("कोरस", Hook), ("ब्रिज", Bridge), ("आउट्रो", Outro),
            ("Mukhda", Hook), ("Antara 2", Verse),
        ];
        names_in_indonesian("id"): [
            ("Intro", Intro), ("Bait 1", Verse), ("Pra-reff", PreChorus),
            ("Pre-Reff", PreChorus), ("Reff", Hook), ("Jembatan", Bridge),
            ("Outro", Outro), ("Coda", Outro),
        ];
        names_in_italian("it"): [
            ("Intro", Intro), ("Strofa 1", Verse), ("Pre-ritornello", PreChorus),
            ("Ritornello", Hook), ("Inciso", Hook), ("Ponte", Bridge),
            ("Special", Bridge), ("Outro", Outro), ("Coda", Outro),
        ];
        names_in_japanese("ja"): [
            ("イントロ", Intro), ("Aメロ", Verse), ("Ａメロ2", Verse), ("Bメロ", PreChorus),
            ("サビ", Hook), ("大サビ", Hook), ("落ちサビ", Hook), ("ブリッジ", Bridge),
            ("Cメロ", Bridge), ("アウトロ", Outro), ("エンディング", Outro),
            ("ドロップ", Hook), ("ブレイクダウン", Bridge), ("ビルドアップ", PreChorus),
        ];
        names_in_korean("ko"): [
            ("인트로", Intro), ("벌스 1", Verse), ("프리코러스", PreChorus),
            ("프리 코러스", PreChorus), ("훅", Hook), ("코러스", Hook), ("후렴", Hook),
            ("브리지", Bridge), ("브릿지", Bridge), ("아웃트로", Outro), ("엔딩", Outro),
            ("드롭", Hook), ("빌드업", PreChorus),
        ];
        names_in_dutch("nl"): [
            ("Intro", Intro), ("Couplet 1", Verse), ("Pre-chorus", PreChorus),
            ("Refrein", Hook), ("Brug", Bridge), ("Outro", Outro),
        ];
        names_in_polish("pl"): [
            ("Intro", Intro), ("Zwrotka 1", Verse), ("Przedrefren", PreChorus),
            ("Refren", Hook), ("Mostek", Bridge), ("Outro", Outro),
        ];
        names_in_portuguese("pt-BR"): [
            ("Intro", Intro), ("Verso 1", Verse), ("Estrofe", Verse),
            ("Pré-refrão", PreChorus), ("Pre-refrao", PreChorus), ("Refrão", Hook),
            ("Refrao 2", Hook), ("Ponte", Bridge), ("Outro", Outro),
        ];
        names_in_russian("ru"): [
            ("Вступление", Intro), ("Интро", Intro), ("Куплет 1", Verse),
            ("Предприпев", PreChorus), ("Припев", Hook), ("ПРИПЕВ 2", Hook),
            ("Бридж", Bridge), ("Концовка", Outro), ("Аутро", Outro), ("Дроп", Hook),
        ];
        names_in_turkish("tr"): [
            ("Giriş", Intro), ("GİRİŞ", Intro), ("Kıta 1", Verse), ("KITA", Verse),
            ("Ön nakarat", PreChorus), ("ÖN NAKARAT", PreChorus), ("Nakarat", Hook),
            ("Köprü", Bridge), ("Çıkış", Outro),
        ];
        names_in_ukrainian("uk"): [
            ("Вступ", Intro), ("Куплет", Verse), ("Передприспів", PreChorus),
            ("Приспів", Hook), ("Брідж", Bridge), ("Кода", Outro),
        ];
        names_in_vietnamese("vi"): [
            ("Dạo đầu", Intro), ("Đoạn dạo đầu", Intro), ("Phiên khúc 1", Verse),
            ("Tiền điệp khúc", PreChorus), ("Điệp khúc", Hook), ("ĐIỆP KHÚC 2", Hook),
            ("Đoạn chuyển", Bridge), ("Kết", Outro), ("Đoạn kết", Outro),
        ];
        names_in_chinese("zh-CN"): [
            ("前奏", Intro), ("主歌1", Verse), ("预副歌", PreChorus), ("导歌", PreChorus),
            ("副歌", Hook), ("副歌 2", Hook), ("桥段", Bridge), ("尾奏", Outro),
        ];
    }

    /// The `score` catalogs' words for a kind, keyed as each block keys them.
    const CATALOG_KINDS: [(&str, &str, SectionKind); 6] = [
        ("intro", "intro", SectionKind::Intro),
        ("verse", "verse", SectionKind::Verse),
        ("preChorus", "pre-chorus", SectionKind::PreChorus),
        ("hook", "hook", SectionKind::Hook),
        ("bridge", "bridge", SectionKind::Bridge),
        ("outro", "outro", SectionKind::Outro),
    ];

    /// Every `score` catalog, by its locale code.
    fn catalogs() -> Vec<(String, Value)> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/i18n/score");
        let mut out: Vec<(String, Value)> = std::fs::read_dir(&dir)
            .unwrap_or_else(|error| panic!("{}: {error}", dir.display()))
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|e| e == "json"))
            .filter_map(|path| {
                let code = path.file_stem()?.to_str()?.to_owned();
                // ⚠ Not a language: the list of Handscore's keys left out.
                (code != "left-out").then(|| {
                    let text = std::fs::read_to_string(&path).unwrap();
                    (code, serde_json::from_str(&text).unwrap())
                })
            })
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    /// ⛔ **The grade reads the words the page shows** (TASK-364A): every
    /// `song.kind.*` and `lessons.word.*` word of every `score` catalog reads
    /// back as its kind, and is in its own language's list for that kind — not
    /// merely read through another language's. ⚠ A translator who changes a
    /// word fails this until the table has it.
    #[test]
    fn every_catalogs_section_words_read_back_as_their_kinds() {
        let catalogs = catalogs();
        // ⚠ The canary: if the catalogs move, this reads nothing and passes.
        assert_eq!(catalogs.len(), 18, "{catalogs:?}");
        let table = table();
        assert_eq!(
            table.languages.keys().collect::<Vec<_>>(),
            catalogs.iter().map(|(code, _)| code).collect::<Vec<_>>(),
            "the table speaks every language the catalogs do, and no other"
        );
        let mut wrong = Vec::new();
        for (code, catalog) in &catalogs {
            let lists = table.languages[code].lists();
            // ⚠ `lists()` names the six kinds first, in `CATALOG_KINDS`'s order.
            for ((song_key, lesson_key, kind), (own, listed, _)) in
                CATALOG_KINDS.into_iter().zip(lists)
            {
                assert_eq!(listed, kind);
                for word in [
                    &catalog["song"]["kind"][song_key],
                    &catalog["lessons"]["word"][lesson_key],
                ] {
                    let word = word.as_str().unwrap_or_else(|| panic!("{code}: {kind:?}"));
                    if kind_of(word) != Some(kind) {
                        wrong.push(format!("{code}: {word} is not {kind:?}"));
                    }
                    if !own.contains(&word.to_lowercase()) {
                        wrong.push(format!("{code}: {word} is not in its {kind:?} list"));
                    }
                }
            }
        }
        assert_eq!(wrong, Vec::<String>::new());
    }

    /// ⛔ **One name, one kind, across every language** — every name is read
    /// against all eighteen, so a word two languages give two kinds would read
    /// as whichever the table happened to list first. And the table is written
    /// in lower case, as its `about` says.
    #[test]
    fn no_name_in_the_table_names_two_kinds() {
        let table = table();
        let mut seen: Vec<(Form, SectionKind, bool, String)> = Vec::new();
        let mut wrong = Vec::new();
        for (code, language) in &table.languages {
            for (words, kind, drop) in language.lists() {
                for word in words {
                    if *word != word.to_lowercase() {
                        wrong.push(format!("{code}: {word} is not lower case"));
                    }
                    let name = Name::of(word, kind, drop)
                        .unwrap_or_else(|| panic!("{code}: {word:?} holds no word"));
                    match seen.iter().find(|(form, ..)| *form == name.form) {
                        Some((_, was, was_drop, from)) if (*was, *was_drop) != (kind, drop) => {
                            wrong.push(format!(
                                "{code}: {word} is {kind:?} (drop {drop}), {from} says {was:?} (drop {was_drop})"
                            ));
                        }
                        Some(_) => {}
                        None => seen.push((name.form, kind, drop, format!("{code}: {word}"))),
                    }
                }
            }
        }
        assert_eq!(wrong, Vec::<String>::new());
        // ⚠ And the grade reads every word of it: the file parses, and none is
        // dropped for holding no word.
        assert_eq!(
            names().len(),
            table
                .languages
                .values()
                .flat_map(Language::lists)
                .map(|(w, ..)| w.len())
                .sum::<usize>()
        );
    }

    #[test]
    fn a_name_is_folded_as_its_script_needs() {
        // ⚠ Turkish's capitals fold to the other i.
        assert_eq!(kind_of("KITA 2"), Some(SectionKind::Verse));
        assert_eq!(kind_of("GİRİŞ"), Some(SectionKind::Intro));
        // Full-width Latin, as a Japanese keyboard types it.
        assert_eq!(kind_of("ＣＨＯＲＵＳ"), Some(SectionKind::Hook));
        assert_eq!(kind_of("Ｂメロ"), Some(SectionKind::PreChorus));
        // ⛔ A Devanagari word is not split at its virama or its nukta: the
        // pre-chorus is one name and starts first, so it is never the chorus.
        assert_eq!(fold("प्री-कोरस").len(), "प्री-कोरस".len());
        assert_eq!(
            words("प्री-कोरस")
                .iter()
                .map(|&(_, w)| w)
                .collect::<Vec<_>>(),
            ["प्री", "कोरस"]
        );
        assert_eq!(words("मुखड़ा").len(), 1);
        // A script with no spaces is read anywhere in the name; one with
        // spaces only word by word.
        assert_eq!(kind_of("ラスサビ"), Some(SectionKind::Hook));
        assert_eq!(kind_of("第二段副歌"), Some(SectionKind::Hook));
        assert_eq!(kind_of("Introspection"), None);
        // The first name said wins, whichever language each is in.
        assert_eq!(kind_of("Estrofa · Coro"), Some(SectionKind::Verse));
        assert_eq!(kind_of("Coro · Estrofa"), Some(SectionKind::Hook));
        assert_eq!(kind_of("Bメロ → サビ"), Some(SectionKind::PreChorus));
    }

    #[test]
    fn a_drop_is_named_in_any_language_and_only_by_a_word() {
        for name in ["Drop", "Big Drop 2", "Дроп", "ドロップ", "드롭"] {
            assert!(names_a_drop(name), "{name}");
        }
        for name in ["Raindrops", "Chorus", "Estribillo", "サビ", ""] {
            assert!(!names_a_drop(name), "{name}");
        }
        // ⛔ The big drop is the section so named, before any rise in energy.
        let sections: Vec<SectionRead> = [(0, "Куплет"), (4, "Дроп")]
            .iter()
            .map(|&(first_bar, name)| SectionRead {
                name: name.to_owned(),
                kind: kind_of(name).unwrap_or(UNKNOWN),
                known: true,
                first_bar,
                bars: 4,
                energy: None,
                drop: names_a_drop(name),
            })
            .collect();
        let measure = |index: u16, kind: SectionKind, energy: u8| Measure {
            index,
            kind,
            first_bar: u32::from(index) * 4,
            bars: 4,
            parts: vec!["melody".to_owned()],
            density: 1.0,
            velocity: 1.0,
            drums: 0.0,
            top: 72,
            energy,
        };
        // ⚠ Falling in energy, so only the name can make it the drop.
        let measures = [
            measure(0, SectionKind::Verse, 3),
            measure(1, SectionKind::Hook, 2),
        ];
        let drop = drop_of(&sections, &measures).expect("a drop");
        assert_eq!((drop.section, drop.named), (1, true));
    }

    /// ⛔⛔ **A BUILD TO A DROP IS A BUILD, AND A PRE-HOOK IS A PRE-CHORUS** —
    /// `/code-review`, Phase M2 (A2-4).
    ///
    /// ▶ A name named a drop if ANY word in it was a drop's, whatever kind it
    /// was read as: *Build to Drop* read as a pre-chorus that was the big drop,
    /// and the drop advice named the build. ⛔ A drop is a hook named *Drop*
    /// (the course's own words), so only a name read as a hook names one. ▶ And
    /// English had no *pre-hook*, so *Pre-Hook* was read as the hook in it.
    #[test]
    fn a_build_to_a_drop_names_no_drop_and_a_pre_hook_is_a_pre_chorus() {
        assert_eq!(
            named("Build to Drop"),
            (Some(SectionKind::PreChorus), false)
        );
        assert_eq!(named("Pre-Drop"), (Some(SectionKind::PreChorus), false));
        assert_eq!(named("Pre-Hook").0, Some(SectionKind::PreChorus));
        assert_eq!(named("Prehook 2").0, Some(SectionKind::PreChorus));
        assert_eq!(named("Post-Chorus").0, Some(SectionKind::Hook));
        // ⚠ The positive half: a hook that says *drop* is still the drop.
        assert_eq!(named("Drop 2"), (Some(SectionKind::Hook), true));
        assert_eq!(named("Chorus (Drop)"), (Some(SectionKind::Hook), true));

        // ⛔ And the big drop is never the build before it.
        let sections: Vec<SectionRead> = [(0, "Verse"), (4, "Build to Drop"), (8, "Chorus")]
            .iter()
            .map(|&(first_bar, name)| {
                let (kind, drop) = named(name);
                SectionRead {
                    name: name.to_owned(),
                    kind: kind.unwrap_or(UNKNOWN),
                    known: kind.is_some(),
                    first_bar,
                    bars: 4,
                    energy: None,
                    drop,
                }
            })
            .collect();
        let measure = |index: u16, kind: SectionKind, energy: u8| Measure {
            index,
            kind,
            first_bar: u32::from(index) * 4,
            bars: 4,
            parts: vec!["melody".to_owned()],
            density: 1.0,
            velocity: 1.0,
            drums: 0.0,
            top: 72,
            energy,
        };
        let measures = [
            measure(0, SectionKind::Verse, 2),
            measure(1, SectionKind::PreChorus, 3),
            measure(2, SectionKind::Hook, 5),
        ];
        let drop = drop_of(&sections, &measures).expect("a drop");
        assert_eq!(
            (drop.section, drop.named),
            (2, false),
            "⛔ the big drop was the build named for the drop it leads to"
        );
    }

    /// ⛔ **The words cut inside the song's bound, at a line** — A2-1. ▶ Cut
    /// with a slice at the bound, a line of kana panicked in the session lock.
    #[test]
    fn words_past_the_bound_are_cut_at_the_last_whole_line() {
        let line = "あ".repeat(100);
        let words = vec![line.as_str(); 110].join("\n");
        assert!(
            !words.is_char_boundary(MAX_WORDS_BYTES),
            "the fixture cuts a character"
        );
        let cut = within_bound(words.clone());
        assert!(cut.len() <= MAX_WORDS_BYTES, "{} bytes", cut.len());
        assert!(words.starts_with(&cut));
        assert_eq!(
            &words[cut.len()..=cut.len()],
            "\n",
            "the cut is not at a line's end"
        );
        assert_eq!(cut.lines().count(), MAX_WORDS_BYTES / (line.len() + 1));
        // ⚠ Inside the bound, untouched.
        assert_eq!(within_bound(line.clone()), line);
    }

    /// ⛔ **A first line past the bound is cut at a character, never dropped**
    /// — A2-1's follow-up. ▶ A lyric line is at most 512 bytes, but every line
    /// that starts in one bar joins that bar's line; with no line's end inside
    /// the bound, the cut kept no words at all.
    #[test]
    fn a_first_line_past_the_bound_is_cut_at_a_character_not_dropped() {
        let words = "あ".repeat(11_000);
        assert!(!words.contains('\n') && words.len() > MAX_WORDS_BYTES);
        let cut = within_bound(words.clone());
        assert!(
            !cut.is_empty(),
            "⛔ a song whose first bar holds 33 kB of words kept none"
        );
        assert!(cut.len() <= MAX_WORDS_BYTES, "{} bytes", cut.len());
        assert!(words.starts_with(&cut) && words.is_char_boundary(cut.len()));
        assert_eq!(
            cut.len(),
            MAX_WORDS_BYTES / 3 * 3,
            "not the last whole あ inside the bound"
        );
    }

    #[test]
    fn each_marker_opens_a_section_to_the_next_or_the_songs_end() {
        let (before, sections) = sections_of(
            &[
                marker(8 * BAR, "Hook"),
                // Out of order on purpose; and a hand-placed one a little late.
                marker(0, "Intro"),
                marker(4 * BAR + 100, "Verse"),
            ],
            BAR,
            16,
        );
        assert_eq!(before, 0);
        let spans: Vec<(&str, SectionKind, bool, u32, u32)> = sections
            .iter()
            .map(|s| (s.name.as_str(), s.kind, s.known, s.first_bar, s.bars))
            .collect();
        assert_eq!(
            spans,
            vec![
                ("Intro", SectionKind::Intro, true, 0, 4),
                ("Verse", SectionKind::Verse, true, 4, 4),
                ("Hook", SectionKind::Hook, true, 8, 8),
            ]
        );
    }

    #[test]
    fn a_marker_at_the_end_or_unnamed_opens_nothing_and_the_first_in_a_bar_names_it() {
        let (before, sections) = sections_of(
            &[
                marker(2 * BAR, "Section A"),
                marker(2 * BAR + BAR / 4, "Verse"),
                marker(5 * BAR, "  "),
                // Half a bar rounds later: this is bar 6's.
                marker(5 * BAR + BAR / 2, "Hook"),
                marker(8 * BAR, "Outro"),
            ],
            BAR,
            8,
        );
        assert_eq!(
            before, 2,
            "the bars before the first marker are in no section"
        );
        let spans: Vec<(&str, SectionKind, bool, u32, u32)> = sections
            .iter()
            .map(|s| (s.name.as_str(), s.kind, s.known, s.first_bar, s.bars))
            .collect();
        assert_eq!(
            spans,
            vec![
                ("Section A", UNKNOWN, false, 2, 4),
                ("Hook", SectionKind::Hook, true, 6, 2),
            ]
        );
        assert_eq!(sections_of(&[], BAR, 8), (8, Vec::new()));
    }
}
