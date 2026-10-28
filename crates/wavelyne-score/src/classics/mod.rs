//! The classics (PRD FR-037; owner instruction 52): public-domain songs to
//! learn, each our own plain arrangement for two hands — the melody in the
//! right, the chords in the left — compiled in from `<id>.json`, which
//! `scripts/build-classics.mjs` writes from `art/classics/*.abc`.
//!
//! ⛔ Play-only: a classic's arrangement has origin [`Origin::Classic`], and a
//! session keeps only its id (PRD § 3). What may leave the app — the chords
//! alone — is the drag's rule (owner instructions 53 and 56).
//!
//! The files hold what the stage shows and plays: the title, the credit, the
//! year and the notes. Where each song comes from is `SOURCES.md`, never the
//! binary (owner instruction 31).

use std::sync::OnceLock;

use serde::Deserialize;

use crate::model::{
    bar_ticks, Arrangement, Lyrics, Origin, Part, PartKind, PlayedNote, Scale, Voicing, PPQ,
};

mod files;

/// One classic, as its file holds it.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Classic {
    pub id: String,
    pub title: String,
    /// The composer, lyricist or "Traditional", with the first publication.
    pub credit: String,
    /// The year the tune was first published.
    pub year: u16,
    pub bpm: f32,
    pub time_sig: (u8, u8),
    pub key_root: u8,
    scale: FileScale,
    pub bars: u16,
    parts: Vec<FilePart>,
    /// The melody's public-domain words, a line to a bar (owner instruction 92); none for a tune without.
    #[serde(default)]
    pub lyrics: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
enum FileScale {
    Major,
    Minor,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FilePart {
    kind: PartKind,
    /// `[start_tick, len_ticks, pitch, vel]` at [`PPQ`].
    notes: Vec<[u32; 4]>,
}

/// Every classic, in the shelf's order: read once, on first use.
///
/// # Panics
/// If a compiled-in file does not read — which `core/tests/classics.rs` keeps
/// from ever shipping.
// ⚠ The classics are compiled in, and `tests/classics.rs` reads every one: a classic that does
// not read is a red test, never a failure a user meets.
#[allow(clippy::expect_used)]
pub fn all() -> &'static [Classic] {
    static ALL: OnceLock<Vec<Classic>> = OnceLock::new();
    ALL.get_or_init(|| {
        files::FILES
            .iter()
            .map(|text| serde_json::from_str(text).expect("a classic reads"))
            .collect()
    })
}

/// The classic `id`, if there is one.
pub fn by_id(id: &str) -> Option<&'static Classic> {
    all().iter().find(|c| c.id == id)
}

impl Classic {
    /// One part's notes as the file holds them — `[start_tick, len_ticks, pitch, vel]` at
    /// [`PPQ`] — or none when the classic has no such part (the lesson course's classic bars).
    pub fn notes(&self, kind: PartKind) -> &[[u32; 4]] {
        self.parts
            .iter()
            .find(|p| p.kind == kind)
            .map_or(&[], |p| p.notes.as_slice())
    }

    /// Whether it is in a minor key.
    pub fn minor(&self) -> bool {
        matches!(self.scale, FileScale::Minor)
    }

    /// The parts present, in sheet order.
    pub fn part_kinds(&self) -> Vec<PartKind> {
        self.parts.iter().map(|p| p.kind).collect()
    }

    /// Where its arrangement comes from.
    pub fn origin(&self) -> Origin {
        Origin::Classic {
            id: self.id.clone(),
        }
    }

    /// The song as an arrangement on the stage.
    pub fn arrangement(&self) -> Arrangement {
        let parts = self
            .parts
            .iter()
            .enumerate()
            .map(|(k, part)| {
                let notes = part
                    .notes
                    .iter()
                    .enumerate()
                    .map(|(i, &[start, len, pitch, vel])| {
                        PlayedNote::new((k * 10_000 + i) as u32, start, len, pitch as u8, vel as u8)
                    });
                Part::new(part.kind, notes.collect())
            })
            .collect();
        Arrangement {
            id: 0,
            origin: self.origin(),
            bpm: self.bpm,
            time_sig: self.time_sig,
            key_root: self.key_root,
            scale: match self.scale {
                FileScale::Major => Scale::Major,
                FileScale::Minor => Scale::NaturalMinor,
            },
            bars: self.bars,
            ppq: PPQ,
            voicing: Voicing::Playable,
            parts,
            loop_ticks: u32::from(self.bars) * bar_ticks(self.time_sig),
            lyrics: self
                .lyrics
                .iter()
                .map(|text| Lyrics {
                    part: PartKind::Melody,
                    text: text.clone(),
                })
                .collect(),
            drums: None,
        }
    }
}
