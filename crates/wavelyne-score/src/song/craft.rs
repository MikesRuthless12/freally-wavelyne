//! A song measured by section (PRD FR-127, FR-129): what each section plays — its parts, how
//! busy and how loud, how high — and its **energy**, 1 to 5, from those parts; and the melody's
//! craft facts the songwriting courses check: its phrases, its chord tones on strong beats, where
//! it peaks, its range, whether a section ends home, whether a part drops out, and the song's
//! form. Everything is read from the stage the song plays, so it is what is heard.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use std::collections::BTreeMap;

use super::{chords_of, SectionKind, SongDoc};
use crate::lyrics::craft::{self as lyric, FlowBar, Line, Prosody};
use crate::lyrics::{fit_lines, Placed};
use crate::model::{bar_ticks, beat_ticks, Arrangement, PartKind, PlayedNote};

/// One section, measured.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Measure {
    pub index: u16,
    #[ts(type = "string")]
    pub kind: SectionKind,
    pub first_bar: u32,
    pub bars: u16,
    /// The parts that play in it: `melody chords counter bass drums`.
    pub parts: Vec<String>,
    /// Notes a bar, every part.
    pub density: f32,
    /// The mean velocity of its notes.
    pub velocity: f32,
    /// Drum hits a bar.
    pub drums: f32,
    /// Its highest melody or counter note.
    pub top: u8,
    /// 1 to 5, from the five above, against the song's other sections.
    pub energy: u8,
}

fn part_name(kind: PartKind) -> &'static str {
    match kind {
        PartKind::Melody => "melody",
        PartKind::Chords => "chords",
        PartKind::Counter => "counter",
        PartKind::Bass => "bass",
    }
}

fn within(notes: &[PlayedNote], from: u32, to: u32) -> impl Iterator<Item = &PlayedNote> {
    notes
        .iter()
        .filter(move |n| n.start_tick >= from && n.start_tick < to)
}

/// The song's stage and its sections measured; `None` for a song with no bars or one that will
/// not stage.
pub fn measure(doc: &SongDoc) -> Option<(Arrangement, Vec<Measure>)> {
    let stage = doc.checked_stage().ok()??;
    let bar = bar_ticks(stage.time_sig);
    let mut out = Vec::new();
    for (i, s) in doc.song.sections.iter().enumerate() {
        let (from, to) = (s.start_bar * bar, (s.start_bar + u32::from(s.bars)) * bar);
        let mut parts = Vec::new();
        let mut count = 0usize;
        let mut velocity = 0u32;
        let mut top = 0u8;
        for p in &stage.parts {
            let here: Vec<&PlayedNote> = within(&p.notes, from, to).collect();
            if here.is_empty() {
                continue;
            }
            parts.push(part_name(p.kind).to_string());
            count += here.len();
            velocity += here.iter().map(|n| u32::from(n.vel)).sum::<u32>();
            if matches!(p.kind, PartKind::Melody | PartKind::Counter) {
                top = top.max(here.iter().map(|n| n.pitch).max().unwrap_or(0));
            }
        }
        let hits = stage
            .drums
            .as_ref()
            .map_or(0, |d| within(&d.notes, from, to).count());
        if hits > 0 {
            parts.push("drums".into());
        }
        let bars = f32::from(s.bars.max(1));
        out.push(Measure {
            index: i as u16,
            kind: s.kind,
            first_bar: s.start_bar,
            bars: s.bars,
            parts,
            density: count as f32 / bars,
            velocity: if count == 0 {
                0.0
            } else {
                velocity as f32 / count as f32
            },
            drums: hits as f32 / bars,
            top,
            energy: 0,
        });
    }
    energies(&mut out);
    Some((stage, out))
}

/// Each section's energy, 1 to 5: its parts playing (the most weight), its density, its
/// loudness, its drums and its register, each read against the song's other sections.
fn energies(sections: &mut [Measure]) {
    let spread = |f: &dyn Fn(&Measure) -> f32| {
        let lo = sections.iter().map(f).fold(f32::INFINITY, f32::min);
        let hi = sections.iter().map(f).fold(f32::NEG_INFINITY, f32::max);
        (lo, hi)
    };
    let norm = |v: f32, (lo, hi): (f32, f32)| if hi > lo { (v - lo) / (hi - lo) } else { 0.5 };
    let parts = spread(&|m| m.parts.len() as f32);
    let density = spread(&|m| m.density);
    let velocity = spread(&|m| m.velocity);
    let drums = spread(&|m| m.drums);
    let top = spread(&|m| f32::from(m.top));
    let levels: Vec<u8> = sections
        .iter()
        .map(|m| {
            let x = 0.3 * norm(m.parts.len() as f32, parts)
                + 0.25 * norm(m.density, density)
                + 0.15 * norm(m.velocity, velocity)
                + 0.15 * norm(m.drums, drums)
                + 0.15 * norm(f32::from(m.top), top);
            1 + (4.0 * x).round().clamp(0.0, 4.0) as u8
        })
        .collect();
    for (m, e) in sections.iter_mut().zip(levels) {
        m.energy = e;
    }
}

/// The first section of a kind.
pub fn first_of(measures: &[Measure], kind: SectionKind) -> Option<&Measure> {
    measures.iter().find(|m| m.kind == kind)
}

/// The melody's notes in a section, in time.
pub fn melody_in<'a>(stage: &'a Arrangement, m: &Measure) -> Vec<&'a PlayedNote> {
    let bar = bar_ticks(stage.time_sig);
    let (from, to) = (m.first_bar * bar, (m.first_bar + u32::from(m.bars)) * bar);
    let mut notes: Vec<&PlayedNote> = stage
        .parts
        .iter()
        .filter(|p| p.kind == PartKind::Melody)
        .flat_map(|p| within(&p.notes, from, to))
        .collect();
    notes.sort_by_key(|n| (n.start_tick, n.pitch));
    notes
}

/// How many phrases a run of notes falls into: a new one after a rest of a beat or more.
pub fn phrases(notes: &[&PlayedNote], beat: u32) -> usize {
    let mut n = 0;
    let mut end: Option<u32> = None;
    for note in notes {
        if end.is_none_or(|e| note.start_tick >= e + beat) {
            n += 1;
        }
        end = Some(end.map_or(note.start_tick + note.len_ticks, |e| {
            e.max(note.start_tick + note.len_ticks)
        }));
    }
    n
}

/// Whether the section's melody ends on the key's home note.
pub fn ends_home(stage: &Arrangement, m: &Measure) -> bool {
    melody_in(stage, m)
        .last()
        .is_some_and(|n| n.pitch % 12 == stage.key_root % 12)
}

/// The share, per cent, of the melody's notes on strong beats (beat one, and the middle of a
/// four-beat bar) that are tones of the chord sounding there; `None` with no such notes or no
/// chords.
pub fn chord_tone_share(stage: &Arrangement) -> Option<u8> {
    let bar = bar_ticks(stage.time_sig);
    let beat = beat_ticks(stage.time_sig);
    let chords = stage
        .parts
        .iter()
        .find(|p| p.kind == PartKind::Chords)
        .map(|p| chords_of(&p.notes))?;
    let strong = |t: u32| {
        let at = t % bar;
        at == 0 || (stage.time_sig.0 == 4 && at == 2 * beat)
    };
    let mut on = 0u32;
    let mut all = 0u32;
    for p in stage.parts.iter().filter(|p| p.kind == PartKind::Melody) {
        for n in p.notes.iter().filter(|n| strong(n.start_tick)) {
            let Some(c) = chords.iter().find(|c| {
                n.start_tick >= c.start_tick && n.start_tick < c.start_tick + c.len_ticks
            }) else {
                continue;
            };
            all += 1;
            if c.tones.contains(&(n.pitch % 12)) {
                on += 1;
            }
        }
    }
    (all > 0).then(|| (on * 100 / all) as u8)
}

/// The kind of the section where the melody reaches its highest note (the first, on a tie).
pub fn peak(stage: &Arrangement, measures: &[Measure]) -> Option<SectionKind> {
    measures
        .iter()
        .filter_map(|m| {
            melody_in(stage, m)
                .iter()
                .map(|n| n.pitch)
                .max()
                .map(|p| (p, m))
        })
        .fold(None::<(u8, &Measure)>, |best, (p, m)| match best {
            Some((b, _)) if b >= p => best,
            _ => Some((p, m)),
        })
        .map(|(_, m)| m.kind)
}

/// The melody's range in semitones.
pub fn range(stage: &Arrangement) -> Option<u8> {
    let pitches = stage
        .parts
        .iter()
        .filter(|p| p.kind == PartKind::Melody)
        .flat_map(|p| p.notes.iter().map(|n| n.pitch));
    let (lo, hi) = pitches.fold((u8::MAX, 0), |(lo, hi), p| (lo.min(p), hi.max(p)));
    (hi >= lo).then(|| hi - lo)
}

/// Whether a part sits out a section between two it plays in.
pub fn drop_out(measures: &[Measure]) -> bool {
    measures.windows(3).any(|w| {
        w[0].parts
            .iter()
            .any(|p| w[2].parts.contains(p) && !w[1].parts.contains(p))
    })
}

/// The sections' kinds, the intro and outro left out.
fn body(doc: &SongDoc) -> Vec<SectionKind> {
    doc.song
        .sections
        .iter()
        .map(|s| s.kind)
        .filter(|k| !matches!(k, SectionKind::Intro | SectionKind::Outro))
        .collect()
}

/// Whether the song's sections make a form (the intro and outro aside; a pre-chorus counts as
/// part of the chorus it leads to).
pub fn is_form(doc: &SongDoc, form: crate::lessons::make::Form) -> bool {
    use crate::lessons::make::Form;
    let kinds: Vec<SectionKind> = body(doc)
        .into_iter()
        .filter(|k| *k != SectionKind::PreChorus)
        .collect();
    let count = |k: SectionKind| kinds.iter().filter(|x| **x == k).count();
    let alternates = || {
        // Verses and hooks taking turns, each verse followed by a hook before the next verse.
        let vh: Vec<SectionKind> = kinds
            .iter()
            .copied()
            .filter(|k| matches!(k, SectionKind::Verse | SectionKind::Hook))
            .collect();
        vh.windows(2)
            .filter(|w| w[0] == SectionKind::Verse)
            .all(|w| w[1] == SectionKind::Hook)
    };
    match form {
        Form::VerseChorus => {
            count(SectionKind::Verse) >= 2 && count(SectionKind::Hook) >= 2 && alternates()
        }
        Form::VerseChorusBridge => {
            count(SectionKind::Verse) >= 2
                && count(SectionKind::Hook) >= 2
                && alternates()
                && kinds
                    .iter()
                    .position(|k| *k == SectionKind::Bridge)
                    .is_some_and(|b| kinds[b..].contains(&SectionKind::Hook))
        }
        Form::Aaba => {
            let v = SectionKind::Verse;
            kinds == [v, v, SectionKind::Bridge, v]
        }
        Form::Blues => {
            let sections: Vec<_> = doc
                .song
                .sections
                .iter()
                .filter(|s| !matches!(s.kind, SectionKind::Intro | SectionKind::Outro))
                .collect();
            sections.len() >= 2
                && sections
                    .iter()
                    .all(|s| s.bars == 12 && s.kind == sections[0].kind)
        }
    }
}

/// The song read once for the craft checks and the craft view: its stage, its sections
/// measured, and its words fitted to the melody's notes.
pub struct Read<'a> {
    pub doc: &'a SongDoc,
    pub stage: Arrangement,
    pub measures: Vec<Measure>,
    pub placed: Vec<Placed>,
    pub fits: bool,
}

impl<'a> Read<'a> {
    /// `None` for a song with nothing to measure.
    pub fn of(doc: &'a SongDoc) -> Option<Self> {
        let (stage, measures) = measure(doc)?;
        let melody: Vec<_> = stage
            .parts
            .iter()
            .filter(|p| p.kind == PartKind::Melody)
            .flat_map(|p| p.notes.iter().cloned())
            .collect();
        let words = doc.words.as_deref().unwrap_or_default();
        let bars = doc.song.total_bars().min(u32::from(u16::MAX)) as u16;
        let fit = fit_lines(words, &melody, stage.time_sig, bars, usize::MAX);
        Some(Self {
            doc,
            fits: fit.fits(),
            placed: fit.placed,
            stage,
            measures,
        })
    }

    /// The first section of `kind`, measured.
    pub fn first(&self, kind: SectionKind) -> Option<&Measure> {
        first_of(&self.measures, kind)
    }

    /// A section's bars as its lines of words count them.
    fn bars(m: &Measure) -> (u16, u16) {
        let from = m.first_bar.min(u32::from(u16::MAX)) as u16;
        (from, from.saturating_add(m.bars))
    }

    /// A section's lines of words.
    pub fn lines(&self, m: &Measure) -> Vec<Line> {
        let (from, to) = Self::bars(m);
        lyric::lines(self.doc.words.as_deref().unwrap_or_default(), from, to)
    }

    /// Every section's lines of words.
    pub fn all_lines(&self) -> Vec<Vec<Line>> {
        self.measures.iter().map(|m| self.lines(m)).collect()
    }

    /// A section's flow grid.
    pub fn flow(&self, m: &Measure) -> Vec<FlowBar> {
        let (from, to) = Self::bars(m);
        lyric::flow(&self.placed, self.stage.time_sig, from, to)
    }

    /// Where the words' stresses fall on the melody.
    pub fn prosody(&self) -> Prosody {
        let pitches: BTreeMap<u32, u8> = self
            .stage
            .parts
            .iter()
            .filter(|p| p.kind == PartKind::Melody)
            .flat_map(|p| p.notes.iter().map(|n| (n.id, n.pitch)))
            .collect();
        lyric::prosody(
            &self.placed,
            |id| pitches.get(&id).copied(),
            self.stage.time_sig,
        )
    }
}

/// The Song view's craft view (PRD FR-128–FR-131): each section measured with its lines of
/// words, their scheme, each line end's rhyme with the one before it that it rhymes with, the
/// stock phrases, the person it speaks in, its multisyllabic rhymes and its flow grid; every
/// sung syllable with its stress; the prosody, the pocket and whether every line fits; and the
/// lead sheet's chord symbols. `None` for a song with nothing to measure.
pub fn view(doc: &SongDoc) -> Option<serde_json::Value> {
    let r = Read::of(doc)?;
    let sung = lyric::sung_words(&r.placed);
    let syllables: Vec<serde_json::Value> = sung
        .iter()
        .flat_map(|w| {
            w.syllables.iter().enumerate().map(move |(i, p)| {
                serde_json::json!({
                    "tick": p.tick,
                    "endTick": p.end_tick,
                    "text": p.text,
                    "line": p.line,
                    "wordStart": p.word_start,
                    "hyphen": p.hyphen,
                    "stressed": w.syllables.len() > 1 && i == w.stressed,
                })
            })
        })
        .collect();
    let sections: Vec<serde_json::Value> = r
        .measures
        .iter()
        .map(|m| {
            let lines = r.lines(m);
            let ends: Vec<Option<String>> = lines.iter().map(Line::last_word).collect();
            let rhymes: Vec<Option<lyric::Rhyme>> = ends
                .iter()
                .enumerate()
                .map(|(i, e)| {
                    let e = e.as_ref()?;
                    ends[..i]
                        .iter()
                        .rev()
                        .flatten()
                        .find_map(|b| lyric::rhyme(b, e))
                })
                .collect();
            serde_json::json!({
                "measure": m,
                "lines": lines,
                "scheme": lyric::scheme(&lines),
                "rhymes": rhymes,
                "cliches": lyric::cliches(&lines),
                "person": lyric::person(&lines),
                "multis": lyric::multis(&lines),
                "flow": r.flow(m),
            })
        })
        .collect();
    let prosody = r.prosody();
    let onsets: Vec<u32> = r.placed.iter().map(|p| p.tick).collect();
    let (lean, off) = lyric::pocket(&onsets, r.stage.bpm);
    Some(serde_json::json!({
        "title": doc.title,
        "sections": sections,
        "syllables": syllables,
        "prosody": { "percent": prosody.percent(), "weak": prosody.weak },
        "pocket": { "lean": lean, "off": off },
        "fits": r.fits,
        "symbols": super::nashville::symbols(&r.stage),
    }))
}

/// A take rapped over the song, timed against its placed syllables (PRD FR-161; the flow
/// grid's *Rap it*): the pocket it was rapped in, how many syllables were heard of how many, and
/// each heard syllable's offset (ms, late positive) in its flow grid cell — its bar and its
/// sixteenth, as [`lyric::flow`] places it. `None` for a song with nothing to measure.
pub fn rapped(doc: &SongDoc, heard: &[u32]) -> Option<serde_json::Value> {
    let r = Read::of(doc)?;
    let onsets: Vec<u32> = r.placed.iter().map(|p| p.tick).collect();
    let take = lyric::pocket_against(&onsets, heard, r.stage.bpm);
    let bar = crate::model::bar_ticks(r.stage.time_sig).max(1);
    let cells: Vec<serde_json::Value> = onsets
        .iter()
        .zip(&take.offsets)
        .filter_map(|(&tick, ms)| {
            let ms = (*ms)?;
            // ⛔ R3: on the grid's own bar and cell — a bar's last 32nd is the next downbeat.
            let (bar, cell) = lyric::grid_cell(tick, bar);
            Some(serde_json::json!({
                "bar": bar,
                "cell": cell,
                "ms": ms.round(),
            }))
        })
        .collect();
    Some(serde_json::json!({
        "lean": take.lean,
        "off": take.off,
        "heard": heard.len(),
        "matched": take.matched,
        "syllables": onsets.len(),
        "cells": cells,
    }))
}
