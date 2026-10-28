//! The Song view's edits (PRD FR-113; roadmap TASK-281): every change the
//! timeline makes to a song, each one step the producer can take back.
//!
//! Freally MIDI Master's clip rules (its `SongTimeline/clips.ts`, read from its
//! code), and what MIDI Master never built: sections added, inserted, moved,
//! re-kinded, renamed and deleted by hand, and a clip made unique.
//!
//! ⛔ **Clips are references.** Sections of one kind share one clip (MIDI
//! Master's arranger writes them so), so an edit moves `Section`s and
//! `PatternRef`s and never touches a clip's notes — a clip's length and fade
//! live on its reference, so shortening one verse's never shortens the next.
//! Only *Make unique* copies a clip, which is the whole point of it.
//!
//! ⛔ **Every edit re-lays the sections end to end**, so no edit leaves a gap or
//! an overlap the ruler would draw and the tiling would disagree with.

use std::collections::{BTreeMap, BTreeSet};

use engine::pattern::{Fade, LaneTrack, Note, Part, PatternRef, Section, SectionKind, Song};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{SongDoc, MAX_BARS};
use crate::model::{Arrangement, Origin, Part as ModelPart, PartKind, PlayedNote, Voicing, PPQ};

/// The most sections a song holds: MIDI Master's arranger's own cap, which
/// `check_song` holds a song to.
pub const MAX_SECTIONS: usize = 64;
/// The most beats a section may drop out for at its end: one bar of 8/8, never
/// the whole section.
pub const MAX_DROP_OUT_BEATS: u8 = 8;
/// The longest name a section is given.
pub const MAX_NAME: usize = 40;
/// The steps kept to take back.
pub const MAX_UNDO: usize = 100;

/// Which clip: its section, and the part's row it sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Clip {
    pub section: usize,
    pub part: Part,
}

/// A clip on the clipboard: its reference whole, so its length and fade land
/// with it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Copied {
    pub part: Part,
    pub reference: PatternRef,
}

/// One edit to the song.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum SongEdit {
    /// A new, empty section of `kind` and `bars`, placed at `at` (0 is first;
    /// the song's length is last): add, insert before, insert after.
    AddSection {
        at: usize,
        kind: SectionKind,
        bars: u16,
    },
    /// A copy of section `index` right after it, playing the same clips.
    CloneSection {
        index: usize,
    },
    DeleteSection {
        index: usize,
    },
    /// Section `from` moved to sit at `to`.
    MoveSection {
        from: usize,
        to: usize,
    },
    SetKind {
        index: usize,
        kind: SectionKind,
    },
    /// The section's own name; empty is its kind's.
    Rename {
        index: usize,
        name: String,
    },
    ResizeSection {
        index: usize,
        bars: u16,
    },
    /// The beats of silence at the section's end, into the next.
    SetDropOut {
        index: usize,
        beats: u8,
    },
    /// Whether the section fades across its length.
    SetDecay {
        index: usize,
        on: bool,
    },
    /// How many bars of its clip the row plays before it repeats.
    ResizeClip {
        clip: Clip,
        bars: u16,
    },
    /// The clip's fade in and out, held inside its section (the engine's clamp).
    SetFade {
        clip: Clip,
        fade: Fade,
    },
    /// Clips taken out of their sections; the sections stay.
    DeleteClips {
        clips: Vec<Clip>,
    },
    /// Copied clips laid on section `section`, each on its own part's row.
    PasteClips {
        section: usize,
        clips: Vec<Copied>,
    },
    /// Clips picked up from section `from` and put down on `to`, every one
    /// keeping its distance from the one grabbed.
    MoveClips {
        clips: Vec<Clip>,
        from: usize,
        to: usize,
    },
    /// Each named clip given a copy of its own, so it no longer shares.
    MakeUnique {
        clips: Vec<Clip>,
    },
    /// The part editor's edit on a clip's notes (PRD FR-080 in the song; owner instruction
    /// 63): added (drawn, pasted, cloned, played in), taken away, moved or lengthened — in the
    /// clip itself, so every section sharing it hears it (Make unique first, to edit one
    /// alone). The notes are numbered as [`clip_notes`] numbers them.
    Notes {
        clip: Clip,
        edit: crate::edit::Edit,
    },
    /// A part switched off in one section (PRD FR-129, subtractive arranging): its clip taken
    /// off the section and kept with it, to come back as it was when switched on.
    PartOff {
        index: usize,
        part: Part,
    },
    /// A part switched back on in its section: the clip it played.
    PartOn {
        index: usize,
        part: Part,
    },
}

/// The mark a section keeps a switched-off part's clip under, among its markers: never a name,
/// never written to a file (`name_of`, `SongDoc::section_name`).
pub const PARKED: char = '\u{1}';

/// The clips a section has switched off, by part.
pub fn parked(section: &Section) -> Vec<(Part, PatternRef)> {
    section
        .markers
        .iter()
        .filter_map(|m| m.strip_prefix(PARKED))
        .filter_map(|json| serde_json::from_str(json).ok())
        .collect()
}

/// A section's own name: its first marker that is not a parked clip.
pub fn name_of(section: &Section) -> Option<&str> {
    section
        .markers
        .iter()
        .find(|m| !m.starts_with(PARKED))
        .map(String::as_str)
}

/// Why an edit was refused.
pub type Refused = &'static str;

/// Apply `edit` to `song`. An edit naming nothing that exists is refused; one
/// that changes nothing leaves the song as it was.
// ⚠ `(1..)` never ends and a song holds finitely many clips, so an unused id is always found.
#[allow(clippy::expect_used)]
pub fn apply(song: &mut Song, edit: &SongEdit) -> Result<(), Refused> {
    let count = song.sections.len();
    let section = |index: usize| -> Result<usize, Refused> {
        (index < count).then_some(index).ok_or("no such section")
    };
    match edit {
        SongEdit::AddSection { at, kind, bars } => {
            if count >= MAX_SECTIONS {
                return Err("a song holds at most 64 sections");
            }
            song.sections.insert(
                (*at).min(count),
                Section {
                    kind: *kind,
                    start_bar: 0,
                    bars: section_bars(*bars),
                    patterns: BTreeMap::new(),
                    drop_out_beats: 0,
                    decay: false,
                    markers: Vec::new(),
                },
            );
        }
        SongEdit::CloneSection { index } => {
            let index = section(*index)?;
            if count >= MAX_SECTIONS {
                return Err("a song holds at most 64 sections");
            }
            let copy = song.sections[index].clone();
            song.sections.insert(index + 1, copy);
        }
        SongEdit::DeleteSection { index } => {
            song.sections.remove(section(*index)?);
        }
        SongEdit::MoveSection { from, to } => {
            let moved = song.sections.remove(section(*from)?);
            song.sections.insert((*to).min(count - 1), moved);
        }
        SongEdit::SetKind { index, kind } => song.sections[section(*index)?].kind = *kind,
        SongEdit::Rename { index, name } => {
            let name = name.trim();
            if name.chars().count() > MAX_NAME {
                return Err("a section's name is at most 40 characters");
            }
            let markers = &mut song.sections[section(*index)?].markers;
            // The parked clips stay; the name is the first marker.
            markers.retain(|m| m.starts_with(PARKED));
            if !name.is_empty() {
                markers.insert(0, name.to_owned());
            }
        }
        SongEdit::ResizeSection { index, bars } => {
            let index = section(*index)?;
            song.sections[index].bars = section_bars(*bars);
            let most = drop_out_most(song, index);
            let s = &mut song.sections[index];
            s.drop_out_beats = s.drop_out_beats.min(most);
        }
        SongEdit::SetDropOut { index, beats } => {
            let index = section(*index)?;
            song.sections[index].drop_out_beats = (*beats).min(drop_out_most(song, index));
        }
        SongEdit::SetDecay { index, on } => song.sections[section(*index)?].decay = *on,
        SongEdit::ResizeClip { clip, bars } => {
            let full = clip_of(song, *clip)
                .and_then(|r| song.patterns.get(&r.pattern_id))
                .map(|p| p.bars)
                .ok_or("no such clip")?;
            let bars = (*bars).clamp(1, full.max(1));
            // Back to the clip's own length is no resize at all.
            let next = (bars != full).then_some(bars);
            reference(song, *clip).ok_or("no such clip")?.bars = next;
        }
        SongEdit::SetFade { clip, fade } => {
            let room = fade_beats(song, clip.section);
            let fade = fade.clamped(room);
            reference(song, *clip).ok_or("no such clip")?.fade = (!fade.is_none()).then_some(fade);
        }
        SongEdit::DeleteClips { clips } => {
            for clip in clips {
                if let Some(s) = song.sections.get_mut(clip.section) {
                    s.patterns.remove(&clip.part);
                }
            }
        }
        SongEdit::PasteClips { section: at, clips } => {
            let at = section(*at)?;
            for copied in clips {
                // ⛔ Never a reference to a clip the song no longer holds: it
                // would draw as an empty row and play as silence.
                if song.patterns.contains_key(&copied.reference.pattern_id) {
                    song.sections[at]
                        .patterns
                        .insert(copied.part, copied.reference.clone());
                }
            }
        }
        SongEdit::MoveClips { clips, from, to } => move_clips(song, clips, *from, *to)?,
        SongEdit::Notes { clip, edit } => {
            section(clip.section)?;
            let (kind, notes, length) = clip_notes(song, *clip).ok_or("no clip there to edit")?;
            let id = clip_of(song, *clip)
                .map(|r| r.pattern_id.clone())
                .ok_or("no clip there to edit")?;
            let lane = crate::parts::lane(kind);
            let pattern = song.patterns.get(&id).ok_or("no such clip")?;
            let originals: Vec<Note> = pattern
                .lanes
                .iter()
                .filter(|t| t.lane == lane)
                .flat_map(|t| t.notes.iter().cloned())
                .collect();
            let mut editing = editing(song, kind, notes, length);
            crate::edit::apply(&mut editing, kind, edit)?;
            // The notes kept are the clip's own, moved; the new ones the editor's.
            let edited: Vec<Note> = editing.parts[0]
                .notes
                .iter()
                .map(|n| {
                    let mut note = usize::try_from(n.id)
                        .ok()
                        .and_then(|i| originals.get(i))
                        .cloned()
                        .unwrap_or_else(|| n.to_engine());
                    note.start_tick = n.start_tick;
                    note.len_ticks = n.len_ticks;
                    note.pitch = n.pitch;
                    note.vel = n.vel;
                    note
                })
                .collect();
            let pattern = song.patterns.get_mut(&id).ok_or("no such clip")?;
            match pattern.lanes.iter().position(|t| t.lane == lane) {
                Some(at) => {
                    pattern.lanes[at].notes = edited;
                    let mut index = 0;
                    pattern.lanes.retain(|t| {
                        index += 1;
                        t.lane != lane || index - 1 == at
                    });
                }
                None => pattern.lanes.push(LaneTrack {
                    lane,
                    notes: edited,
                }),
            }
        }
        SongEdit::MakeUnique { clips } => {
            for clip in clips {
                let Some(old) = clip_of(song, *clip).map(|r| r.pattern_id.clone()) else {
                    continue;
                };
                let Some(mut copy) = song.patterns.get(&old).cloned() else {
                    continue;
                };
                let id = (1..)
                    .map(|n| format!("{old}~{n}"))
                    .find(|id| !song.patterns.contains_key(id))
                    .expect("an unused id");
                copy.id.clone_from(&id);
                song.patterns.insert(id.clone(), copy);
                if let Some(r) = reference(song, *clip) {
                    r.pattern_id = id;
                }
            }
        }
        SongEdit::PartOff { index, part } => {
            let index = section(*index)?;
            let s = &mut song.sections[index];
            let r = s.patterns.remove(part).ok_or("nothing plays there")?;
            let json =
                serde_json::to_string(&(part, &r)).map_err(|_| "that clip cannot be kept")?;
            // A part switched off again (a clip played into it meanwhile) keeps only its newest.
            s.markers.retain(|m| {
                m.strip_prefix(PARKED)
                    .and_then(|json| serde_json::from_str::<(Part, PatternRef)>(json).ok())
                    .is_none_or(|(p, _)| p != *part)
            });
            s.markers.push(format!("{PARKED}{json}"));
        }
        SongEdit::PartOn { index, part } => {
            let index = section(*index)?;
            let s = &mut song.sections[index];
            if s.patterns.contains_key(part) {
                return Err("a clip already plays there");
            }
            let at = s
                .markers
                .iter()
                .position(|m| {
                    m.strip_prefix(PARKED)
                        .and_then(|json| serde_json::from_str::<(Part, PatternRef)>(json).ok())
                        .is_some_and(|(p, _)| p == *part)
                })
                .ok_or("that part is not switched off there")?;
            let (_, r) = serde_json::from_str::<(Part, PatternRef)>(
                s.markers[at].strip_prefix(PARKED).unwrap_or_default(),
            )
            .map_err(|_| "that clip cannot be read")?;
            if !song.patterns.contains_key(&r.pattern_id) {
                return Err("that clip is gone");
            }
            let s = &mut song.sections[index];
            s.markers.remove(at);
            s.patterns.insert(*part, r);
        }
    }
    retile(song);
    prune(song);
    Ok(())
}

/// A section's length held to one bar at least and the stage's at most.
fn section_bars(bars: u16) -> u16 {
    bars.clamp(1, MAX_BARS as u16)
}

/// The stage's part an engine part plays as (the drums have no editor yet).
/// The stage's part an engine part plays as; the drums play on a row of their own.
pub fn kind_of(part: Part) -> Option<PartKind> {
    match part {
        Part::Chords => Some(PartKind::Chords),
        Part::Melody => Some(PartKind::Melody),
        Part::Counter => Some(PartKind::Counter),
        Part::Bass => Some(PartKind::Bass),
        Part::Drums => None,
    }
}

/// A clip's notes as the part editor works on them (PRD FR-080 in the song): its part's lane
/// in the clip's own order, each numbered by its place, folded onto the keyboard — with the
/// part it plays as and the clip's length in ticks. `None` for no clip there, or the drums'.
pub fn clip_notes(song: &Song, clip: Clip) -> Option<(PartKind, Vec<PlayedNote>, u32)> {
    let kind = kind_of(clip.part)?;
    let pattern = song.patterns.get(&clip_of(song, clip)?.pattern_id)?;
    let lane = crate::parts::lane(kind);
    let length = (u32::from(pattern.bars) * song.ticks_per_bar()).max(1);
    let notes = pattern
        .lanes
        .iter()
        .filter(|t| t.lane == lane)
        .flat_map(|t| &t.notes)
        .zip(0u32..)
        .map(|(n, id)| PlayedNote {
            id,
            start_tick: n.start_tick,
            len_ticks: n.len_ticks.max(1),
            pitch: crate::parts::fold(n.pitch),
            vel: n.vel.clamp(1, 127),
            slide_to: None,
            slide_ms: None,
            slide_overlap_ticks: None,
        })
        .collect();
    Some((kind, notes, length))
}

/// One part's `notes` as an arrangement `length` ticks long in the song's key, tempo and
/// metre: what the part editor's edits apply to.
fn editing(song: &Song, kind: PartKind, notes: Vec<PlayedNote>, length: u32) -> Arrangement {
    Arrangement {
        id: 0,
        origin: Origin::Hand,
        bpm: song.bpm,
        time_sig: (song.time_sig_num, song.time_sig_den),
        key_root: song.key_root % 12,
        scale: song.scale,
        bars: u16::try_from(length / song.ticks_per_bar().max(1))
            .unwrap_or(u16::MAX)
            .max(1),
        ppq: PPQ,
        voicing: Voicing::Raw,
        parts: vec![ModelPart::new(kind, notes)],
        loop_ticks: length,
        lyrics: Vec::new(),
        drums: None,
    }
}

fn clip_of(song: &Song, clip: Clip) -> Option<&PatternRef> {
    song.sections.get(clip.section)?.patterns.get(&clip.part)
}

fn reference(song: &mut Song, clip: Clip) -> Option<&mut PatternRef> {
    song.sections
        .get_mut(clip.section)?
        .patterns
        .get_mut(&clip.part)
}

/// The beats a clip's fades run across: its whole section, in quarter notes as
/// the shared tiling measures it (not the ruler's beats, which differ in 6/8).
fn fade_beats(song: &Song, section: usize) -> f32 {
    let bars = song.sections.get(section).map_or(0, |s| s.bars.max(1));
    f32::from(bars) * f32::from(song.time_sig_num.max(1)) * 4.0
        / f32::from(song.time_sig_den.max(1))
}

/// The most beats section `index` may drop out for: [`MAX_DROP_OUT_BEATS`], and always a
/// beat less than the section holds (the metre's beats), so it never falls silent whole.
fn drop_out_most(song: &Song, index: usize) -> u8 {
    let beats = u32::from(song.sections[index].bars) * u32::from(song.time_sig_num.max(1));
    u8::try_from(beats.saturating_sub(1))
        .unwrap_or(u8::MAX)
        .min(MAX_DROP_OUT_BEATS)
}

/// MIDI Master's move: every clip keeps its distance from the one grabbed, the
/// distance held so nothing falls off either end, every clip lifted before any
/// lands (a section holds one clip a part).
fn move_clips(song: &mut Song, clips: &[Clip], from: usize, to: usize) -> Result<(), Refused> {
    let count = song.sections.len();
    if clips.is_empty() || to >= count || from >= count || clips.iter().any(|c| c.section >= count)
    {
        return Err("no such section");
    }
    let last = count as isize - 1;
    let lowest = clips.iter().map(|c| c.section).min().unwrap_or(0) as isize;
    let highest = clips.iter().map(|c| c.section).max().unwrap_or(0) as isize;
    let shift = (to as isize - from as isize).clamp(-lowest, last - highest);
    if shift == 0 {
        return Ok(());
    }
    let lifted: Vec<(usize, Part, PatternRef)> = clips
        .iter()
        .filter_map(|&c| {
            let r = clip_of(song, c)?.clone();
            Some(((c.section as isize + shift) as usize, c.part, r))
        })
        .collect();
    for clip in clips {
        if let Some(s) = song.sections.get_mut(clip.section) {
            s.patterns.remove(&clip.part);
        }
    }
    for (at, part, r) in lifted {
        song.sections[at].patterns.insert(part, r);
    }
    Ok(())
}

/// The sections laid end to end from bar 0, in their order.
pub fn retile(song: &mut Song) {
    let mut start = 0;
    for section in &mut song.sections {
        section.start_bar = start;
        start += u32::from(section.bars);
    }
}

/// The store keeps only the clips some section plays.
pub fn prune(song: &mut Song) {
    let used: BTreeSet<String> = song
        .sections
        .iter()
        .flat_map(|s| {
            s.patterns
                .values()
                .map(|r| r.pattern_id.clone())
                .chain(parked(s).into_iter().map(|(_, r)| r.pattern_id))
        })
        .collect();
    song.patterns.retain(|id, _| used.contains(id));
}

/// One step to take back or do again: the song as it was, and — where the step changed them
/// too (a version brought back, PRD FR-129) — its words and title. The words are not a step of
/// their own (FR-091): only a step that changed them with the notes carries them.
#[derive(Debug)]
struct Step {
    song: Song,
    text: Option<(Option<String>, Option<String>)>,
}

/// The steps the producer can take back and do again: the song before each.
#[derive(Debug, Default)]
pub struct History {
    done: Vec<Step>,
    undone: Vec<Step>,
}

impl History {
    /// `before` kept as one step, now that the song has moved on from it. A
    /// step that changed nothing is not kept.
    pub fn record(&mut self, before: Song, now: &Song) {
        if before != *now {
            self.keep(Step {
                song: before,
                text: None,
            });
        }
    }

    /// `before` kept as one step that changed the words and title with the song.
    pub fn record_with_text(&mut self, before: &SongDoc, now: &SongDoc) {
        if before.song != now.song || before.words != now.words || before.title != now.title {
            self.keep(Step {
                song: before.song.clone(),
                text: Some((before.words.clone(), before.title.clone())),
            });
        }
    }

    fn keep(&mut self, step: Step) {
        self.done.push(step);
        if self.done.len() > MAX_UNDO {
            self.done.remove(0);
        }
        self.undone.clear();
    }

    /// The last step taken back on `doc`, what it was kept to do again; `false` with none.
    pub fn undo(&mut self, doc: &mut SongDoc) -> bool {
        swap(&mut self.done, &mut self.undone, doc)
    }

    /// The last step taken back done again on `doc`; `false` with none.
    pub fn redo(&mut self, doc: &mut SongDoc) -> bool {
        swap(&mut self.undone, &mut self.done, doc)
    }

    /// Whether there is a step to take back, and one to do again.
    pub fn can(&self) -> (bool, bool) {
        (!self.done.is_empty(), !self.undone.is_empty())
    }

    /// Forget every step: another song is on the timeline.
    pub fn clear(&mut self) {
        self.done.clear();
        self.undone.clear();
    }
}

/// `doc` taken to the last step of `from`, what it was kept on `to`.
fn swap(from: &mut Vec<Step>, to: &mut Vec<Step>, doc: &mut SongDoc) -> bool {
    let Some(back) = from.pop() else {
        return false;
    };
    let text = back
        .text
        .as_ref()
        .map(|_| (doc.words.clone(), doc.title.clone()));
    to.push(Step {
        song: std::mem::replace(&mut doc.song, back.song),
        text,
    });
    if let Some((words, title)) = back.text {
        doc.words = words;
        doc.title = title;
    }
    true
}
