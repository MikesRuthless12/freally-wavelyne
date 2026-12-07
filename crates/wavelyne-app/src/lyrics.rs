//! ⛔ **The Lyric Lane's half of the seam** — TASK-118, FR-025, § F-14.
//!
//! # ⛔ Why this is its own view rather than a field of `ArrangementView`
//!
//! `ArrangementView` is rebuilt on **every seam answer** — every fader move,
//! every clip drag, every note. Hanging a lyric sheet off it would serialise a
//! whole set of words per gesture, which is the exact defect `ArrangementTrack`
//! records for take-lane counting: 119 ms spent building a view with a 16 ms
//! budget, caught by `two_hundred_tracks.rs`. So the lane asks for what it needs
//! when the selected track or the clip list changes, and never otherwise.
//!
//! # ⛔ One door in
//!
//! Every edit the lane can make is one variant of [`LyricEdit`] and every
//! variant becomes a `wavelyne_project::ops` gesture — the same rule `arrangement`
//! and `mixer` follow. ⛔ Going through `Session::commit` is what puts a typed
//! line in the log, in the crash journal, in per-author undo **and** on the
//! room's wire; a lane that wrote the project directly would break all four and
//! only one of them would be noticed.
//!
//! # ⛔ The punch comes from the recorder's own answer
//!
//! § F-14: *"arming a punch range scrolls the prompter to that range's first
//! line and holds it until the punch begins."* [`view`] fills [`LyricView::punch`]
//! by calling [`crate::mixer::punch_span`] — **the same function `sync_punch`
//! hands `Arm::set_punch`**. The place the prompter jumps to and the range the
//! recorder physically cannot write outside are therefore one answer, not two
//! that can drift.

use crate::arrangement::track_id;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use wavelyne_project::id::{LyricTrackId, TrackId};
use wavelyne_project::lyrics::{LyricLine, LyricSyllable, LyricTrack};
use wavelyne_project::op::{Edit, OpKind};
use wavelyne_project::ops;
use wavelyne_project::Project;

/// Why a lyric edit could not become a gesture. ⚠ A sentence — see
/// [`crate::arrangement::EditError`].
pub type EditError = String;

/// ⛔ **A punch range, as the prompter needs to know it.**
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PunchSpan {
    /// Where the punch starts, in ticks.
    #[ts(type = "number")]
    pub from_tick: u64,
    /// Where it ends. ⚠ Exclusive.
    #[ts(type = "number")]
    pub to_tick: u64,
}

/// ⛔ **The words for one track, as the lane draws them.**
///
/// ⛔ **There is no `activeLine` and no `activeSyllable` here, deliberately.**
/// Build Philosophy § 5, and § F-14's *"never let the prompter lag the
/// transport"*: a highlight computed when this view was built would be a
/// highlight from whenever the last edit happened. The lane recomputes it every
/// frame from the published playhead, through the same tick arithmetic
/// `wavelyne_project::lyrics::line_at` and `syllable_at` hold.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct LyricView {
    /// Which track's words these are.
    pub track: String,
    /// What the producer calls that track — what the lane labels itself with.
    pub track_name: String,
    /// The sheet, or `None` when this vocal has no words yet.
    ///
    /// ⚠ `None` and "a sheet with no lines" are different answers and the lane
    /// draws both: the first offers *Add lyrics*, the second offers *Import*.
    pub lyrics: Option<LyricTrack>,
    /// ⛔ The range a take is about to be punched into, if one is drawn.
    pub punch: Option<PunchSpan>,
    /// Ticks per quarter note, so the lane can turn ticks into bars.
    pub ppq: u32,
    /// ⛔ **How many takes were cut against this sheet** — the delete guard.
    ///
    /// ⚠ Shown before *Remove*, because § F-14 forbids ever losing the words a
    /// take was sung against and a count is what makes that choice informed.
    pub snapshots: u32,
}

/// ⛔ **Every edit the Lyric Lane can make.** One door, one operation.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, TS)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum LyricEdit {
    /// Starts a sheet for this track, or renames the one it has.
    Link {
        /// What the producer calls it.
        name: String,
    },
    /// Adds a line at the end of the sheet.
    AddLine {
        /// Where it starts, in ticks.
        #[ts(type = "number")]
        start_tick: u64,
        /// Where it ends, in ticks.
        #[ts(type = "number")]
        end_tick: u64,
        /// The words.
        text: String,
    },
    /// Retypes one line.
    SetLine {
        /// Which line, by index.
        line: u32,
        /// The words.
        text: String,
    },
    /// ⛔ Drags a line along the timeline — § F-14's *"dragged into place"*.
    MoveLine {
        /// Which line, by index.
        line: u32,
        /// Where it now starts.
        #[ts(type = "number")]
        start_tick: u64,
        /// Where it now ends.
        #[ts(type = "number")]
        end_tick: u64,
    },
    /// ⛔ Splits a line into syllables, by hand.
    ///
    /// ⚠ **By hand and not by hyphenation.** Automatic syllabification is
    /// language-dependent, there is no library for it in this tree, and this
    /// product ships in eighteen locales — so it would be a guess that is wrong
    /// in most of them. § F-14 only says untimed text *"is then dragged into
    /// place"*, which describes lines.
    SplitSyllables {
        /// Which line, by index.
        line: u32,
        /// Where each syllable falls.
        syllables: Vec<LyricSyllable>,
    },
    /// Takes one line out.
    RemoveLine {
        /// Which line, by index.
        line: u32,
    },
    /// ⛔ Deletes the whole sheet. ⚠ The surface warns when takes point at it.
    Unlink {
        /// ⚠ Whether the producer was shown the snapshot count and said yes
        /// anyway. A field rather than a bare variant, because § F-14's *"never
        /// lose the lyric a take was cut against"* deserves the refusal to be a
        /// real answer rather than a comment.
        confirmed: bool,
    },
    /// ⛔ **Records which sheet a take was cut against** — § F-14.
    SetSnapshot {
        /// Which take, by clip id.
        clip: String,
        /// Which sheet, or `None` to clear it.
        lyrics: Option<String>,
    },
    /// ⛔ Replaces the whole sheet with imported lines — see [`read`].
    Replace {
        /// The lines, already parsed and already in ticks.
        lines: Vec<LyricLine>,
    },
}

/// ⛔ **The words for one track, read out of the project.**
///
/// # Errors
/// Names the thing that was not there, in the producer's words.
pub fn view(project: &Project, track: &str) -> Result<LyricView, EditError> {
    let id = track_id(track)?;
    let found = project
        .track(id)
        .ok_or_else(|| "there is no such track".to_owned())?;
    let lyrics = project.lyrics_for(id).cloned();
    Ok(LyricView {
        track: id.to_string(),
        track_name: found.name.clone(),
        snapshots: lyrics
            .as_ref()
            .map_or(0, |sheet| project.snapshots_of(sheet.id) as u32),
        lyrics,
        // ⛔ **From tick zero**, so the lane shows the punch a producer has
        // drawn anywhere in the song rather than only the one ahead of the
        // playhead — the prompter has to be able to jump *backwards* to it.
        punch: crate::mixer::punch_span(project, id, 0)
            .map(|(from_tick, to_tick)| PunchSpan { from_tick, to_tick }),
        ppq: project.ppq(),
    })
}

/// ⛔ **Turns one lyric edit into one gesture.**
///
/// ⚠ It reads the project and never writes to it — `Session::commit` applies
/// the result, exactly as everywhere else in the product.
///
/// ⛔ **An exhaustive match with no `_ =>` arm.** A new [`LyricEdit`] variant
/// cannot be added without deciding what operation it becomes, which is the
/// type system doing the work a review would otherwise have to.
///
/// # Errors
/// Names the thing that was not there, in the producer's words.
pub fn gesture(
    project: &Project,
    track: &str,
    edit: &LyricEdit,
) -> Result<(OpKind, Vec<Edit>), EditError> {
    let id = track_id(track)?;
    if project.track(id).is_none() {
        return Err("there is no such track".to_owned());
    }

    match edit {
        LyricEdit::Link { name } => {
            // ⚠ Rename rather than a second sheet when one is already linked:
            // `lyrics_for` answers the first, so a second would be words the
            // lane could never draw.
            let mut sheet = project.lyrics_for(id).cloned().unwrap_or(LyricTrack {
                id: LyricTrackId::new(),
                linked_track_id: id,
                name: String::new(),
                lines: Vec::new(),
            });
            sheet.name = name.clone();
            Ok(ops::set_lyrics(sheet))
        }
        LyricEdit::AddLine {
            start_tick,
            end_tick,
            text,
        } => {
            let mut sheet = sheet_for_edit(project, id)?;
            if end_tick <= start_tick {
                return Err("a line has to end after it starts".to_owned());
            }
            sheet.lines.push(LyricLine {
                start_tick: *start_tick,
                end_tick: *end_tick,
                text: text.clone(),
                syllables: Vec::new(),
            });
            let added = sheet.lines.len() - 1;
            reorder(&mut sheet, Some(added));
            Ok(ops::set_lyrics(sheet))
        }
        LyricEdit::SetLine { line, text } => {
            let mut sheet = sheet_for_edit(project, id)?;
            let at = line_index(&sheet, *line)?;
            sheet.lines[at].text = text.clone();
            // ⚠ **Retyping a line drops its syllables.** They were positions in
            // words that no longer exist, and keeping them would light a
            // highlight over the wrong part of the new line — which is a
            // prompter lying, quietly, in the one place it must not.
            sheet.lines[at].syllables.clear();
            Ok(ops::set_lyrics(sheet))
        }
        LyricEdit::MoveLine {
            line,
            start_tick,
            end_tick,
        } => {
            let mut sheet = sheet_for_edit(project, id)?;
            let at = line_index(&sheet, *line)?;
            if end_tick <= start_tick {
                return Err("a line has to end after it starts".to_owned());
            }
            // ⛔ **The syllables move with it**, keeping their offsets into the
            // line. A drag that left the syllables behind would put every
            // highlight outside its own line and `Project::check` would refuse
            // the whole gesture — correctly, and unhelpfully.
            let old = sheet.lines[at].start_tick;
            for syllable in &mut sheet.lines[at].syllables {
                let into = syllable.tick.saturating_sub(old);
                syllable.tick = start_tick
                    .saturating_add(into)
                    .min(end_tick.saturating_sub(1));
            }
            sheet.lines[at].start_tick = *start_tick;
            sheet.lines[at].end_tick = *end_tick;
            reorder(&mut sheet, Some(at));
            Ok(ops::set_lyrics(sheet))
        }
        LyricEdit::SplitSyllables { line, syllables } => {
            let mut sheet = sheet_for_edit(project, id)?;
            let at = line_index(&sheet, *line)?;
            let mut fresh = syllables.clone();
            fresh.sort_by_key(|syllable| syllable.tick);
            sheet.lines[at].syllables = fresh;
            Ok(ops::set_lyrics(sheet))
        }
        LyricEdit::RemoveLine { line } => {
            let mut sheet = sheet_for_edit(project, id)?;
            let at = line_index(&sheet, *line)?;
            sheet.lines.remove(at);
            Ok(ops::set_lyrics(sheet))
        }
        LyricEdit::Unlink { confirmed } => {
            let sheet = sheet_of(project, id)?;
            let snapshots = project.snapshots_of(sheet.id);
            // ⛔ **§ F-14: never lose the lyric a take was cut against.** The
            // refusal is a real answer rather than a comment, so a surface that
            // forgot to ask cannot delete the words a vocal was sung to.
            if snapshots > 0 && !confirmed {
                return Err(format!(
                    "{snapshots} take(s) were cut against these words — say so again to delete them"
                ));
            }
            Ok(ops::remove_lyrics(sheet.id))
        }
        LyricEdit::SetSnapshot { clip, lyrics } => {
            let clip_id = crate::arrangement::clip_id(clip)?;
            let snapshot = match lyrics {
                Some(text) => Some(
                    LyricTrackId::parse(text)
                        .ok_or_else(|| "that is not a lyric track id".to_owned())?,
                ),
                None => None,
            };
            // ⛔ **The sheet has to exist.** A snapshot pointing at nothing is
            // exactly the *"lost the lyric a take was cut against"* case with the
            // loss moved one step earlier.
            if let Some(found) = snapshot {
                if project.lyric_track(found).is_none() {
                    return Err("there are no such lyrics".to_owned());
                }
            }
            ops::set_lyric_snapshot(project, clip_id, snapshot)
                .ok_or_else(|| "there is no such clip".to_owned())
        }
        LyricEdit::Replace { lines } => {
            // ⚠ An import into a track that has never had words makes the first
            // sheet; one into a track whose words takes point at forks, like
            // every other edit — see [`sheet_for_edit`].
            let mut sheet = match sheet_for_edit(project, id) {
                Ok(sheet) => sheet,
                Err(_) => LyricTrack {
                    id: LyricTrackId::new(),
                    linked_track_id: id,
                    name: String::new(),
                    lines: Vec::new(),
                },
            };
            sheet.lines.clone_from(lines);
            reorder(&mut sheet, None);
            Ok(ops::set_lyrics(sheet))
        }
    }
}

/// ⛔ **Reads a picked `.txt` or `.lrc` into lines**, in ticks.
///
/// ⛔ **The file's CONTENT is taken in; nothing keeps the path.** The recorded
/// rule is *"a dropped file must be taken in, not referenced"* — a lyric sheet
/// that pointed at a file in `%TEMP%` would be a sheet that emptied itself the
/// next time the machine cleaned up.
///
/// ⚠ The extension chooses the parser. Anything that is not `.lrc` is read as
/// plain text, which is the honest default: a file with no timings in it cannot
/// be given any.
///
/// # Errors
/// Says what was wrong with the file, in the producer's words.
pub fn read(
    project: &Project,
    bytes: &[u8],
    name: &str,
    from_tick: u64,
    to_tick: u64,
) -> Result<Vec<LyricLine>, EditError> {
    let timed = std::path::Path::new(name)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("lrc"));
    wavelyne_project::lyrics::read(
        bytes,
        timed,
        from_tick,
        to_tick,
        project.ppq(),
        project.tempo_map(),
    )
    .map_err(|error| error.to_string())
}

/// The sheet linked to a track, or a refusal naming what is missing.
fn sheet_of(project: &Project, track: TrackId) -> Result<LyricTrack, EditError> {
    project
        .lyrics_for(track)
        .cloned()
        .ok_or_else(|| "that track has no lyrics yet".to_owned())
}

/// ⛔⛔ **THE SHEET TO WRITE THE NEXT EDIT INTO — A FORK IF TAKES POINT AT IT.**
///
/// § F-14, and it is one of the three things that section says the feature must
/// **never** do: *"Never lose the lyric a take was cut against — the snapshot is
/// part of the take."*
///
/// ⛔ **Editing in place would break exactly that, silently.** A producer sings
/// four takes to a verse, then rewrites the second line. With a single mutable
/// sheet, every one of those four takes now claims to have been sung to words
/// that did not exist when they were recorded — and nothing anywhere would say
/// so, because the snapshot id still resolves.
///
/// ⚠ **So the first edit after a take lands mints a new id and leaves the old
/// sheet where it is.** `Project::lyrics_for` answers the newest, so the lane
/// keeps drawing what the producer is writing; the takes keep resolving to what
/// they were sung to. ⚠ It forks **once per generation**: the fresh sheet has no
/// snapshots until the next take lands, so a producer typing a verse is not
/// making a sheet per keystroke.
///
/// ⚠ A rename is deliberately NOT a fork — see [`LyricEdit::Link`]. Calling the
/// words something else does not change the words.
fn sheet_for_edit(project: &Project, track: TrackId) -> Result<LyricTrack, EditError> {
    let mut sheet = sheet_of(project, track)?;
    if project.snapshots_of(sheet.id) > 0 {
        sheet.id = LyricTrackId::new();
    }
    Ok(sheet)
}

/// One line's index, checked against the sheet the page may not have re-read.
fn line_index(sheet: &LyricTrack, line: u32) -> Result<usize, EditError> {
    let at = line as usize;
    if at >= sheet.lines.len() {
        return Err("that line is not in these lyrics".to_owned());
    }
    Ok(at)
}

/// ⛔ **Puts the sheet back in tick order and takes the overlaps out.**
///
/// ⛔ **`lyrics::line_at` binary-searches**, so an out-of-order sheet answers
/// nonsense — and `Project::check` refuses one, which would make a drag past the
/// next line fail rather than reorder. ⚠ Overlaps are resolved by shortening the
/// EARLIER line, so the line a producer just dragged lands exactly where they
/// dropped it.
///
/// ⛔⛔ CRAPP11 — **TWO LINES ON ONE START TICK.** Shortening the earlier line to
/// end where the next begins leaves it no room at all when both begin together:
/// it became a one-tick line that STILL overlapped, and `Project::check` refused
/// the whole drag.
///
/// ⛔⛔ **THE RULE, review of 2026-09-25 (item 6): a line dropped EXACTLY on
/// another line's start lands directly AFTER that line** — and after the next
/// one too, if that one starts there — keeping its own length. ▶ CRAPP11's first
/// fix started it one tick after the line it landed on and let the overlap rule
/// shorten that line to ONE tick: its words past that tick were deleted and the
/// line vanished from the prompter, and the tie-break bumped an untouched line
/// that happened to start a tick later. ⚠ A drop never moves a line the
/// producer did not touch; the only line this rule moves is `dropped` (an index
/// before the sort). A drop anywhere INSIDE a line still shortens that line, as
/// it always has.
fn reorder(sheet: &mut LyricTrack, dropped: Option<usize>) {
    let mut lines = std::mem::take(&mut sheet.lines);
    let moved = dropped
        .filter(|at| *at < lines.len())
        .map(|at| lines.remove(at));
    lines.sort_by_key(|line| line.start_tick);
    if let Some(mut line) = moved {
        // ⚠ Each step lands on a line's END, and the other lines do not
        // overlap, so this walks forward and stops.
        while let Some(end) = lines
            .iter()
            .find(|other| other.start_tick == line.start_tick)
            .map(|other| other.end_tick)
        {
            let shift = end.saturating_sub(line.start_tick).max(1);
            line.start_tick = line.start_tick.saturating_add(shift);
            line.end_tick = line.end_tick.saturating_add(shift);
            // ⚠ Its syllables go with it, keeping their offsets into the line.
            for syllable in &mut line.syllables {
                syllable.tick = syllable.tick.saturating_add(shift);
            }
        }
        let at = lines.partition_point(|other| other.start_tick < line.start_tick);
        lines.insert(at, line);
    }
    sheet.lines = lines;
    // ⚠ Starts that still tie can only have come in together — an import
    // (`dropped` is `None`) — and are parted a tick at a time.
    for index in 1..sheet.lines.len() {
        let floor = sheet.lines[index - 1].start_tick.saturating_add(1);
        let line = &mut sheet.lines[index];
        if line.start_tick < floor {
            line.start_tick = floor;
            line.end_tick = line.end_tick.max(floor.saturating_add(1));
            // ⚠ A syllable left before the new start moves up to it; one past
            // the end goes, as the overlap rule's own trim does.
            let end = line.end_tick;
            for syllable in &mut line.syllables {
                syllable.tick = syllable.tick.max(floor);
            }
            line.syllables.retain(|syllable| syllable.tick < end);
        }
    }
    for index in 1..sheet.lines.len() {
        let next = sheet.lines[index].start_tick;
        let previous = &mut sheet.lines[index - 1];
        if previous.end_tick > next {
            previous.end_tick = next.max(previous.start_tick + 1);
            // ⚠ And the syllables that fell in the part that was cut off go with
            // it — a syllable outside its line is refused by `Project::check`.
            let (start, end) = (previous.start_tick, previous.end_tick);
            previous
                .syllables
                .retain(|syllable| syllable.tick >= start && syllable.tick < end);
        }
    }
}

// ── Rap it ─────────────────────────────────────────────────────────────────

/// ⛔ **One syllable of a rapped take, timed** — TASK-395.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct RappedCell {
    /// The bar the syllable is placed in, from 0.
    pub bar: u32,
    /// Its sixteenth of that bar, as the flow grid places it.
    pub cell: u32,
    /// How far off it was heard, in ms: late positive, early negative.
    pub ms: f32,
}

/// ⛔⛔ **A TAKE RAPPED OVER THE SONG, TIMED AGAINST THE PLACED SYLLABLES** —
/// TASK-395, the flow grid's *Rap it* (Freally Handscore's FR-161, read in a
/// DAW: the take is one the producer recorded, not a microphone held open).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct RappedTake {
    /// How many syllables a heard onset was matched to.
    pub matched: u32,
    /// How many syllables the sheet places.
    pub syllables: u32,
    /// How many onsets the take held.
    pub heard: u32,
    /// The pocket it was rapped in: its mean offset from the grid (ms).
    pub lean: f32,
    /// Its mean distance from the grid (ms).
    pub off: f32,
    /// Each syllable heard, where it is placed and how far off.
    pub cells: Vec<RappedCell>,
}

/// ⛔ **What a take is timed against, taken from the project in one go** — so
/// the session's lock is let go of before a recording is read off the disk
/// (`clipconvert::ReadPlan`'s rule).
#[derive(Clone, Debug, PartialEq)]
pub struct RapPlan {
    /// The placed syllables' ticks — the sheet's stored ones, in order.
    pub placed: Vec<u32>,
    /// The tempo at the song's top, which the milliseconds are read in.
    pub bpm: f32,
    /// The metre at the song's top, which the grid's bars are read in.
    pub meter: (u8, u8),
    /// The take's own onsets in ticks, for a MIDI take; `None` for a recording.
    pub notes: Option<Vec<u32>>,
    /// Ticks per quarter note.
    pub ppq: u32,
    /// The tempo map, to place a recording's onsets.
    pub tempo: Vec<wavelyne_project::project::TempoMark>,
    /// Where the take starts, in ticks.
    pub start_tick: u64,
}

/// ⛔ **The metre and the tempo at the song's top** — what the Lyric Lane's
/// flow grid, its pocket and *Rap it* are all read in: the project's own
/// reading there (`clipconvert::hear_at`, the shared rule the ruler and the
/// transport read), the metre at least 1/1 and the tempo held to 1–999 BPM.
/// ⚠ One reading, so `lyrics_craft` and *Rap it* never time one take two ways.
#[must_use]
pub fn opening(project: &Project) -> ((u8, u8), f32) {
    let at = crate::clipconvert::hear_at(project, 0);
    #[allow(clippy::cast_possible_truncation)] // ⚠ a tempo, held to the model's range first
    let bpm = at.bpm.clamp(1.0, 999.0) as f32;
    ((at.numerator.max(1), at.denominator.max(1)), bpm)
}

/// ⛔ **The plan for timing `clip` against `track`'s sheet.**
///
/// # Errors
/// No sheet, no syllables placed yet, or a clip that is not on the track — a
/// sentence.
pub fn rap_plan(project: &Project, track: &str, clip: &str) -> Result<RapPlan, EditError> {
    let id = track_id(track)?;
    let sheet = sheet_of(project, id)?;
    let clip_id = crate::arrangement::clip_id(clip)?;
    let held = project
        .clip(clip_id)
        .filter(|held| held.track_id == id)
        .ok_or_else(|| "that take is not on this track".to_owned())?;
    let mut placed: Vec<u32> = sheet
        .lines
        .iter()
        .flat_map(|line| line.syllables.iter())
        .map(|syllable| u32::try_from(syllable.tick).unwrap_or(u32::MAX))
        .collect();
    placed.sort_unstable();
    if placed.is_empty() {
        return Err("split the words into syllables first: there is nothing to time".to_owned());
    }
    let notes = match held.content {
        wavelyne_project::clip::ClipContent::Audio { .. } => None,
        _ => {
            // ⛔⛔ R4, the M4 code review (398.2): **the take's own notes — its
            // material — muted or not.** `placed_notes` plays nothing of a
            // muted clip (the rule for what is HEARD), so a producer who muted
            // the tapped take to rap over the beat was told nothing was heard.
            let mut onsets: Vec<u32> = crate::clipwindow::notes_in_window(project, held)
                .map(|placed| u32::try_from(placed.on_tick).unwrap_or(u32::MAX))
                .collect();
            onsets.sort_unstable();
            onsets.dedup();
            Some(onsets)
        }
    };
    let (meter, bpm) = opening(project);
    Ok(RapPlan {
        placed,
        bpm,
        meter,
        notes,
        ppq: project.ppq(),
        tempo: project.tempo_map().to_vec(),
        start_tick: held.start_tick,
    })
}

/// ⛔ **A recording's onsets, in ticks** — heard by the extractor every Freally
/// product shares (`freally_extract::onsets`, spectral flux; no AI), from the
/// take's own top, placed on the project's tempo map.
#[must_use]
pub fn rap_heard(mono: &[f32], sample_rate: u32, plan: &RapPlan) -> Vec<u32> {
    use freally_extract::onsets;
    if mono.is_empty() || sample_rate == 0 {
        return Vec::new();
    }
    let top = wavelyne_project::timeline::seconds_at(plan.start_tick, plan.ppq, &plan.tempo);
    let mut heard: Vec<u32> = onsets::detect(&onsets::analyse(mono, sample_rate))
        .into_iter()
        .map(|onset| {
            let tick = wavelyne_project::timeline::tick_at(
                top + f64::from(onset.at),
                plan.ppq,
                &plan.tempo,
            );
            u32::try_from(tick).unwrap_or(u32::MAX)
        })
        .collect();
    heard.sort_unstable();
    heard
}

/// ⛔ **The take timed**: each placed syllable matched to the nearest heard
/// onset in its reach (`craft::pocket_against`, Handscore's rule), its pocket,
/// and each heard syllable's offset in its flow-grid cell.
#[must_use]
pub fn rapped(plan: &RapPlan, heard: &[u32]) -> RappedTake {
    let take = wavelyne_score::lyrics::craft::pocket_against(&plan.placed, heard, plan.bpm);
    let bar = wavelyne_score::model::bar_ticks(plan.meter).max(1);
    let cells = plan
        .placed
        .iter()
        .zip(&take.offsets)
        .filter_map(|(&tick, ms)| {
            // ⛔ R3: the flow grid's own bar and cell — a syllable in a bar's
            // last 32nd is timed on the next downbeat, where the grid draws it.
            let (bar, cell) = wavelyne_score::lyrics::craft::grid_cell(tick, bar);
            Some(RappedCell {
                bar,
                cell,
                ms: (*ms)?.round(),
            })
        })
        .collect();
    RappedTake {
        matched: u32::try_from(take.matched).unwrap_or(u32::MAX),
        syllables: u32::try_from(plan.placed.len()).unwrap_or(u32::MAX),
        heard: u32::try_from(heard.len()).unwrap_or(u32::MAX),
        lean: take.lean,
        off: take.off,
        cells,
    }
}
