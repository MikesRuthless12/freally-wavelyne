//! The part editor's edits (owner instructions 63, 68; roadmap TASK-320):
//! notes added (drawn, pasted, cloned, played in), taken away, moved and
//! lengthened — each one step the producer can take back and do again.
//!
//! ⛔ The bridge applies them to the part on stage and nowhere else: a
//! classic's or a matched part's drag rule is the melody check's, and an edit
//! never frees it (the bridge keeps the record's own locks beside the edit's).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::model::{Arrangement, PartKind, PlayedNote, PIANO_HIGH, PIANO_LOW};

/// The most notes one part may hold.
pub const MAX_NOTES: usize = 4096;
/// The shortest a note is lengthened or shortened to: a 1/64 at PPQ 960.
pub const MIN_LEN: u32 = 60;
/// The steps kept to take back.
pub const MAX_UNDO: usize = 200;

/// A note the editor writes: where, how long, which key, how hard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NewNote {
    pub start_tick: u32,
    pub len_ticks: u32,
    pub pitch: u8,
    pub vel: u8,
}

/// One edit to one part.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Edit {
    /// New notes: drawn, pasted, cloned or played in.
    Add { notes: Vec<NewNote> },
    /// Notes taken away: Delete, or the right button's sweep.
    Remove { ids: Vec<u32> },
    /// Notes moved together by `ticks` and `keys`, held inside the song and
    /// the keyboard as a group.
    Move {
        ids: Vec<u32>,
        ticks: i32,
        keys: i32,
    },
    /// Notes lengthened (or shortened) by `ticks`, never past the song's end
    /// nor below a 1/64 (a shorter note is not made shorter).
    Resize { ids: Vec<u32>, ticks: i32 },
}

/// Why an edit was refused.
pub type Refused = &'static str;

/// `part`'s notes in `a`.
fn notes_of(a: &mut Arrangement, part: PartKind) -> Result<&mut Vec<PlayedNote>, Refused> {
    a.parts
        .iter_mut()
        .find(|p| p.kind == part)
        .map(|p| &mut p.notes)
        .ok_or("no such part")
}

/// `ids` as a set, each a note of `notes`, and at least one.
fn known(notes: &[PlayedNote], ids: &[u32]) -> Result<BTreeSet<u32>, Refused> {
    let ids: BTreeSet<u32> = ids.iter().copied().collect();
    if ids.is_empty() {
        return Err("no notes named");
    }
    let found = notes.iter().filter(|n| ids.contains(&n.id)).count();
    if found == ids.len() {
        Ok(ids)
    } else {
        Err("a note not in this part")
    }
}

/// `value` moved by `by`, held to `low..=high`.
fn shifted(value: u32, by: i64, low: u32, high: u32) -> u32 {
    let moved = i64::from(value).saturating_add(by);
    u32::try_from(moved.clamp(i64::from(low), i64::from(high))).unwrap_or(low)
}

/// Apply `edit` to `part` of `a`. Returns the ids given to added notes, in
/// the order they were sent.
pub fn apply(a: &mut Arrangement, part: PartKind, edit: &Edit) -> Result<Vec<u32>, Refused> {
    let song = a.loop_ticks;
    let next = a.next_note_id();
    let notes = notes_of(a, part)?;
    let mut added = Vec::new();
    match edit {
        Edit::Add { notes: new } => {
            if new.is_empty() {
                return Err("no notes named");
            }
            if notes.len() + new.len() > MAX_NOTES {
                return Err("too many notes");
            }
            for (i, n) in new.iter().enumerate() {
                if n.start_tick >= song
                    || n.len_ticks == 0
                    || !(PIANO_LOW..=PIANO_HIGH).contains(&n.pitch)
                    || !(1..=127).contains(&n.vel)
                {
                    return Err("a note outside the song or the keyboard");
                }
                let id = next + u32::try_from(i).map_err(|_| "too many notes")?;
                let len = n.len_ticks.min(song - n.start_tick);
                notes.push(PlayedNote::new(id, n.start_tick, len, n.pitch, n.vel));
                added.push(id);
            }
        }
        Edit::Remove { ids } => {
            let ids = known(notes, ids)?;
            notes.retain(|n| !ids.contains(&n.id));
        }
        Edit::Move { ids, ticks, keys } => {
            let ids = known(notes, ids)?;
            let (mut first, mut end, mut low, mut high) = (song, 0, PIANO_HIGH, PIANO_LOW);
            for n in notes.iter().filter(|n| ids.contains(&n.id)) {
                first = first.min(n.start_tick);
                end = end.max(n.start_tick + n.len_ticks);
                low = low.min(n.pitch);
                high = high.max(n.pitch);
            }
            // The group stays whole: the delta stops where its first note
            // meets the song's start or its last the song's end.
            let ticks =
                i64::from(*ticks).clamp(-i64::from(first), i64::from(song.saturating_sub(end)));
            let keys = (*keys).clamp(
                i32::from(PIANO_LOW) - i32::from(low),
                i32::from(PIANO_HIGH) - i32::from(high),
            );
            for n in notes.iter_mut().filter(|n| ids.contains(&n.id)) {
                n.start_tick = shifted(n.start_tick, ticks, 0, song - 1);
                n.pitch = shifted(
                    u32::from(n.pitch),
                    i64::from(keys),
                    u32::from(PIANO_LOW),
                    u32::from(PIANO_HIGH),
                )
                .try_into()
                .unwrap_or(n.pitch);
            }
        }
        Edit::Resize { ids, ticks } => {
            let ids = known(notes, ids)?;
            for n in notes.iter_mut().filter(|n| ids.contains(&n.id)) {
                // A note ringing past the song's end (a project's) is held to it.
                let ceiling = song.saturating_sub(n.start_tick).max(1);
                let floor = MIN_LEN.min(n.len_ticks).min(ceiling);
                n.len_ticks = shifted(n.len_ticks, i64::from(*ticks), floor, ceiling);
            }
        }
    }
    notes.sort_by_key(|n| (n.start_tick, n.pitch, n.id));
    Ok(added)
}

/// The steps the producer can take back and do again: each a part's notes
/// as they were before the step.
#[derive(Debug, Default)]
pub struct Edits {
    done: Vec<(PartKind, Vec<PlayedNote>)>,
    undone: Vec<(PartKind, Vec<PlayedNote>)>,
}

impl Edits {
    /// Apply `edit` as one step. A step that changes nothing is not kept.
    pub fn apply(
        &mut self,
        a: &mut Arrangement,
        part: PartKind,
        edit: &Edit,
    ) -> Result<Vec<u32>, Refused> {
        let before = notes_of(a, part)?.clone();
        let added = apply(a, part, edit)?;
        if *notes_of(a, part)? != before {
            self.done.push((part, before));
            if self.done.len() > MAX_UNDO {
                self.done.remove(0);
            }
            self.undone.clear();
        }
        Ok(added)
    }

    /// Take the last step back. Returns the part it changed.
    pub fn undo(&mut self, a: &mut Arrangement) -> Option<PartKind> {
        Self::swap(&mut self.done, &mut self.undone, a)
    }

    /// Do the last step taken back again.
    pub fn redo(&mut self, a: &mut Arrangement) -> Option<PartKind> {
        Self::swap(&mut self.undone, &mut self.done, a)
    }

    fn swap(
        from: &mut Vec<(PartKind, Vec<PlayedNote>)>,
        to: &mut Vec<(PartKind, Vec<PlayedNote>)>,
        a: &mut Arrangement,
    ) -> Option<PartKind> {
        let (part, notes) = from.pop()?;
        let Ok(now) = notes_of(a, part) else {
            // The part is gone: nothing here can be taken back any more.
            from.clear();
            to.clear();
            return None;
        };
        to.push((part, std::mem::replace(now, notes)));
        Some(part)
    }

    /// Whether there is a step to take back, and one to do again.
    pub fn can(&self) -> (bool, bool) {
        (!self.done.is_empty(), !self.undone.is_empty())
    }

    /// Forget every step: the song was made again.
    pub fn clear(&mut self) {
        self.done.clear();
        self.undone.clear();
    }
}
