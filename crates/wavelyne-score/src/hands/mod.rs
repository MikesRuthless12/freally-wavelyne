//! The hands (PRD FR-015–FR-017): which hand plays each note ([`split`]),
//! which finger ([`fingering`], priced by [`costs`]), and the whole plan the
//! stage animates ([`plan()`]).
//!
//! ⛔ **Rule-based, deterministic, no learned weights and no datasets** (the
//! charter): the same arrangement always gives the same plan, byte for byte,
//! on every platform (`core/tests/golden_plans.rs`).

pub mod costs;
pub mod fingering;
pub mod onto;
pub mod plan;
pub mod split;

pub use plan::{plan, plan_given, plan_hits, plan_kit, plan_pads};

use std::borrow::Cow;

use crate::model::{Arrangement, HandPlan, InstrumentSpec, PartAssignment, PartKind};

/// A family's technique planner (PRD § 3; roadmap TASK-072): who plays every note of the
/// parts an instrument plays, and how. The keyboards' is this module's split and fingering;
/// the guitars' (Phase 5) and every later family's plug in beside it, so a family is a planner
/// and a model, never a rewrite of the stage.
pub trait Technique {
    fn plan(
        &self,
        arrangement: &Arrangement,
        spec: &InstrumentSpec,
        assignment: &PartAssignment,
    ) -> HandPlan;
}

/// The keyboards' planner: two hands, a finger a key ([`plan()`]).
pub struct Keyboard;

impl Technique for Keyboard {
    fn plan(
        &self,
        arrangement: &Arrangement,
        _spec: &InstrumentSpec,
        assignment: &PartAssignment,
    ) -> HandPlan {
        plan(&played(arrangement, assignment), assignment.instrument)
    }
}

/// The planner for `spec`'s family: the keyboards', or the guitars' ([`crate::frets`]).
pub fn technique(spec: &InstrumentSpec) -> &'static dyn Technique {
    if spec.fretted.is_some() {
        &crate::frets::Fretted
    } else {
        &Keyboard
    }
}

/// The plan for `arrangement` on the instrument `assignment` puts on stage, playing the
/// parts it plays.
pub fn plan_for(arrangement: &Arrangement, assignment: &PartAssignment) -> HandPlan {
    let spec = assignment.spec();
    technique(&spec).plan(arrangement, &spec, assignment)
}

/// `arrangement` as the instrument on stage plays it: the parts it does not play are
/// muted, so a part soloed elsewhere still silences the rest, as it does on the mixer.
pub fn played<'a>(
    arrangement: &'a Arrangement,
    assignment: &PartAssignment,
) -> Cow<'a, Arrangement> {
    if arrangement.parts.iter().all(|p| assignment.plays(p.kind)) {
        return Cow::Borrowed(arrangement);
    }
    let mut played = arrangement.clone();
    for part in &mut played.parts {
        part.muted |= !assignment.plays(part.kind);
    }
    Cow::Owned(played)
}

/// Onsets this close together are struck together: one slice (PRD FR-015).
pub const TOGETHER_TICKS: u32 = 20;

/// One note as the planner sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlanNote {
    pub id: u32,
    pub part: PartKind,
    pub start: u32,
    pub len: u32,
    pub pitch: u8,
    pub vel: u8,
}

impl PlanNote {
    pub fn end(&self) -> u32 {
        self.start.saturating_add(self.len)
    }
}

/// The notes struck together, and the notes still held from before.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Slice {
    /// The first onset's tick.
    pub tick: u32,
    /// Struck now, one per key, low to high (indices into the notes).
    pub onsets: Vec<usize>,
    /// Struck now on a key another of `onsets` already strikes (two parts in
    /// unison): `(this note, the one it rides with)`.
    pub doubles: Vec<(usize, usize)>,
    /// Struck before and still sounding, low to high.
    pub held: Vec<usize>,
}

/// `notes` in slices. ⚠ `notes` must be sorted by `(start, pitch)`.
///
/// A note counts as still held at a slice when it sounds on past the slice's
/// own window ([`TOGETHER_TICKS`]): a note let go as the next is struck is
/// legato, not held. A key struck again is no longer held.
pub(crate) fn slices(notes: &[PlanNote]) -> Vec<Slice> {
    debug_assert!(notes
        .windows(2)
        .all(|w| (w[0].start, w[0].pitch) <= (w[1].start, w[1].pitch)));
    let mut out: Vec<Slice> = Vec::new();
    // Struck in earlier slices and not yet over.
    let mut open: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < notes.len() {
        let tick = notes[i].start;
        let mut onsets: Vec<usize> = Vec::new();
        let mut doubles = Vec::new();
        while i < notes.len() && notes[i].start <= tick + TOGETHER_TICKS {
            match onsets.iter().find(|&&o| notes[o].pitch == notes[i].pitch) {
                Some(&o) => doubles.push((i, o)),
                None => onsets.push(i),
            }
            i += 1;
        }
        onsets.sort_by_key(|&o| (notes[o].pitch, o));
        open.retain(|&h| notes[h].end() > tick + TOGETHER_TICKS);
        let mut held: Vec<usize> = open
            .iter()
            .copied()
            .filter(|&h| onsets.iter().all(|&o| notes[o].pitch != notes[h].pitch))
            .collect();
        held.sort_by_key(|&h| (notes[h].pitch, h));
        // Re-struck keys are let go; what was struck now is open from here on.
        open.retain(|&h| held.contains(&h));
        open.extend(onsets.iter().copied());
        out.push(Slice {
            tick,
            onsets,
            doubles,
            held,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(id: u32, start: u32, len: u32, pitch: u8) -> PlanNote {
        PlanNote {
            id,
            part: PartKind::Melody,
            start,
            len,
            pitch,
            vel: 90,
        }
    }

    #[test]
    fn onsets_within_twenty_ticks_are_one_slice_and_long_notes_are_held() {
        let notes = [
            note(0, 0, 1920, 48),
            note(1, 0, 480, 60),
            note(2, 15, 480, 64),
            note(3, 480, 480, 62),
            note(4, 960, 480, 60),
        ];
        let s = slices(&notes);
        assert_eq!(s.len(), 3);
        assert_eq!(s[0].onsets, vec![0, 1, 2]);
        assert!(s[0].held.is_empty());
        // At 480 the bass note is held; 60 and 64 ended exactly then (legato).
        assert_eq!(
            (s[1].tick, s[1].onsets.clone(), s[1].held.clone()),
            (480, vec![3], vec![0])
        );
        assert_eq!(s[2].held, vec![0]);
    }

    /// TASK-072: the keyboard planner behind the technique interface plays exactly the parts
    /// its instrument plays — every part by default, as `plan` always has.
    #[test]
    fn the_keyboard_planner_plays_the_parts_it_is_given() {
        use crate::model::{InstrumentId, PartAssignment};
        let arrangement = crate::fixtures::ALL
            .iter()
            .map(|f| f.arrangement())
            .find(|a| a.parts.len() >= 2)
            .expect("a passage of two parts");
        let grand = PartAssignment::default_for(InstrumentId::default());
        assert_eq!(
            plan_for(&arrangement, &grand),
            plan(&arrangement, grand.instrument)
        );
        let first = arrangement.parts[0].kind;
        let one = PartAssignment {
            plays: vec![first],
            ..grand
        };
        let plan = plan_for(&arrangement, &one);
        assert!(!plan.events.is_empty());
        assert!(plan.events.iter().all(|e| e.part == first), "{plan:?}");
        assert_eq!(plan.events.len(), arrangement.parts[0].notes.len());
    }

    #[test]
    fn a_unison_rides_on_one_key_and_a_restruck_key_is_not_held() {
        let notes = [
            note(0, 0, 960, 60),
            note(1, 0, 480, 60),
            note(2, 480, 480, 60),
        ];
        let s = slices(&notes);
        assert_eq!(s[0].onsets, vec![0]);
        assert_eq!(s[0].doubles, vec![(1, 0)]);
        assert_eq!(s[1].onsets, vec![2]);
        assert!(s[1].held.is_empty(), "C4 struck again is not also held");
    }
}
