//! ⛔⛔ **THE PATTERN RACK** — OWNER-B3.
//!
//! ▶ Owner instruction, 2026-09-15: *"i need to ensure that we have a pattern
//! piano roll like FL Studio's so that i can create different patterns and use
//! different plugins for each type of pattern/clips on the patterns"*, *"add as
//! many different patterns as you want and rename the rows in your patterns, and
//! add as many rows to each pattern as you want"*, and — the line that decides
//! the shape — *"ensure that it is not the exact same as FL Studio or Ableton's
//! implementation, but that it is unique to my actual app"*.
//!
//! # ⛔⛔ THE WORD "PATTERN" ALREADY MEANT SOMETHING ELSE HERE
//!
//! ⚠ **`MidiSourceId` was documented as *"a pattern — the notes that MIDI clips
//! point at"***, and that was this codebase using the word loosely for *reusable
//! material*. ▶ A producer does not call that a pattern; they call it **the
//! notes**. What they call a pattern is the thing with rows in it.
//!
//! ⛔ **So there are three levels now, each with one job**, and the doc on
//! `MidiSourceId` was corrected rather than left to collide:
//!
//! | | what it is | who points at it |
//! |---|---|---|
//! | [`Pattern`] | a named rack of rows | a producer, by name |
//! | `Clip` | one placement of material | a [`PatternRow`], and the timeline |
//! | `MidiSource` | the notes themselves | many clips, which is what makes reuse work |
//!
//! # ⛔ WHAT MAKES THIS WAVELYNE'S RATHER THAN FL'S
//!
//! ⚠ **In FL a channel OWNS its pattern data.** Here a row points at a `Clip`,
//! which points at a `MidiSource` — the decision TASK-037A made and could not
//! retrofit. ▶ So **the same material can be a row in several patterns at once**,
//! and editing it in one changes it in all of them, with `ops::make_clip_unique`
//! to break the link deliberately. That is not a feature FL has, and it is free
//! here because the model was already built this way.
//!
//! # ⚠ A ROW IS A TRACK, AND THAT IS WHY IT HAS NO NAME OF ITS OWN
//!
//! ⛔ **A row's name and its device chain are the TRACK'S.** ▶ *"Use different
//! plugins for each row"* is already what a track is, and giving a row a second
//! name beside the track's would be two names for one thing — the defect
//! `[[ronin-two-constants-one-name]]` records. ⚠ So *"rename the rows in your
//! patterns"* renames the track, in every pattern that carries it, which is what
//! a producer means when they rename the row called *Kick*.
//!
//! # ⚠ THIS IS NOT [`crate::project::Scene`], AND THE TWO LOOK ALIKE
//!
//! ⛔ `Scene` carries `Vec<(TrackId, Option<ClipId>)>` and is nearly this shape.
//! It is reserved for the **clip launcher** — TASK-177, post-1.0 — and TASK-037A
//! drew the line on purpose: *"reuse is a WRITING feature and belongs before 1.0;
//! the launcher is a PERFORMANCE surface, a second set of gestures and a second
//! transport model."* ▶ Two features, two types. Merging them later is a decision
//! somebody makes on purpose rather than one that happens by accident.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::id::{ClipId, PatternId, TrackId};

/// ⛔ **How many rows one pattern may hold.**
///
/// ⚠ **A bound because a `.wavelyne` file is untrusted input**, not because a
/// producer would want fewer. ▶ `file/chunk.rs`'s rule is that nothing in the
/// read path allocates from a length that came out of the file; this is the same
/// rule one level up.
pub const MAX_ROWS: usize = 512;

/// ⛔ **How many patterns a project may hold**, for the same reason.
pub const MAX_PATTERNS: usize = 512;

/// One row of a pattern: a track, and what it plays here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PatternRow {
    /// ⛔ **The track this row is.** Its name and its device chain are the row's
    /// — see the module note on why a row has neither of its own.
    pub track: TrackId,
    /// ⛔ **What it plays in this pattern**, or nothing yet.
    ///
    /// ⚠ **A clip, not a source.** A clip carries `transposeSemis` and its own
    /// gain and fades, so two patterns can play the same notes a fifth apart
    /// without forking them — which is exactly what
    /// `transposing_one_placement_never_transposes_the_others` already holds.
    pub clip: Option<ClipId>,
}

/// ⛔⛔ **A pattern: a named rack of rows.**
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Pattern {
    /// Its identity. ⚠ Stable across a rename, because a rename is not a new
    /// pattern.
    pub id: PatternId,
    /// What a producer calls it.
    pub name: String,
    /// ⛔ **Its rows, in the order they are drawn.** ⚠ The order is the
    /// producer's and is carried here rather than derived from the track order:
    /// a pattern is allowed to put the drums at the top and the arrangement is
    /// not obliged to agree.
    pub rows: Vec<PatternRow>,
}

impl Pattern {
    /// A new, empty pattern.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: PatternId::new(),
            name: name.into(),
            rows: Vec::new(),
        }
    }

    /// Where `track` sits, if it is in this pattern at all.
    #[must_use]
    pub fn row_of(&self, track: TrackId) -> Option<usize> {
        self.rows.iter().position(|row| row.track == track)
    }
}

/// ⛔ **Whether a pattern is one this build will accept from a file or a peer.**
///
/// ⚠ **Checked rather than trusted**, because both a `.wavelyne` and a peer's
/// operation are untrusted input — the rule `project::apply` already applies to
/// every other whole-object target.
#[must_use]
pub fn is_valid(pattern: &Pattern) -> bool {
    if pattern.rows.len() > MAX_ROWS {
        return false;
    }
    // ⛔ **One row per track.** ▶ Two rows for one track would be two answers to
    // *"what does this track play in this pattern"*, and the rack would draw a
    // producer two rows that fight over one device chain.
    let mut seen = std::collections::BTreeSet::new();
    pattern.rows.iter().all(|row| seen.insert(row.track))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(track: TrackId) -> PatternRow {
        PatternRow { track, clip: None }
    }

    #[test]
    fn a_new_pattern_is_named_and_empty() {
        let pattern = Pattern::new("Verse");
        assert_eq!(pattern.name, "Verse");
        assert!(pattern.rows.is_empty());
        assert!(is_valid(&pattern));
    }

    #[test]
    fn two_patterns_are_two_identities() {
        // ⚠ Or every pattern a producer made would address the same rack.
        assert_ne!(Pattern::new("Verse").id, Pattern::new("Verse").id);
    }

    #[test]
    fn a_row_is_found_by_its_track() {
        let track = TrackId::new();
        let mut pattern = Pattern::new("Verse");
        pattern.rows.push(row(TrackId::new()));
        pattern.rows.push(row(track));
        assert_eq!(pattern.row_of(track), Some(1));
        assert_eq!(pattern.row_of(TrackId::new()), None);
    }

    #[test]
    fn two_rows_for_one_track_are_refused() {
        // ⛔⛔ **The rule that keeps the rack answerable.** Two rows for one track
        // are two answers to "what does this track play here", and a producer
        // would be shown two rows fighting over one device chain.
        let track = TrackId::new();
        let mut pattern = Pattern::new("Verse");
        pattern.rows.push(row(track));
        pattern.rows.push(row(track));
        assert!(!is_valid(&pattern));
    }

    #[test]
    fn rows_for_different_tracks_are_fine() {
        // ⚠ The negative control: without it the rule above passes on a
        // validator that refuses every pattern with more than one row.
        let mut pattern = Pattern::new("Verse");
        pattern.rows.push(row(TrackId::new()));
        pattern.rows.push(row(TrackId::new()));
        assert!(is_valid(&pattern));
    }

    #[test]
    fn a_rack_bigger_than_the_bound_is_refused() {
        // ⛔ A `.wavelyne` file is untrusted input — see `MAX_ROWS`.
        let mut pattern = Pattern::new("Huge");
        for _ in 0..=MAX_ROWS {
            pattern.rows.push(row(TrackId::new()));
        }
        assert!(!is_valid(&pattern));
    }

    #[test]
    fn a_rack_exactly_at_the_bound_is_accepted() {
        // ⚠ The boundary, stated: `MAX_ROWS` is a limit and not a refusal.
        let mut pattern = Pattern::new("Big");
        for _ in 0..MAX_ROWS {
            pattern.rows.push(row(TrackId::new()));
        }
        assert!(is_valid(&pattern));
    }
}
