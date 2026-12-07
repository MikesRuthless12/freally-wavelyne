//! The Song view's document (PRD FR-111; roadmap TASK-279): a whole song —
//! sections, each a kind, a start bar, a length and one clip per part — as
//! Freally MIDI Master's own `engine::pattern::Song`, **unchanged**, so every
//! shared function at the tag takes it.
//!
//! ⛔ **One song, one tiling.** The stage reads a song only through
//! [`SongDoc::stage`], which flattens it with the shared `Song::flatten` — the
//! same `SectionTiling` the shared exporter walks — into the arrangement the
//! hands, the sheets, the audio and the drags already read. Nothing here lays a
//! section out a second way, so what is heard, played, shown and dragged cannot
//! disagree about where a clip falls.
//!
//! ⛔ **No song is generated here** (Phase M1, TASK-315). Handscore's
//! `generate`, `generate_section`, `reroll_section` and `forms` wrote a style's
//! song through MIDI Master's `engine::compose` over its style dataset; none of
//! them came into Wavelyne, where MIDI Master's Song Mode writes a song and it
//! is dragged in (owner, 2026-10-28). A song here is filled ([`fill`]), edited
//! ([`edit`]), versioned, charted and staged. ⚠ [`SongDoc::check`] still runs
//! the engine's `compose::check_song` and `check_refs`: the shared song's own
//! validators, which read no model.

use engine::compose::{check_refs, check_song};
use engine::pattern::{Lane, Part as EnginePart, EXPORT_PASS};
/// The shared engine's song types, for the plugin, which reaches the engine only through here.
pub use engine::pattern::{Part as SongPart, Pattern, SectionKind, Song};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub mod craft;
pub mod edit;
pub mod fill;
pub mod nashville;
pub mod versions;

use crate::model::{
    Arrangement, ChordMark, Drums, Origin, Part, PartKind, PlayedNote, Voicing, BPM_MAX, BPM_MIN,
    PPQ,
};
use crate::parts::{carry_mix, lane, notes_of, number, BASSLINE_808};

/// A part's name in a clip's id — and wherever a part is named in words
/// (Wavelyne's hit-readiness grade names each part's track by it).
#[must_use]
pub fn part_word(part: EnginePart) -> &'static str {
    match part {
        EnginePart::Chords => "chords",
        EnginePart::Melody => "melody",
        EnginePart::Counter => "counter",
        EnginePart::Bass => "bass",
        EnginePart::Drums => "drums",
    }
}

/// ⛔ The longest song the stage plays, in bars: an arrangement's own bound
/// ([`Arrangement::is_sound`]) — about 34 minutes of 4/4 at 120 BPM.
pub const MAX_BARS: u32 = 1024;

/// A song, and what Handscore knows about it that the shared `Song` does not.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SongDoc {
    pub song: Song,
    /// Where it came from — and so what may leave (PRD FR-032): a style's
    /// generated song, one built by hand, or an import.
    pub origin: Origin,
    pub voicing: Voicing,
    /// The melody's words, a line to a bar from bar 1 (owner instruction 99): what the
    /// hit-readiness grade reads of its lyrics (`crate::grade`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub words: Option<String>,
    /// The song's title (PRD FR-128): what the title checks look for in its words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    /// Its named versions (PRD FR-129), oldest first, at most [`versions::MAX_VERSIONS`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub versions: Option<Vec<versions::Version>>,
}

/// ⛔ The most a song's words may be: a line to each of its bars, and 32 KiB — inside one of
/// the bridge's requests.
pub const MAX_WORDS_BYTES: usize = 32 * 1024;
/// The longest a song's title may be.
pub const MAX_TITLE: usize = 120;

impl SongDoc {
    /// This document with `song` in place of its own: its origin, voicing and words kept.
    pub fn with_song(&self, song: Song) -> Self {
        Self {
            song,
            origin: self.origin.clone(),
            voicing: self.voicing,
            words: self.words.clone(),
            title: self.title.clone(),
            versions: self.versions.clone(),
        }
    }

    /// ⛔ Why this song cannot be on stage, if it cannot: the shared guards
    /// (`check_song`, `check_refs`) and the stage's own bounds — a tempo and a key
    /// in range, MIDI Master's PPQ, at most [`MAX_BARS`], and each part's notes
    /// within what the stage plays. A song past them is refused, never trimmed.
    pub fn check(&self) -> Result<(), String> {
        self.checked_stage().map(|_| ())
    }

    /// [`Self::check`], and the stage it built doing so (`None` for a song with no bars): a
    /// caller that needs both builds it once.
    pub fn checked_stage(&self) -> Result<Option<Arrangement>, String> {
        let song = &self.song;
        check_song(song)?;
        check_refs(song)?;
        if song.ppq != PPQ {
            return Err(format!(
                "this song counts {} ticks a beat, not {PPQ}",
                song.ppq
            ));
        }
        if !song.bpm.is_finite() || !(BPM_MIN..=BPM_MAX).contains(&song.bpm) {
            return Err(format!("{} BPM is outside {BPM_MIN}–{BPM_MAX}", song.bpm));
        }
        if song.key_root >= 12 {
            return Err(format!("{} is not a key", song.key_root));
        }
        if song.total_bars() > MAX_BARS {
            return Err(format!(
                "this song is {} bars; the stage plays at most {MAX_BARS}",
                song.total_bars()
            ));
        }
        if let Some(words) = &self.words {
            if words.len() > MAX_WORDS_BYTES || words.lines().count() > MAX_BARS as usize {
                return Err("this song's words are longer than it has bars".into());
            }
        }
        if self
            .title
            .as_ref()
            .is_some_and(|t| t.chars().count() > MAX_TITLE)
        {
            return Err(format!("a song's title is at most {MAX_TITLE} characters"));
        }
        // Its versions within their bounds (each song is checked whole when it is brought back).
        let past = |v: &versions::Version| {
            v.name.chars().count() > versions::MAX_NAME
                || v.song.sections.len() > edit::MAX_SECTIONS
                || v.song.patterns.len() > edit::MAX_SECTIONS * 5
                || v.words.as_ref().is_some_and(|w| w.len() > MAX_WORDS_BYTES)
                || v.title
                    .as_ref()
                    .is_some_and(|t| t.chars().count() > MAX_TITLE)
        };
        if self
            .versions
            .as_ref()
            .is_some_and(|vs| vs.len() > versions::MAX_VERSIONS || vs.iter().any(past))
        {
            return Err("this song's versions are past their bounds".into());
        }
        // A song keeps only the clips its sections play (`edit::prune`): one a part a section.
        if song.patterns.len() > edit::MAX_SECTIONS * 5 {
            return Err(format!("this song holds {} clips", song.patterns.len()));
        }
        // ⛔ No stage at all for a song with bars: a part past the stage's bound, refused before
        // it is voiced (`Self::stage`).
        match self.stage(None) {
            Some(stage) if stage.is_sound() => Ok(Some(stage)),
            None if song.total_bars() == 0 => Ok(None),
            _ => Err("one of this song's parts has more notes than the stage plays".into()),
        }
    }

    /// Whether [`Self::check`] passes.
    pub fn is_sound(&self) -> bool {
        self.check().is_ok()
    }

    /// The song as the stage plays it (PRD FR-111): every part flattened through
    /// the shared tiling and folded onto the keyboard — each repeat a note of its
    /// own, with its own id — then voiced, each part keeping the mix `mix` gives
    /// its strip. `None` for a song with no bars yet (a blank one).
    ///
    /// ⚠ **The 808 row:** a style whose 808 is its bassline writes no Bass clips,
    /// so in a section with no Bass clip the Bassline is the Drums clips' sub lane, and a song
    /// with no Bass clip at all says so.
    ///
    /// ⛔ `None` too for a song with a part past the stage's bound ([`crate::edit::MAX_NOTES`]
    /// a part, [`crate::model::MAX_DRUM_HITS`]): it is refused before it is voiced, whose
    /// pianist reads every note against every other ([`Self::check`]).
    pub fn stage(&self, mix: Option<&Arrangement>) -> Option<Arrangement> {
        self.stage_as(mix, self.voicing)
    }

    /// [`Self::stage`] in `voicing` rather than the song's own.
    pub fn stage_as(&self, mix: Option<&Arrangement>, voicing: Voicing) -> Option<Arrangement> {
        let song = &self.song;
        let bars = u16::try_from(song.total_bars()).ok().filter(|&b| b > 0)?;
        let loop_ticks = song.ticks_per_bar() * u32::from(bars);
        let flat = song.resolved(EXPORT_PASS).flatten();
        let mut parts = Vec::new();
        for kind in [
            PartKind::Chords,
            PartKind::Melody,
            PartKind::Counter,
            PartKind::Bass,
        ] {
            let mut notes = notes_of(&flat.lanes, lane(kind), loop_ticks);
            let mut label = None;
            if kind == PartKind::Bass {
                let without: Vec<(u32, u32)> = (0..song.sections.len())
                    .filter(|&i| !song.sections[i].patterns.contains_key(&EnginePart::Bass))
                    .filter_map(|i| song.section_span(i))
                    .map(|r| (r.from_tick, r.to_tick))
                    .collect();
                let sub: Vec<PlayedNote> = notes_of(&flat.lanes, Lane::Sub, loop_ticks)
                    .into_iter()
                    .filter(|n| {
                        without
                            .iter()
                            .any(|&(a, b)| n.start_tick >= a && n.start_tick < b)
                    })
                    .collect();
                if notes.is_empty() && !sub.is_empty() {
                    label = Some(BASSLINE_808.to_owned());
                }
                if !sub.is_empty() {
                    notes.extend(sub);
                    notes.sort_by_key(|n| (n.start_tick, n.pitch));
                }
            }
            if notes.len() > crate::edit::MAX_NOTES {
                return None;
            }
            if !notes.is_empty() {
                let mut part = Part::new(kind, notes);
                part.label = label;
                parts.push(part);
            }
        }
        let chords = parts
            .iter()
            .find(|p| p.kind == PartKind::Chords)
            .map_or_else(Vec::new, |p| chords_of(&p.notes));
        // The Drums row (PRD FR-119): its hits on the style's drum machine — in Playable
        // voicing only what two hands and two feet play (owner instruction 109) — keeping the
        // strip's mix.
        let mut hits = crate::drums::hits_of(&flat.lanes, loop_ticks);
        if hits.len() > crate::model::MAX_DRUM_HITS {
            return None;
        }
        if voicing == Voicing::Playable {
            hits = crate::drums::playable(&hits, song.bpm);
        }
        let carried = mix.and_then(|m| m.drums.as_ref());
        let drums = (!hits.is_empty()).then(|| Drums {
            notes: hits,
            machine: crate::drums::SONG_MACHINE,
            muted: carried.is_some_and(|d| d.muted),
            solo: carried.is_some_and(|d| d.solo),
            level: carried.map_or(0.0, |d| d.level),
            pan: carried.map_or(0.0, |d| d.pan),
            played: false,
            swing: 0.0,
            raw: None,
            off_kit: Vec::new(),
            locked: false,
            take_seed: None,
            style: None,
        });
        let mut a = Arrangement {
            id: 0,
            origin: self.origin.clone(),
            bpm: song.bpm,
            time_sig: (song.time_sig_num, song.time_sig_den),
            key_root: song.key_root % 12,
            scale: song.scale,
            bars,
            ppq: PPQ,
            voicing,
            parts: crate::arrange::pianist(&parts, &chords, voicing),
            loop_ticks,
            lyrics: Vec::new(),
            drums,
        };
        if let Some(mix) = mix {
            carry_mix(&mut a.parts, mix);
        }
        number(&mut a);
        Some(a)
    }

    /// Section `index` alone, as its header drags it (PRD FR-118): the song's stage cut at the
    /// section's span and rebased to bar 1 — every part, at the section's own length, exactly
    /// what the song plays there. `None` past the song's sections, or for one with nothing in it.
    pub fn section_stage(&self, index: usize, mix: Option<&Arrangement>) -> Option<Arrangement> {
        let span = self.song.section_span(index)?;
        let (from, to) = (span.from_tick, span.to_tick);
        let mut a = self.stage(mix)?;
        let cut = |notes: &mut Vec<PlayedNote>| {
            notes.retain(|n| n.start_tick >= from && n.start_tick < to);
            for n in notes.iter_mut() {
                n.start_tick -= from;
                n.len_ticks = n.len_ticks.min(to - from - n.start_tick).max(1);
            }
        };
        for part in &mut a.parts {
            cut(&mut part.notes);
        }
        if let Some(drums) = &mut a.drums {
            cut(&mut drums.notes);
        }
        a.parts.retain(|p| !p.notes.is_empty());
        a.drums = a.drums.filter(|d| !d.notes.is_empty());
        a.bars = self.song.sections[index].bars;
        a.loop_ticks = to - from;
        number(&mut a);
        (!a.parts.is_empty() || a.drums.is_some()).then_some(a)
    }

    /// Each section's start (ticks) and its name as a DAW's marker shows it — its own, or its
    /// kind's — for the whole song's type-1 file (PRD FR-118).
    pub fn markers(&self) -> Vec<(u32, String)> {
        let bar = self.song.ticks_per_bar();
        (0..self.song.sections.len())
            .filter_map(|i| Some((self.song.sections[i].start_bar * bar, self.section_name(i)?)))
            .collect()
    }

    /// Section `index`'s name in a dragged file's name: its own, or its kind's.
    pub fn section_name(&self, index: usize) -> Option<String> {
        let section = self.song.sections.get(index)?;
        Some(
            edit::name_of(section)
                .map_or_else(|| kind_name(section.kind).to_owned(), str::to_owned),
        )
    }
}

/// A section kind's name as a DAW's marker or a file name shows it.
fn kind_name(kind: SectionKind) -> &'static str {
    match kind {
        SectionKind::Intro => "Intro",
        SectionKind::Verse => "Verse",
        SectionKind::PreChorus => "Pre-Chorus",
        SectionKind::Hook => "Hook",
        SectionKind::Bridge => "Bridge",
        SectionKind::Outro => "Outro",
    }
}

/// The chords a Chords part plays, read from its own notes (PRD FR-117): each
/// onset is a chord of the pitch classes struck there, its root the lowest,
/// held until the next. ⚠ A `Song` carries no chord plan at `shared-v19`; this
/// stands in for one until MIDI Master keeps the chord events per section.
pub fn chords_of(notes: &[PlayedNote]) -> Vec<ChordMark> {
    let mut chords: Vec<ChordMark> = Vec::new();
    let end = notes
        .iter()
        .map(|n| n.start_tick + n.len_ticks)
        .max()
        .unwrap_or(0);
    let mut i = 0;
    while i < notes.len() {
        let at = notes[i].start_tick;
        let mut struck: Vec<&PlayedNote> = notes[i..]
            .iter()
            .take_while(|n| n.start_tick == at)
            .collect();
        i += struck.len();
        struck.sort_by_key(|n| n.pitch);
        let root = struck[0].pitch % 12;
        let mut tones = vec![root];
        for n in &struck {
            if !tones.contains(&(n.pitch % 12)) {
                tones.push(n.pitch % 12);
            }
        }
        if let Some(last) = chords.last_mut() {
            last.len_ticks = at - last.start_tick;
        }
        chords.push(ChordMark {
            roman: String::new(),
            root,
            tones,
            start_tick: at,
            len_ticks: (end - at).max(1),
        });
    }
    chords
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chord_is_what_is_struck_together_its_root_the_lowest() {
        let n = |at, pitch| PlayedNote::new(0, at, 960, pitch, 90);
        // C E G at 0, then A C E at 1920.
        let notes = [
            n(0, 48),
            n(0, 52),
            n(0, 55),
            n(1920, 57),
            n(1920, 60),
            n(1920, 64),
        ];
        let chords = chords_of(&notes);
        assert_eq!(chords.len(), 2);
        assert_eq!(
            (chords[0].root, chords[0].tones.clone()),
            (0, vec![0, 4, 7])
        );
        assert_eq!((chords[0].start_tick, chords[0].len_ticks), (0, 1920));
        assert_eq!(
            (chords[1].root, chords[1].tones.clone()),
            (9, vec![9, 0, 4])
        );
        assert_eq!((chords[1].start_tick, chords[1].len_ticks), (1920, 960));
        assert!(chords_of(&[]).is_empty());
    }
}
