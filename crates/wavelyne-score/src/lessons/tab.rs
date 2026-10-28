//! A guitar's exercise written as a guitarist reads it (roadmap TASK-265; PRD FR-061): a line of
//! TAB, or a chord shape strummed or fingerpicked through its bars. Each note keeps the string
//! and fret it is written on, its fingers and its legato, for the fretting planner
//! ([`crate::frets::plan_written`]) — the timing, the bars, the ties and the accents read by
//! the written notes' own grammar ([`super::notes::read`]).
//!
//! **TAB:** `tab = "3:2 q 1, 3:4 q 3 H | 6:3+5:2+4:0 h, r h"` — a note is
//! `<string>:<fret> <length> [finger] [H|P|S]`; a chord joins its places (and fingers) with `+`;
//! strings are numbered as TAB numbers them, **1 the high E to 6 the low E**; fingers 1 index …
//! 4 little, 0 an open string; `H` hammers on, `P` pulls off, `S` slides from the note before
//! on the string; `~`, `>`, `(` `)` and `r <length>` as the written notes'.
//!
//! **A bass line** (TASK-266) is the same TAB on the bass's strings — **1 the G … 4 the E** (5
//! the low B on a 5-string) — with the bassist's own marks: `i` `m` the plucking finger, `rake`
//! a finger carried on to the next lower string, `T` the thumb slapping, `pop` a finger
//! popping, `x` a ghost note (the fretting hand only touching the string).
//!
//! **A shape:** `shape = { chord = "G", strum = "D D U U D U", bars = 2 }` — the chord from the
//! table of shapes ([`crate::arrange::shapes`]: `kind` open, barre, power, triad or shell;
//! `string` 6 or 5 the barre's root string), strummed an eighth a token (`D` down, `U` up,
//! `.` the hand passing without a strum), or fingerpicked: `pattern = "p i m a m i"` (`p` the
//! thumb on the shape's bass string, `i` `m` `a` the top three strings, `p+a` a pinch), each
//! note ringing until its string is played again. Without either, one strum a bar.

use super::notes::{self, LineError, Written};
use crate::arrange::guitar::Picking;
use crate::arrange::shapes::{Placed, ShapeKind, SHAPES, STANDARD};
use crate::frets::Legato;
use crate::listen::chords::Quality;
use crate::model::{beat_ticks, PartKind, PPQ};

/// What a written guitar note keeps besides its pitches: where each is played, the written
/// fingers, and how it is sounded.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TabNote {
    /// `(string, fret)` per pitch, lowest pitch first; string 0 the low E.
    pub places: Vec<(u8, u8)>,
    /// A finger per pitch when written (0 an open string).
    pub fingers: Option<Vec<u8>>,
    pub legato: Option<Legato>,
    /// The picking hand's finger per pitch when written (`p` `i` `m` `a`), and the stroke.
    pub plucks: Option<Vec<&'static str>>,
    pub stroke: Option<&'static str>,
    /// A bass's ghost note (`x`): the fretting hand only touches the string.
    pub ghost: bool,
}

/// A guitar exercise's notes beside the score's (parallel to its `right`): their places, the
/// picking hand's way, and the part they are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabScore {
    pub notes: Vec<TabNote>,
    pub picking: Option<Picking>,
    /// The Chords for chords (a shape, or TAB with chords in it), the Bass for a bass line
    /// (TASK-266), else the Melody.
    pub part: PartKind,
}

/// A chord shape strummed or fingerpicked (the `shape` source).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShapeSource {
    pub chord: String,
    #[serde(default)]
    pub kind: Option<String>,
    /// A barre's root string, as TAB numbers it (6 or 5).
    #[serde(default)]
    pub string: Option<u8>,
    #[serde(default)]
    pub strum: Option<String>,
    #[serde(default)]
    pub pattern: Option<String>,
    #[serde(default = "one")]
    pub bars: u16,
}

fn one() -> u16 {
    1
}

/// What can be wrong with a TAB line or a shape, said so a course author can find it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TabError {
    /// A place that is no string 1–6 or no fret 0–20, or a token not of the grammar.
    Token { bar: u16, token: String },
    /// The notes' own grammar (lengths, bars, ties) refused it.
    Line(LineError),
    /// A chord name not of the table's qualities, or no shape of the kind asked plays it.
    Chord(String),
    /// A strum or pattern token not `D U .` or `p i m a`.
    Pattern(String),
}

/// A MIDI pitch's name in the written notes' grammar (`C#4`).
fn name(pitch: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    format!(
        "{}{}",
        NAMES[usize::from(pitch % 12)],
        i16::from(pitch / 12) - 1
    )
}

/// A plucking finger as TAB writes it: the thumb `p`, `i`, `m` or `a`.
fn pluck(token: &str) -> Option<&'static str> {
    ["p", "i", "m", "a"].into_iter().find(|&f| f == token)
}

/// A TAB place `<string>:<fret>` on a neck of `strings` strings, as the neck has it:
/// `(string, fret)`, string 0 the lowest.
fn place(token: &str, strings: u8) -> Option<(u8, u8)> {
    let (s, f) = token.split_once(':')?;
    let tab: u8 = s.parse().ok().filter(|s| (1..=strings).contains(s))?;
    let fret: u8 = f.parse().ok().filter(|f| *f <= 20)?;
    Some((strings - tab, fret))
}

/// The standard bass tuning, low to high: E1 A1 D2 G2 (the instruments' own).
pub const BASS: [u8; 4] = crate::instruments::BASS_TUNING;

/// Read a line of guitar TAB: its notes, and what each keeps besides its pitches.
pub fn read(
    line: &str,
    meter: (u8, u8),
    pickup: u32,
) -> Result<(Vec<Written>, Vec<TabNote>), TabError> {
    read_on(line, meter, pickup, &STANDARD)
}

/// Read a line of TAB on a neck tuned `tuning` (low to high): the guitar's, or the bass's
/// ([`BASS`]).
pub fn read_on(
    line: &str,
    meter: (u8, u8),
    pickup: u32,
    tuning: &[u8],
) -> Result<(Vec<Written>, Vec<TabNote>), TabError> {
    #[allow(clippy::cast_possible_truncation)]
    let strings = tuning.len() as u8;
    let mut rebuilt: Vec<String> = Vec::new();
    let mut tabs: Vec<TabNote> = Vec::new();
    for (i, bar) in line.split('|').enumerate() {
        let number = if pickup > 0 { i as u16 } else { i as u16 + 1 };
        let mut tokens: Vec<String> = Vec::new();
        for raw in bar.split(',').map(str::trim).filter(|t| !t.is_empty()) {
            let bad = || TabError::Token {
                bar: number,
                token: raw.to_owned(),
            };
            let mut body = raw;
            let opens = body.starts_with('(');
            if opens {
                body = body[1..].trim_start();
            }
            let closes = body.ends_with(')');
            if closes {
                body = body[..body.len() - 1].trim_end();
            }
            let mut words: Vec<&str> = body.split_whitespace().collect();
            if words.first() == Some(&"r") {
                tokens.push(raw.to_owned());
                continue;
            }
            // The marks after the length, in any order: legato, tie, accent, the plucking
            // fingers and the stroke.
            let (mut legato, mut tail) = (None, Vec::new());
            let (mut plucks, mut stroke): (Option<Vec<&'static str>>, _) = (None, None);
            let mut ghost = false;
            while let Some(&last) = words.last() {
                match last {
                    "H" => legato = Some(Legato::Hammer),
                    "P" => legato = Some(Legato::Pull),
                    "S" => legato = Some(Legato::Slide),
                    "~" | ">" => tail.push(last),
                    "rest" => stroke = Some("rest"),
                    "free" => stroke = Some("free"),
                    // The bassist's: a rake, the thumb's slap, a pop, a ghost note.
                    "rake" => stroke = Some("rake"),
                    "T" if plucks.is_none() => {
                        plucks = Some(vec!["p"]);
                        stroke = Some("slap");
                    }
                    "pop" => stroke = Some("pop"),
                    "x" => ghost = true,
                    _ => match last.split('+').map(pluck).collect::<Option<Vec<_>>>() {
                        Some(by) if plucks.is_none() => plucks = Some(by),
                        _ => break,
                    },
                }
                words.pop();
            }
            if words.len() < 2 || words.len() > 3 {
                return Err(bad());
            }
            let places: Vec<(u8, u8)> = words[0]
                .split('+')
                .map(|token| place(token, strings))
                .collect::<Option<_>>()
                .ok_or_else(bad)?;
            let fingers: Option<Vec<u8>> = match words.get(2) {
                None => None,
                Some(f) => Some(
                    f.split('+')
                        .map(|d| d.parse::<u8>().ok().filter(|d| *d <= 4))
                        .collect::<Option<Vec<u8>>>()
                        .filter(|fs| fs.len() == places.len())
                        .ok_or_else(bad)?,
                ),
            };
            let mut strings: Vec<u8> = places.iter().map(|p| p.0).collect();
            strings.sort_unstable();
            strings.dedup();
            let unpaired = plucks.as_ref().is_some_and(|by| by.len() != places.len());
            if strings.len() != places.len() || (legato.is_some() && places.len() > 1) || unpaired {
                return Err(bad());
            }
            // Lowest pitch first, as the notes' grammar orders a chord.
            let mut paired: Vec<((u8, u8), u8, &'static str)> = places
                .iter()
                .zip(fingers.clone().unwrap_or_else(|| vec![0; places.len()]))
                .zip(plucks.clone().unwrap_or_else(|| vec![""; places.len()]))
                .map(|((&p, f), by)| (p, f, by))
                .collect();
            paired.sort_by_key(|&((s, f), ..)| tuning[usize::from(s)] + f);
            let pitches: Vec<String> = paired
                .iter()
                .map(|&((s, f), ..)| name(tuning[usize::from(s)] + f))
                .collect();
            let mut token = format!("{} {}", pitches.join("+"), words[1]);
            for mark in tail.iter().rev() {
                token.push(' ');
                token.push_str(mark);
            }
            if opens {
                token.insert(0, '(');
            }
            if closes {
                token.push(')');
            }
            tokens.push(token);
            tabs.push(TabNote {
                places: paired.iter().map(|p| p.0).collect(),
                fingers: fingers.map(|_| paired.iter().map(|p| p.1).collect()),
                legato,
                plucks: plucks.map(|_| paired.iter().map(|p| p.2).collect()),
                stroke,
                ghost,
            });
        }
        rebuilt.push(tokens.join(", "));
    }
    let written = notes::read(&rebuilt.join(" | "), meter, pickup).map_err(TabError::Line)?;
    debug_assert_eq!(written.len(), tabs.len());
    Ok((written, tabs))
}

/// A chord name (`G`, `Am`, `E7`, `Cmaj7`, `Dm7`, `Asus2`, `E5`, `Bdim`, `Caug`): its root's
/// pitch class and its quality.
pub fn chord(name: &str) -> Option<(u8, Quality)> {
    let mut chars = name.chars();
    let letter = chars.next()?;
    let rest: String = chars.collect();
    let (accidental, suffix) = match rest.chars().next() {
        Some('#') => (1, &rest[1..]),
        Some('b') => (-1, &rest[1..]),
        _ => (0, rest.as_str()),
    };
    let base = notes::letter(letter)?;
    // The chord names' own labels (`7`, `maj7`, `m7`, `dim`, …), a major chord its letter
    // alone and a minor one its `m`.
    let quality = match suffix {
        "" => Quality::Major,
        "m" => Quality::Minor,
        _ => Quality::ALL.into_iter().find(|q| q.label() == suffix)?,
    };
    Some(((base + accidental).rem_euclid(12) as u8, quality))
}

/// The shape a Day names: of its kind (open first, then a barre, when it names none), on its
/// root string when it names one.
fn shape_of(source: &ShapeSource) -> Result<Placed, TabError> {
    let (root, quality) =
        chord(&source.chord).ok_or_else(|| TabError::Chord(source.chord.clone()))?;
    let kinds: Vec<ShapeKind> = match source.kind.as_deref() {
        None => vec![ShapeKind::Open, ShapeKind::Barre],
        Some("open") => vec![ShapeKind::Open],
        Some("barre") => vec![ShapeKind::Barre],
        Some("power") => vec![ShapeKind::Power, ShapeKind::Open],
        Some("triad") => vec![ShapeKind::Triad],
        Some("shell") => vec![ShapeKind::Shell],
        Some(_) => return Err(TabError::Chord(source.chord.clone())),
    };
    let wanted_string = source.string.map(|s| 6u8.saturating_sub(s));
    kinds
        .iter()
        .flat_map(|&kind| {
            SHAPES.iter().filter(move |s| {
                s.kind == kind
                    && s.quality == quality
                    && wanted_string.is_none_or(|w| s.root_string == w)
            })
        })
        .find_map(|s| s.place(root, 20))
        .ok_or_else(|| TabError::Chord(source.chord.clone()))
}

/// A shape's bars: strummed, fingerpicked or struck once a bar, as written.
pub fn shape(source: &ShapeSource, meter: (u8, u8)) -> Result<(Vec<Written>, TabScore), TabError> {
    let placed = shape_of(source)?;
    let strings: Vec<(u8, u8)> = placed
        .frets
        .iter()
        .enumerate()
        .filter_map(|(s, f)| f.map(|f| (s as u8, f)))
        .collect();
    let pitch = |&(s, f): &(u8, u8)| STANDARD[usize::from(s)] + f;
    let slots_a_bar = u32::from(meter.0) * beat_ticks(meter) / (PPQ / 2);
    let eighth = PPQ / 2;
    let bars = u32::from(source.bars.max(1));
    let total = slots_a_bar * bars;
    let at = |slot: u32| slot * eighth;
    let bar_of = |slot: u32| (slot / slots_a_bar) as u16 + 1;
    let mut written = Vec::new();
    let mut tabs = Vec::new();
    let mut push = |start: u32, len: u32, places: Vec<(u8, u8)>, bar: u16| {
        let mut places = places;
        places.sort_by_key(|p| pitch(p));
        // The diagram's fingers, string by string.
        let fingers = places
            .iter()
            .map(|&(s, _)| placed.shape.fingers[usize::from(s)])
            .collect();
        written.push(Written {
            start,
            len,
            pitches: places.iter().map(pitch).collect(),
            fingers: None,
            tied: false,
            accent: false,
            ghost: false,
            slur: notes::Slur::None,
            bar,
            hand: None,
        });
        tabs.push(TabNote {
            places,
            fingers: Some(fingers),
            legato: None,
            plucks: None,
            stroke: None,
            ghost: false,
        });
    };
    let picking;
    if let Some(pattern) = &source.pattern {
        // Fingerpicked: the thumb the bass, i m a the top three strings.
        let tokens: Vec<&str> = pattern.split_whitespace().collect();
        if tokens.is_empty() {
            return Err(TabError::Pattern(pattern.clone()));
        }
        let top: Vec<(u8, u8)> = strings.iter().rev().take(3).rev().copied().collect();
        let bass = strings[0];
        let finger = |t: &str| -> Option<(u8, u8)> {
            match t {
                "p" => Some(bass),
                "i" => top.first().copied(),
                "m" => top.get(1).copied(),
                "a" => top.get(2).copied(),
                _ => None,
            }
        };
        let mut plucks: Vec<(u32, Vec<(u8, u8)>)> = Vec::new();
        for slot in 0..total {
            let t = tokens[(slot % tokens.len() as u32) as usize];
            if t == "." {
                continue;
            }
            let places: Option<Vec<(u8, u8)>> = t.split('+').map(finger).collect();
            let places = places.ok_or_else(|| TabError::Pattern(pattern.clone()))?;
            plucks.push((slot, places));
        }
        for (k, (slot, places)) in plucks.iter().enumerate() {
            // Each rings until its string is plucked again, or the shape's end.
            let until = |s: u8| {
                plucks[k + 1..]
                    .iter()
                    .find(|(_, p)| p.iter().any(|q| q.0 == s))
                    .map_or(total, |(t, _)| *t)
            };
            let ends = places.iter().map(|p| until(p.0)).min().unwrap_or(total);
            push(
                at(*slot),
                at(ends) - at(*slot),
                places.clone(),
                bar_of(*slot),
            );
        }
        picking = Picking::Fingers;
    } else {
        let tokens: Vec<&str> = source
            .strum
            .as_deref()
            .map_or_else(|| vec!["D"], |s| s.split_whitespace().collect());
        if tokens.is_empty() || tokens.iter().any(|t| !["D", "U", "."].contains(t)) {
            return Err(TabError::Pattern(source.strum.clone().unwrap_or_default()));
        }
        let strums: Vec<u32> = (0..total)
            .filter(|&slot| {
                let k = if source.strum.is_some() {
                    (slot % tokens.len() as u32) as usize
                } else {
                    // Without a pattern: once a bar.
                    if slot % slots_a_bar != 0 {
                        return false;
                    }
                    0
                };
                tokens[k] != "."
            })
            .collect();
        for (k, &slot) in strums.iter().enumerate() {
            let next = strums.get(k + 1).copied().unwrap_or(total);
            push(at(slot), at(next) - at(slot), strings.clone(), bar_of(slot));
        }
        picking = Picking::Strum;
    }
    Ok((
        written,
        TabScore {
            notes: tabs,
            picking: Some(picking),
            part: PartKind::Chords,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_line_reads_its_places_lengths_and_legato() {
        let (w, t) = read(
            "3:2 q 1, 3:4 q 3 H, 3:2 q 1 P, r q | 6:3+5:2+4:0 w",
            (4, 4),
            0,
        )
        .unwrap();
        assert_eq!(w.len(), 4);
        assert_eq!(w[0].pitches, [57]);
        assert_eq!(t[0].places, [(3, 2)]);
        assert_eq!(t[1].legato, Some(Legato::Hammer));
        assert_eq!(t[2].legato, Some(Legato::Pull));
        assert_eq!(w[3].pitches, [43, 47, 50], "G B D, low to high");
        assert_eq!(t[3].places, [(0, 3), (1, 2), (2, 0)]);
        assert_eq!(w[3].start, 4 * PPQ);
        assert!(read("7:2 q", (4, 4), 0).is_err(), "no 7th string");
        assert!(
            read("1:2+1:3 q", (4, 4), 0).is_err(),
            "two notes on one string"
        );
        assert!(
            read("3:2+4:2 q H", (4, 4), 0).is_err(),
            "a chord is never legato"
        );
        assert!(read("3:2 q", (4, 4), 0).is_err(), "a bar short");
    }

    #[test]
    fn a_shape_is_strummed_on_its_pattern_or_picked_on_its_fingers() {
        let g = ShapeSource {
            chord: "G".into(),
            strum: Some("D D U U D U . U".into()),
            bars: 1,
            ..ShapeSource::default()
        };
        let (w, t) = shape(&g, (4, 4)).unwrap();
        assert_eq!(w.len(), 7);
        assert_eq!(w[0].pitches, [43, 47, 50, 55, 59, 67]);
        assert!(t.part == PartKind::Chords && t.picking == Some(Picking::Strum));
        let c = ShapeSource {
            chord: "C".into(),
            pattern: Some("p i m a m i p i".into()),
            ..ShapeSource::default()
        };
        let (w, t) = shape(&c, (4, 4)).unwrap();
        assert_eq!(w.len(), 8);
        assert_eq!(w[0].pitches, [48], "the thumb on C");
        assert_eq!(t.picking, Some(Picking::Fingers));
        let f = ShapeSource {
            chord: "F".into(),
            kind: Some("barre".into()),
            string: Some(6),
            ..ShapeSource::default()
        };
        let (w, _) = shape(&f, (4, 4)).unwrap();
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].pitches, [41, 48, 53, 57, 60, 65]);
        assert!(chord("H7").is_none() && chord("Cmaj9").is_none());
        assert_eq!(chord("Bbm7"), Some((10, Quality::MinorSeventh)));
    }
}
