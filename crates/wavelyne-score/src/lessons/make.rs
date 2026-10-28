//! Making steps' targets (PRD FR-127): the craft checks a creative or mixing Day runs on the
//! learner's work when they press *Check*. Each is written in a Day file as `name`, `name:arg`
//! or `name:arg:arg` (`core/data/lessons/FORMAT.md` lists them all) and parsed here, so a Day
//! with a target the course cannot check never loads.
//!
//! ⛔ A target describes; it never judges taste. Every one can be marked *intended* by the
//! learner and then stops counting (FR-127); the report says what was found and where.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::grade::CheckId;
use crate::lyrics::craft::{Person, Rhyme};
use crate::song::SectionKind;

use super::day::Tool;

/// A mixer strip, by its part's name in a target (`melody`, `chords`, `counter`, `bass`,
/// `drums`).
pub use crate::song::SongPart as Strip;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Form {
    /// Verses and hooks alternating, at least two of each.
    VerseChorus,
    /// Verse–chorus with a bridge before a last hook.
    VerseChorusBridge,
    /// Verse, verse, bridge, verse (the hook-less refrain form).
    Aaba,
    /// Twelve-bar sections of one kind.
    Blues,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TitleAt {
    /// Somewhere in the first hook's words.
    Hook,
    /// The hook's first line.
    First,
    /// The hook's last line.
    Last,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PanAt {
    #[serde(alias = "center")]
    Centre,
    Left,
    Right,
    /// Away from the centre, either way (|pan| ≥ 0.3).
    Wide,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Band {
    Low,
    Mid,
    High,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Move {
    Cut,
    Boost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Fx {
    Room,
    Echo,
}

/// One target, parsed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    // The notebook.
    /// `words:N` — at least N words written.
    Words(u16),
    /// `items:N` — at least N lines with something on them (a list of titles).
    Items(u16),
    /// `timer` — the step's minutes spent with it open.
    Timer,
    // The song's form.
    /// `song` — the working song has a section.
    Song,
    /// `sections:N` — at least N sections.
    Sections(u8),
    /// `has:KIND` — a section of that kind.
    Has(SectionKind),
    /// `form:verse-chorus | verse-chorus-bridge | aaba | blues`.
    Form(Form),
    /// `bars:KIND:N` — every section of that kind is N bars.
    Bars(SectionKind, u16),
    /// `fours` — every section's bars a multiple of four.
    Fours,
    /// `intro:N` — an intro of at most N bars (or none).
    Intro(u16),
    // The melody.
    /// `melody:KIND` — the first section of that kind has melody notes.
    Melody(SectionKind),
    /// `ends-home:KIND` — its melody's last note is the key's home note.
    EndsHome(SectionKind),
    /// `phrases:KIND:N` — its melody falls into N phrases (parted by a rest of a beat or more).
    Phrases(SectionKind, u8),
    /// `chord-tones:P` — at least P % of the melody's strong-beat notes are chord tones.
    ChordTones(u8),
    /// `peak:KIND` — the song's highest melody note is in a section of that kind.
    Peak(SectionKind),
    /// `range:LO:HI` — the melody spans LO to HI semitones.
    Range(u8, u8),
    // The arrangement.
    /// `parts:KIND:N` — at most N parts play in each section of that kind.
    Parts(SectionKind, u8),
    /// `more-parts:A:B` — the first A has more parts playing than the first B.
    MoreParts(SectionKind, SectionKind),
    /// `energy:A:B` — the first A's energy is above the first B's.
    Energy(SectionKind, SectionKind),
    /// `drop-out` — a part sits out a section between two it plays in.
    DropOut,
    // The words.
    /// `lines:KIND:N` — the first section of that kind has N lines of words.
    Lines(SectionKind, u8),
    /// `fits` — every line of words fits its bar (the rhythm counter, FR-091).
    Fits,
    /// `title:hook | first | last` — the song's title in the first hook, or its first or last
    /// line.
    Title(TitleAt),
    /// `stress:P` — at least P % of the stressed syllables land on strong positions.
    Stress(u8),
    /// `scheme:KIND:LETTERS` — the first section of that kind rhymes in that scheme
    /// (`AABB`, `ABAB`, `XAXA`, `ABBA`; `X` is a line that rhymes with none).
    Scheme(SectionKind, String),
    /// `rhyme:TYPE` — at least one line-end pair of that type.
    Rhyme(Rhyme),
    /// `cliches:N` — at most N stock phrases or stock rhyme pairs.
    Cliches(u8),
    /// `pov:KIND:first | second | third` — the person the section mostly speaks in.
    Pov(SectionKind, Person),
    // The flow (rap).
    /// `syllables:LO:HI` — every bar of words has LO to HI syllables.
    Syllables(u8, u8),
    /// `on-four:N` — at least N bars end on a rhyme sung on beat four.
    OnFour(u8),
    /// `multis:N` — at least N multisyllabic rhymes (two or more rhyming syllables).
    Multis(u8),
    /// `pocket:MS` — the tapped onsets sit on average within MS ms of the sixteenth grid.
    Pocket(u16),
    // The hit-readiness grade (FR-133).
    /// `grade:CHECK` — that check of the grade passes (`grade:hookReturns` …).
    Grade(CheckId),
    // The mix (FR-134).
    /// `peak-db:N` — the loop's print peaks at or under N dBFS.
    PeakDb(i8),
    /// `lead:STRIP:N` — that strip's print is at least N LU louder than every other.
    Lead(Strip, u8),
    /// `pan:STRIP:centre | left | right | wide`.
    Pan(Strip, PanAt),
    /// `eq:STRIP:low | mid | high:cut | boost`.
    Eq(Strip, Band, Move),
    /// `comp:STRIP` — its compressor is on.
    Comp(Strip),
    /// `send:STRIP:room | echo` — that effect turned up on it.
    Send(Strip, Fx),
    /// `muted:STRIP`.
    Muted(Strip),
    /// `lufs:N:T` — the print's integrated loudness within T LU of N LUFS.
    Lufs(i8, u8),
    /// `true-peak:N` — the print's true peak at or under N dBTP.
    TruePeak(i8),
}

/// Which tools' work a target reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reads {
    Notebook,
    Song,
    Flow,
    Mix,
}

fn kind(name: &str) -> Result<SectionKind, String> {
    Ok(match name {
        "intro" => SectionKind::Intro,
        "verse" => SectionKind::Verse,
        "pre-chorus" => SectionKind::PreChorus,
        "hook" | "chorus" => SectionKind::Hook,
        "bridge" => SectionKind::Bridge,
        "outro" => SectionKind::Outro,
        _ => return Err(format!("no section kind {name:?}")),
    })
}

/// A word of a target read as the value it names (a strip, a rhyme type, a form …), by its
/// serde name.
fn named<T: DeserializeOwned>(name: &str, what: &str) -> Result<T, String> {
    serde_json::from_value(serde_json::Value::String(name.to_string()))
        .map_err(|_| format!("no {what} {name:?}"))
}

/// A value's name as targets and their findings write it: its serde name.
pub fn word<T: Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn strip(name: &str) -> Result<Strip, String> {
    named(name, "strip")
}

fn number<T: std::str::FromStr>(s: Option<&str>, what: &str) -> Result<T, String> {
    s.ok_or_else(|| format!("{what} is missing"))?
        .parse()
        .map_err(|_| format!("{what} is not a number"))
}

impl Target {
    /// Read a target as written, for a step in `tool`.
    pub fn parse(text: &str, tool: Tool) -> Result<Self, String> {
        let mut parts = text.split(':');
        let name = parts.next().unwrap_or_default();
        let a = parts.next();
        let b = parts.next();
        if parts.next().is_some() {
            return Err("too many parts".into());
        }
        let t = match name {
            "words" => Self::Words(number(a, "the words")?),
            "items" => Self::Items(number(a, "the items")?),
            "timer" => Self::Timer,
            "song" => Self::Song,
            "sections" => Self::Sections(number(a, "the sections")?),
            "has" => Self::Has(kind(need(a, "the kind")?)?),
            "form" => Self::Form(named(need(a, "the form")?, "form")?),
            "bars" => Self::Bars(kind(need(a, "the kind")?)?, number(b, "the bars")?),
            "fours" => Self::Fours,
            "intro" => Self::Intro(number(a, "the bars")?),
            "melody" => Self::Melody(kind(need(a, "the kind")?)?),
            "ends-home" => Self::EndsHome(kind(need(a, "the kind")?)?),
            "phrases" => Self::Phrases(kind(need(a, "the kind")?)?, number(b, "the phrases")?),
            "chord-tones" => Self::ChordTones(percent(a)?),
            "peak" => Self::Peak(kind(need(a, "the kind")?)?),
            "range" => {
                let (lo, hi) = (number(a, "the low end")?, number(b, "the high end")?);
                if lo > hi {
                    return Err("a range that runs backwards".into());
                }
                Self::Range(lo, hi)
            }
            "parts" => Self::Parts(kind(need(a, "the kind")?)?, number(b, "the parts")?),
            "more-parts" => Self::MoreParts(kind(need(a, "a kind")?)?, kind(need(b, "a kind")?)?),
            "energy" => Self::Energy(kind(need(a, "a kind")?)?, kind(need(b, "a kind")?)?),
            "drop-out" => Self::DropOut,
            "lines" => Self::Lines(kind(need(a, "the kind")?)?, number(b, "the lines")?),
            "fits" => Self::Fits,
            "title" => Self::Title(named(need(a, "where")?, "title place")?),
            "stress" => Self::Stress(percent(a)?),
            "scheme" => {
                let letters = need(b, "the scheme")?;
                if letters.len() < 2 || !letters.chars().all(|c| c.is_ascii_uppercase()) {
                    return Err(format!("a scheme is capital letters: {letters:?}"));
                }
                Self::Scheme(kind(need(a, "the kind")?)?, letters.to_string())
            }
            "rhyme" => Self::Rhyme(named(need(a, "the type")?, "rhyme type")?),
            "cliches" => Self::Cliches(number(a, "the count")?),
            "pov" => Self::Pov(
                kind(need(a, "the kind")?)?,
                named(need(b, "the person")?, "person")?,
            ),
            "syllables" => {
                let (lo, hi) = (number(a, "the fewest")?, number(b, "the most")?);
                if lo > hi {
                    return Err("a range that runs backwards".into());
                }
                Self::Syllables(lo, hi)
            }
            "on-four" => Self::OnFour(number(a, "the bars")?),
            "multis" => Self::Multis(number(a, "the count")?),
            "pocket" => Self::Pocket(number(a, "the ms")?),
            "grade" => Self::Grade(named(need(a, "the check")?, "grade check")?),
            "peak-db" => Self::PeakDb(number(a, "the dB")?),
            "lead" => Self::Lead(strip(need(a, "the strip")?)?, number(b, "the LU")?),
            "pan" => Self::Pan(
                strip(need(a, "the strip")?)?,
                named(need(b, "where")?, "pan")?,
            ),
            "eq" => {
                let (band, way) = need(b, "the band")?
                    .split_once('-')
                    .ok_or("an EQ target is eq:STRIP:BAND-cut or -boost")?;
                Self::Eq(
                    strip(need(a, "the strip")?)?,
                    named(band, "band")?,
                    named(way, "move")?,
                )
            }
            "comp" => Self::Comp(strip(need(a, "the strip")?)?),
            "send" => Self::Send(
                strip(need(a, "the strip")?)?,
                named(need(b, "the effect")?, "effect")?,
            ),
            "muted" => Self::Muted(strip(need(a, "the strip")?)?),
            "lufs" => Self::Lufs(number(a, "the LUFS")?, number(b, "the tolerance")?),
            "true-peak" => Self::TruePeak(number(a, "the dBTP")?),
            other => return Err(format!("no target {other:?}")),
        };
        let fits = match (t.reads(), tool) {
            (Reads::Notebook, Tool::Notebook) | (Reads::Mix, Tool::Mixer) => true,
            (Reads::Song, tool) if tool.on_song() => true,
            (Reads::Flow, Tool::Lyrics | Tool::Flow) => true,
            // A timer runs on any tool.
            _ => t == Self::Timer,
        };
        if fits {
            Ok(t)
        } else {
            Err(format!("not a target for the {tool:?} tool"))
        }
    }

    fn reads(&self) -> Reads {
        match self {
            Self::Words(_) | Self::Items(_) | Self::Timer => Reads::Notebook,
            Self::Syllables(..) | Self::OnFour(_) | Self::Multis(_) | Self::Pocket(_) => {
                Reads::Flow
            }
            Self::PeakDb(_)
            | Self::Lead(..)
            | Self::Pan(..)
            | Self::Eq(..)
            | Self::Comp(_)
            | Self::Send(..)
            | Self::Muted(_)
            | Self::Lufs(..)
            | Self::TruePeak(_) => Reads::Mix,
            _ => Reads::Song,
        }
    }
}

fn need<'a>(s: Option<&'a str>, what: &str) -> Result<&'a str, String> {
    s.ok_or_else(|| format!("{what} is missing"))
}

fn percent(a: Option<&str>) -> Result<u8, String> {
    let p: u8 = number(a, "the per cent")?;
    if p > 100 {
        return Err("over 100 %".into());
    }
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets_read_as_written_and_only_for_their_tool() {
        assert_eq!(
            Target::parse("scheme:verse:ABAB", Tool::Lyrics),
            Ok(Target::Scheme(SectionKind::Verse, "ABAB".into()))
        );
        assert_eq!(
            Target::parse("grade:hookReturns", Tool::Song),
            Ok(Target::Grade(CheckId::HookReturns))
        );
        assert_eq!(
            Target::parse("eq:chords:low-cut", Tool::Mixer),
            Ok(Target::Eq(Strip::Chords, Band::Low, Move::Cut))
        );
        assert_eq!(Target::parse("timer", Tool::Mixer), Ok(Target::Timer));
        assert!(Target::parse("lufs:-14:1", Tool::Song).is_err());
        assert!(Target::parse("stress:120", Tool::Lyrics).is_err());
        assert!(Target::parse("scheme:verse:abab", Tool::Lyrics).is_err());
        assert!(Target::parse("nothing", Tool::Song).is_err());
        assert!(Target::parse("grade:luck", Tool::Song).is_err());
    }
}
