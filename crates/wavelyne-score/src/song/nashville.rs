//! A song as a Nashville number chart (PRD FR-126), from the chords it plays: the key and tempo
//! at the top, a box per section, a number a bar — the chord's root counted from the key's home
//! note — with `-` for minor, `7`, `maj7`, `°`, `+`, `sus` after it, a slash for a chord over
//! another bass note, a bar split between chords underlined, and a chord that lands an eighth
//! before its bar marked as a push (`>` above the number). A minor key is counted from its
//! relative major, as Nashville charts are: A minor's home chord is `6-`, its key written
//! "Am (C)". Read from the Chords part the stage plays, so the chart is what is heard.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{chords_of, SectionKind, SongDoc};
use crate::lessons::theory;
use crate::model::{bar_ticks, is_minor, Arrangement, PartKind, PPQ};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ChartChord {
    /// The number as written: `1`–`7`, with `b` or `#` before it off the scale (`b7`).
    pub number: String,
    /// What follows it: `""`, `-`, `7`, `-7`, `maj7`, `°`, `+`, `sus4`, `sus2`.
    pub quality: String,
    /// The bass note's number, for a chord over another bass note (`1/3`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub bass: Option<String>,
    /// Landed an eighth before its bar.
    pub push: bool,
    /// Its root's pitch class (for the tests and the page's tooltip).
    pub root: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ChartBar {
    /// One chord is the whole bar; more split it (underlined).
    pub chords: Vec<ChartChord>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ChartSection {
    /// Its box: `Intro`, `V`, `Pre`, `C`, `B`, `Out`.
    pub label: String,
    pub bars: Vec<ChartBar>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Chart {
    /// `G`, or `Am (C)` for a minor key.
    pub key: String,
    pub tempo: u16,
    pub meter: (u8, u8),
    pub sections: Vec<ChartSection>,
}

const NAMES: [&str; 12] = [
    "C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];
const MAJOR: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];

/// A pitch class as a number counted from `home` (a major scale's degrees; off the scale, a
/// flat before the degree above — `b3`, `b6`, `b7` — or `#4`).
fn number(pc: u8, home: u8) -> String {
    let at = (pc + 12 - home) % 12;
    if let Some(d) = MAJOR.iter().position(|&s| s == at) {
        return (d + 1).to_string();
    }
    if at == 6 {
        return "#4".into();
    }
    let above = MAJOR.iter().position(|&s| s == at + 1).unwrap_or(0);
    format!("b{}", above + 1)
}

/// A chord's real root and quality from its pitch classes (the lowest note first): every tone
/// tried as the root, the first that makes a known chord wins; the lowest note is its bass.
fn read(tones: &[u8]) -> (u8, &'static str) {
    let (root, suffix) = theory::chord_of(tones);
    let mark = match suffix {
        "m" => "-",
        "m7" => "-7",
        "dim" => "°",
        "aug" => "+",
        // A power chord is its number alone.
        "5" => "",
        s => s,
    };
    (root, mark)
}

/// The chord symbols a lead sheet prints over its melody (PRD FR-131): each chord the song's
/// stage strikes in its Chords part, by its tick, named as the lessons' lead sheets name them
/// (`theory::chord_name`: spelled for the key, whatever the inversion) — the same chord struck
/// again left out.
pub fn symbols(stage: &Arrangement) -> Vec<(u32, String)> {
    let Some(part) = stage.parts.iter().find(|p| p.kind == PartKind::Chords) else {
        return Vec::new();
    };
    let minor_key = is_minor(stage.scale);
    let mut out: Vec<(u32, String)> = Vec::new();
    for c in chords_of(&part.notes) {
        let name = theory::chord_name(&c.tones, stage.key_root % 12, minor_key);
        if out.last().is_none_or(|(_, last)| *last != name) {
            out.push((c.start_tick, name));
        }
    }
    out
}

fn label(kind: SectionKind) -> &'static str {
    match kind {
        SectionKind::Intro => "Intro",
        SectionKind::Verse => "V",
        SectionKind::PreChorus => "Pre",
        SectionKind::Hook => "C",
        SectionKind::Bridge => "B",
        SectionKind::Outro => "Out",
    }
}

/// The song's chart, or `None` for a song with no chords or one that will not stage.
pub fn chart(doc: &SongDoc) -> Option<Chart> {
    let stage = doc.checked_stage().ok()??;
    let chords = chords_of(
        &stage
            .parts
            .iter()
            .find(|p| p.kind == PartKind::Chords)?
            .notes,
    );
    if chords.is_empty() {
        return None;
    }
    let is_minor = is_minor(stage.scale);
    // A minor key is counted from its relative major.
    let home = if is_minor {
        (stage.key_root + 3) % 12
    } else {
        stage.key_root % 12
    };
    let key = if is_minor {
        format!(
            "{}m ({})",
            NAMES[usize::from(stage.key_root % 12)],
            NAMES[usize::from(home)]
        )
    } else {
        NAMES[usize::from(home)].to_string()
    };
    let bar = bar_ticks(stage.time_sig);
    let eighth = PPQ / 2;
    let mut sections = Vec::new();
    for s in &doc.song.sections {
        let mut bars = Vec::new();
        for b in 0..u32::from(s.bars) {
            let (from, to) = ((s.start_bar + b) * bar, (s.start_bar + b + 1) * bar);
            let mut here: Vec<ChartChord> = Vec::new();
            for c in &chords {
                let end = c.start_tick + c.len_ticks;
                // The chord sounding at the bar line (or struck an eighth before it: a push),
                // then every one struck inside the bar but its last eighth.
                let pushed = c.start_tick + eighth == from;
                let sounding = c.start_tick <= from && end > from;
                let inside = c.start_tick > from && c.start_tick + eighth < to;
                if !(sounding || inside) {
                    continue;
                }
                let (root, quality) = read(&c.tones);
                let bass_pc = c.tones.first().copied().unwrap_or(root);
                here.push(ChartChord {
                    number: number(root, home),
                    quality: quality.into(),
                    bass: (bass_pc != root).then(|| number(bass_pc, home)),
                    push: pushed,
                    root,
                });
            }
            // The same chord carried on is one chord.
            here.dedup_by(|a, b| {
                a.number == b.number && a.quality == b.quality && a.bass == b.bass
            });
            bars.push(ChartBar { chords: here });
        }
        sections.push(ChartSection {
            label: label(s.kind).into(),
            bars,
        });
    }
    Some(Chart {
        key,
        tempo: stage.bpm.round() as u16,
        meter: stage.time_sig,
        sections,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_count_from_home() {
        assert_eq!(number(7, 7), "1");
        assert_eq!(number(0, 7), "4");
        assert_eq!(number(4, 7), "6");
        assert_eq!(number(5, 7), "b7");
        assert_eq!(number(1, 7), "#4");
        // A minor in C: its home chord is the sixth.
        assert_eq!(number(9, 0), "6");
    }

    #[test]
    fn chords_are_read_whatever_their_inversion() {
        assert_eq!(read(&[4, 7, 0]), (0, ""));
        assert_eq!(read(&[9, 0, 4]), (9, "-"));
        assert_eq!(read(&[7, 11, 2, 5]), (7, "7"));
        assert_eq!(read(&[11, 2, 5]), (11, "°"));
    }
}
