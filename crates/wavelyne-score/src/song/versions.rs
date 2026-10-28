//! Named versions of a song and what changed since (PRD FR-129): rewriting taught as a skill.
//! A version keeps the song, its words and its title as they were; the diff says, against the
//! song now, which lines of words changed, which sections came, went, moved, were renamed or
//! resized, and how many notes each part gained or lost in each section that stayed.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::edit::name_of;
use super::{SectionKind, Song, SongDoc, SongPart};
use crate::model::{Arrangement, PlayedNote};

/// The most versions a song keeps; the oldest goes when another is saved.
pub const MAX_VERSIONS: usize = 12;
/// The longest name a version may have.
pub const MAX_NAME: usize = 40;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    pub name: String,
    pub song: Song,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub words: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
}

/// Keep the song as it is now under `name` (the oldest let go past [`MAX_VERSIONS`]).
pub fn save(doc: &mut SongDoc, name: &str) -> Result<(), &'static str> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME {
        return Err("a version's name is 1 to 40 characters");
    }
    let version = Version {
        name: name.to_owned(),
        song: doc.song.clone(),
        words: doc.words.clone(),
        title: doc.title.clone(),
    };
    let versions = doc.versions.get_or_insert_with(Vec::new);
    versions.retain(|v| v.name != name);
    versions.push(version);
    let over = versions.len().saturating_sub(MAX_VERSIONS);
    versions.drain(..over);
    Ok(())
}

/// Keep the song as it is now under `label`, never in place of a version already kept: a name
/// taken is numbered (`Before Day 5 (2)` …).
pub fn save_new(doc: &mut SongDoc, label: &str) -> Result<(), &'static str> {
    let taken = |doc: &SongDoc, name: &str| {
        doc.versions
            .as_ref()
            .is_some_and(|v| v.iter().any(|x| x.name == name))
    };
    let mut name = label.to_owned();
    let mut n = 2;
    while taken(doc, &name) {
        name = format!("{label} ({n})");
        n += 1;
    }
    save(doc, &name)
}

/// One line of words that differs: its bar (from 0), before and now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WordsChange {
    pub bar: u16,
    pub before: String,
    pub now: String,
}

/// A section as a diff names it: its kind, and its own name if it has one (the page says a
/// kind's name in the producer's language).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Named {
    pub kind: SectionKind,
    pub name: Option<String>,
}

/// A section's change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "change",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SectionChange {
    Added {
        index: u16,
        name: Named,
    },
    Removed {
        index: u16,
        name: Named,
    },
    Moved {
        from: u16,
        to: u16,
        name: Named,
    },
    Renamed {
        index: u16,
        before: Named,
        now: Named,
    },
    Resized {
        index: u16,
        name: Named,
        before: u16,
        now: u16,
    },
    /// A part's notes in a section that stayed (the drums' too): how many came and went.
    Notes {
        index: u16,
        name: Named,
        part: SongPart,
        added: u16,
        removed: u16,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Diff {
    pub title: Option<(String, String)>,
    pub words: Vec<WordsChange>,
    pub sections: Vec<SectionChange>,
}

/// A section's identity to match across versions: its kind and its own name.
fn name(song: &Song, i: usize) -> Named {
    let s = &song.sections[i];
    Named {
        kind: s.kind,
        name: name_of(s).map(str::to_owned),
    }
}

fn key(song: &Song, i: usize) -> Named {
    name(song, i)
}

/// The longest run of sections both songs keep in the same order (by kind and name).
fn matched(a: &Song, b: &Song) -> Vec<(usize, usize)> {
    let (n, m) = (a.sections.len(), b.sections.len());
    let mut table = vec![vec![0u16; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            table[i][j] = if key(a, i) == key(b, j) {
                table[i + 1][j + 1] + 1
            } else {
                table[i + 1][j].max(table[i][j + 1])
            };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while i < n && j < m {
        if key(a, i) == key(b, j) {
            out.push((i, j));
            i += 1;
            j += 1;
        } else if table[i + 1][j] >= table[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

/// A section's notes, part by part, each as (pitch, start within the section, length), in order.
type SectionNotes = Vec<(SongPart, Vec<(u8, u32, u32)>)>;

/// A section's notes on the song's stage, the drums' with them.
fn notes(stage: Option<&Arrangement>, song: &Song, index: usize) -> SectionNotes {
    let (Some(stage), Some(span)) = (stage, song.section_span(index)) else {
        return Vec::new();
    };
    let (from, to) = (span.from_tick, span.to_tick);
    let within = |notes: &[PlayedNote]| {
        let mut ns: Vec<(u8, u32, u32)> = notes
            .iter()
            .filter(|n| n.start_tick >= from && n.start_tick < to)
            .map(|n| (n.pitch, n.start_tick - from, n.len_ticks))
            .collect();
        ns.sort_unstable();
        ns
    };
    stage
        .parts
        .iter()
        .map(|p| (crate::parts::engine_part(p.kind), within(&p.notes)))
        .chain(
            stage
                .drums
                .iter()
                .map(|d| (SongPart::Drums, within(&d.notes))),
        )
        .collect()
}

/// How many of `a` are not in `b`, both in order.
fn missing(a: &[(u8, u32, u32)], b: &[(u8, u32, u32)]) -> usize {
    let (mut j, mut n) = (0, 0);
    for x in a {
        while j < b.len() && b[j] < *x {
            j += 1;
        }
        if j < b.len() && b[j] == *x {
            j += 1;
        } else {
            n += 1;
        }
    }
    n
}

/// What changed from `before` to `now`.
pub fn diff(before: &Version, now: &SongDoc) -> Diff {
    let mut out = Diff::default();
    let (bt, nt) = (
        before.title.clone().unwrap_or_default(),
        now.title.clone().unwrap_or_default(),
    );
    if bt != nt {
        out.title = Some((bt, nt));
    }
    let (bw, nw) = (
        before.words.clone().unwrap_or_default(),
        now.words.clone().unwrap_or_default(),
    );
    let (bl, nl): (Vec<&str>, Vec<&str>) = (bw.lines().collect(), nw.lines().collect());
    for bar in 0..bl.len().max(nl.len()) {
        let (b, n) = (
            bl.get(bar).map_or("", |l| l.trim()),
            nl.get(bar).map_or("", |l| l.trim()),
        );
        if b != n {
            out.words.push(WordsChange {
                bar: bar as u16,
                before: b.to_owned(),
                now: n.to_owned(),
            });
        }
    }
    let (a, b) = (&before.song, &now.song);
    let mut pairs = matched(a, b);
    let kept_a: Vec<usize> = pairs.iter().map(|p| p.0).collect();
    let kept_b: Vec<usize> = pairs.iter().map(|p| p.1).collect();
    let removed: Vec<usize> = (0..a.sections.len())
        .filter(|i| !kept_a.contains(i))
        .collect();
    let added: Vec<usize> = (0..b.sections.len())
        .filter(|j| !kept_b.contains(j))
        .collect();
    // A section that left one place and arrived at another with the same kind and name moved.
    // One that left a place another of its kind arrived at was renamed there.
    let mut moved_to = Vec::new();
    for &i in &removed {
        if let Some(&j) = added
            .iter()
            .find(|&&j| key(a, i) == key(b, j) && !moved_to.contains(&j))
        {
            moved_to.push(j);
            out.sections.push(SectionChange::Moved {
                from: i as u16,
                to: j as u16,
                name: name(a, i),
            });
        } else if added.contains(&i)
            && !moved_to.contains(&i)
            && a.sections[i].kind == b.sections[i].kind
        {
            moved_to.push(i);
            pairs.push((i, i));
        } else {
            out.sections.push(SectionChange::Removed {
                index: i as u16,
                name: name(a, i),
            });
        }
    }
    for &j in added.iter().filter(|j| !moved_to.contains(j)) {
        out.sections.push(SectionChange::Added {
            index: j as u16,
            name: name(b, j),
        });
    }
    // Each song staged once, the version's as the song now would play it.
    let was = SongDoc {
        song: a.clone(),
        origin: now.origin.clone(),
        voicing: now.voicing,
        words: None,
        title: None,
        versions: None,
    };
    let (stage_a, stage_b) = (
        was.checked_stage().ok().flatten(),
        now.checked_stage().ok().flatten(),
    );
    for (i, j) in pairs {
        let (sa, sb) = (&a.sections[i], &b.sections[j]);
        if name_of(sa) != name_of(sb) {
            out.sections.push(SectionChange::Renamed {
                index: j as u16,
                before: name(a, i),
                now: name(b, j),
            });
        }
        if sa.bars != sb.bars {
            out.sections.push(SectionChange::Resized {
                index: j as u16,
                name: name(b, j),
                before: sa.bars,
                now: sb.bars,
            });
        }
        let (na, nb) = (notes(stage_a.as_ref(), a, i), notes(stage_b.as_ref(), b, j));
        // Every part either version plays there: one gone from the whole song is a change too.
        let mut parts: Vec<SongPart> = na.iter().chain(&nb).map(|(p, _)| *p).collect();
        parts.sort_unstable();
        parts.dedup();
        for part in parts {
            let of = |n: &SectionNotes| {
                n.iter()
                    .find(|(p, _)| *p == part)
                    .map_or(Vec::new(), |(_, x)| x.clone())
            };
            let (before_notes, now_notes) = (of(&na), of(&nb));
            let added = missing(&now_notes, &before_notes);
            let removed = missing(&before_notes, &now_notes);
            if added + removed > 0 {
                out.sections.push(SectionChange::Notes {
                    index: j as u16,
                    name: name(b, j),
                    part,
                    added: added as u16,
                    removed: removed as u16,
                });
            }
        }
    }
    out
}
