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

//!
//! # ⛔⛔ EVERY ROW OWNS A PART FROM THE START — TASK-387B
//!
//! ▶ Owner, 2026-10-31: *"how can i edit them because when i go to edit a
//! Guitar or Place a Guitar the button does nothing"*. A row used to hold only
//! a CLIP, so a track with nothing on the arrangement had nothing to edit and
//! nothing to place: a producer starting in the rack started at a dead end.
//!
//! ⛔ **So a row now has a [`PatternRow::part`]**: a `MidiSource` the pattern
//! made for it — FL's channel data, which exists before anything is placed. A
//! `MidiSource` has always been allowed to exist unplaced (nothing collects
//! one, and removal is refused only while a clip plays it), so the notes needed
//! no new home; the ROW needed to be able to point at them.
//!
//! ⚠ **One answer to "what does this row play"**: [`PatternRow::plays`] — the
//! part, else the clip (a row from before this, or an audio row), else nothing.
//! Every gesture that sets one clears the other.
//!
//! ⛔ **No migration is written.** A row naming a clip still works exactly as it
//! did, and gets a part the first time a gesture needs one, inside that
//! gesture's own operation. ▶ A rewrite on load would be a change outside the
//! log — and a room whose machines loaded the same file at different builds
//! would disagree about it for good.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::id::{ClipId, MidiSourceId, PatternId, TrackId};

/// ⛔ **How many rows one pattern may hold.**
///
/// ⚠ **A bound because a `.wavelyne` file is untrusted input**, not because a
/// producer would want fewer. ▶ `file/chunk.rs`'s rule is that nothing in the
/// read path allocates from a length that came out of the file; this is the same
/// rule one level up.
pub const MAX_ROWS: usize = 512;

/// ⛔ **How many patterns a project may hold**, for the same reason.
pub const MAX_PATTERNS: usize = 512;

/// ⛔ **The longest a pattern may be, in bars** — TASK-387B.
pub const MAX_BARS: u16 = 16;

/// ⛔⛔ **The most steps one row of the rack draws** — TASK-387B.
///
/// ⚠ **A bound on the PAGE, said in the model.** Every step is a button, and a
/// drum row opens out into one step row per sound: sixteen bars of 1/32 is 512
/// buttons a sound, 8 192 for a kit. ▶ 256 is sixteen bars of sixteenths — the
/// longest pattern a producer builds a step at a time.
pub const MAX_STEPS: u32 = 256;

/// ⛔ **The step grids a pattern may have**: a step is one of these divisions
/// of a whole note (4 is a quarter, 16 a sixteenth).
pub const GRIDS: [u8; 4] = [4, 8, 16, 32];

/// ⚠ A new pattern's grid, and an old one's: sixteenths — FL's sixteen steps.
pub const SIXTEENTH: u8 = 16;

/// ⚠ `serde(default)` for [`Pattern::grid`]: a pattern from before it was
/// stepped in sixteenths, which is what the drum grid drew it at.
const fn sixteenth() -> u8 {
    SIXTEENTH
}

/// One row of a pattern: a track, and what it plays here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PatternRow {
    /// ⛔ **The track this row is.** Its name and its device chain are the row's
    /// — see the module note on why a row has neither of its own.
    pub track: TrackId,
    /// ⛔ **A placed clip it plays** — an audio row's material, and a MIDI row
    /// from before TASK-387B.
    ///
    /// ⚠ **Read through [`Self::plays`], never alone**: a row with a
    /// [`Self::part`] plays the part.
    pub clip: Option<ClipId>,
    /// ⛔⛔ **ITS PART: THE NOTES THIS ROW PLAYS, WHETHER OR NOT ANYTHING IS
    /// PLACED** — TASK-387B.
    ///
    /// ▶ Made with the row, so Edit and Place work on a row the moment it
    /// exists. ⚠ **A source, not a clip**: a placement of the pattern is a clip
    /// pointing at THIS, so editing the pattern changes every placement — the
    /// link TASK-037A built the model for. Two patterns may name one part, and
    /// then one edit changes both.
    ///
    /// ⚠ `serde(default)`: a row from before this has none, and plays its clip.
    #[serde(default)]
    pub part: Option<MidiSourceId>,
    /// ⛔ **The note a melodic row's steps sit on** — TASK-387B, changeable.
    ///
    /// ⚠ `None` is "the part's own": its most-used pitch, or middle C for an
    /// empty part — decided where the rack is read, not frozen here, so a part
    /// written in the piano roll brings its steps with it.
    #[serde(default)]
    pub note: Option<u8>,
}

/// ⛔ **What a row plays** — [`PatternRow::plays`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowPlays {
    /// Its part.
    Part(MidiSourceId),
    /// A placed clip — an audio row's, or a row from before parts.
    Clip(ClipId),
    /// Nothing yet.
    Nothing,
}

impl PatternRow {
    /// ⛔ **A row for `track`, with nothing in it yet.**
    #[must_use]
    pub const fn new(track: TrackId) -> Self {
        Self {
            track,
            clip: None,
            part: None,
            note: None,
        }
    }

    /// ⛔⛔ **THE ONE ANSWER TO "WHAT DOES THIS ROW PLAY"** — TASK-387B.
    ///
    /// ⚠ The part, else the clip, else nothing. ▶ A part or a clip the project
    /// no longer has counts as nothing — the S1 rule (`Project::check`'s pattern
    /// arm): a row naming what is gone is kept and is inert.
    ///
    /// ⛔⛔ C11 (488.2): **a clip ANYWHERE in the project** — on the timeline, or
    /// parked in another arrangement ([`crate::arrangements::find_clip`]). ▶ Looked
    /// up on the timeline only, a row bound to a clip the first arrangement holds
    /// drew empty and played nothing after a switch, and *Place pattern* gave it a
    /// new empty part — so it played nothing back in the first one either.
    #[must_use]
    pub fn plays(&self, project: &crate::Project) -> RowPlays {
        if let Some(part) = self.part.filter(|id| project.midi_source(*id).is_some()) {
            return RowPlays::Part(part);
        }
        match self
            .clip
            .filter(|id| crate::arrangements::find_clip(project, *id).is_some())
        {
            Some(clip) => RowPlays::Clip(clip),
            None => RowPlays::Nothing,
        }
    }

    /// ⛔ **The notes this row plays, if it plays notes** — its part, or the
    /// source of its MIDI clip (wherever the clip is parked, C11).
    #[must_use]
    pub fn source(&self, project: &crate::Project) -> Option<MidiSourceId> {
        match self.plays(project) {
            RowPlays::Part(part) => Some(part),
            RowPlays::Clip(clip) => crate::arrangements::find_clip(project, clip)
                .and_then(|found| found.content.midi_source()),
            RowPlays::Nothing => None,
        }
    }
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
    /// ⛔ **How long it is, in bars** — TASK-387B, 1 to [`MAX_BARS`].
    ///
    /// ⚠ **0 is "not said"** — a pattern from before this: its length is its
    /// longest row's, in whole bars (`wavelyne_app::patternrack` reads it).
    /// ⚠ Bars, not ticks: a bar's ticks come from the metre at the song's
    /// start, read where the length is used.
    #[serde(default)]
    pub bars: u16,
    /// ⛔ **Its step grid** — TASK-387B: one of [`GRIDS`], a step being that
    /// division of a whole note.
    #[serde(default = "sixteenth")]
    pub grid: u8,
    /// ⛔⛔ **ITS LENGTH IN STEPS, WHEN THE PRODUCER SAID ONE** — TASK-398C
    /// (owner, 2026-10-31: *"the same way to change the number of steps"*, FL
    /// Studio's rack, whose row of steps is dragged longer or shorter a step at
    /// a time).
    ///
    /// ⚠ **0 is "whole bars"** — [`Self::bars`] says the length, as before
    /// this. A count of steps that is a whole number of bars is written as bars
    /// (`wavelyne_app::patternrack`'s `SetSteps`), so this is only ever set
    /// for a length bars cannot say: twelve sixteenths, twenty.
    ///
    /// ⛔ Counted at [`Self::grid`]: a step is one grid division, so a new grid
    /// (`SetShape`) goes back to whole bars. ⚠ At most [`MAX_STEPS`], and the
    /// rack cuts it to [`MAX_BARS`] bars of the song's metre where it draws it
    /// (`shape_of`), for the reason [`is_valid`] gives about the metre.
    /// `serde(default)`: a pattern from before this is in whole bars.
    #[serde(default)]
    pub length_steps: u16,
}

impl Pattern {
    /// A new, empty pattern: one bar of sixteenths, FL's sixteen steps.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: PatternId::new(),
            name: name.into(),
            rows: Vec::new(),
            bars: 1,
            grid: SIXTEENTH,
            length_steps: 0,
        }
    }

    /// Where `track` sits, if it is in this pattern at all.
    #[must_use]
    pub fn row_of(&self, track: TrackId) -> Option<usize> {
        self.rows.iter().position(|row| row.track == track)
    }
}

/// ⛔ **How many ticks one step of `grid` is**, at `ppq`.
#[must_use]
pub fn step_ticks(grid: u8, ppq: u32) -> u64 {
    u64::from(ppq) * 4 / u64::from(grid.max(1))
}

/// ⛔ **How many steps `bars` bars of `grid` are, in a metre of
/// `numerator`/`denominator`** — 16 for one bar of 4/4 in sixteenths, 12 for
/// 3/4, 14 for 7/8.
#[must_use]
pub fn steps_in(bars: u16, grid: u8, numerator: u8, denominator: u8) -> u32 {
    let per_bar = u32::from(numerator) * u32::from(grid) / u32::from(denominator.max(1));
    u32::from(bars).saturating_mul(per_bar.max(1))
}

/// ⛔ **Whether a pattern is one this build will accept from a file or a peer.**
///
/// ⚠ **Checked rather than trusted**, because both a `.wavelyne` and a peer's
/// operation are untrusted input — the rule `project::apply` already applies to
/// every other whole-object target.
///
/// ⚠ **[`MAX_STEPS`] is not asked here, and cannot be** — R5A-6, the M3
/// closeout's fifth review round (387.2, 2026-10-31). How many steps `bars`
/// of `grid` are depends on the METRE ([`steps_in`]), which is the song's,
/// not the pattern's, and moves under it: sixteen bars of sixteenths are 256
/// steps in 4/4 and 320 once the song goes to 5/4. Refusing it here would
/// refuse a metre change, or a peer's pattern on one machine and not on
/// another — so the rule is the drawing's: `wavelyne_app::patternrack::
/// shape_of` cuts a pattern to the whole bars a row draws, wherever it came
/// from, and the rack's own gestures refuse to make one longer.
#[must_use]
pub fn is_valid(pattern: &Pattern) -> bool {
    if pattern.rows.len() > MAX_ROWS {
        return false;
    }
    // ⛔ TASK-387B: a grid the rack has steps for, a length it can draw, and a
    // step note MIDI has. ⚠ 0 bars is a pattern from before lengths, and valid.
    if !GRIDS.contains(&pattern.grid)
        || pattern.bars > MAX_BARS
        // ⛔ TASK-398C: a length in steps no row can draw.
        || u32::from(pattern.length_steps) > MAX_STEPS
        || pattern
            .rows
            .iter()
            .any(|row| row.note.is_some_and(|note| note > 127))
    {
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
        PatternRow::new(track)
    }

    #[test]
    fn a_pattern_and_a_row_from_before_parts_still_read() {
        // ⛔ TASK-387B, FR-010: a file written before a row had a part, and a
        // pattern before it had a length and a grid, open as what they were.
        let track = TrackId::new();
        let old = format!(
            r#"{{"id":"{}","name":"Verse","rows":[{{"track":"{track}","clip":null}}]}}"#,
            PatternId::new()
        );
        let read: Pattern = serde_json::from_str(&old).expect("an old pattern reads");
        assert_eq!(read.bars, 0, "an old pattern's length is not said");
        assert_eq!(read.grid, SIXTEENTH, "an old pattern is in sixteenths");
        assert_eq!(read.length_steps, 0, "an old pattern is in whole bars");
        assert_eq!(read.rows[0], PatternRow::new(track));
        assert!(is_valid(&read));
    }

    #[test]
    fn a_grid_a_length_or_a_note_out_of_range_is_refused() {
        // ⛔ TASK-387B: a `.wavelyne` and a peer are untrusted input.
        let mut pattern = Pattern::new("Verse");
        pattern.grid = 12;
        assert!(
            !is_valid(&pattern),
            "a grid that is not 1/4, 1/8, 1/16 or 1/32"
        );
        pattern.grid = 32;
        pattern.bars = MAX_BARS + 1;
        assert!(!is_valid(&pattern), "longer than the longest pattern");
        pattern.bars = MAX_BARS;
        let mut melodic = row(TrackId::new());
        melodic.note = Some(128);
        pattern.rows.push(melodic);
        assert!(!is_valid(&pattern), "a step note past MIDI's last");
        pattern.rows[0].note = Some(127);
        assert!(
            is_valid(&pattern),
            "the negative control: the bounds themselves"
        );
        // ⛔ TASK-398C: a length in steps past what a row draws.
        pattern.length_steps = u16::try_from(MAX_STEPS + 1).unwrap_or(u16::MAX);
        assert!(!is_valid(&pattern), "more steps than a row draws");
        pattern.length_steps = u16::try_from(MAX_STEPS).unwrap_or(0);
        assert!(is_valid(&pattern), "and the longest a row draws");
    }

    #[test]
    fn steps_are_counted_in_the_metre() {
        // ⚠ One bar of sixteenths: 16 in 4/4, 12 in 3/4, 14 in 7/8.
        assert_eq!(steps_in(1, 16, 4, 4), 16);
        assert_eq!(steps_in(1, 16, 3, 4), 12);
        assert_eq!(steps_in(1, 16, 7, 8), 14);
        assert_eq!(steps_in(4, 8, 4, 4), 32);
        assert_eq!(step_ticks(16, 960), 240);
        assert_eq!(step_ticks(4, 960), 960);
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
