//! ⛔ **The arrangement view's half of the seam** — Phase 4, TASK-045 to
//! TASK-051.
//!
//! # Why a window rather than the project
//!
//! ⛔ FR-013 is **200 tracks × 2 000 clips**, which is 400 000 clips. Sending
//! them through `invoke` is hundreds of megabytes of JSON per read, and
//! `prd.md` § 2.4 already names that shape as the mistake the meter path exists
//! to avoid. So the front end asks for **what is on screen**: a window of
//! tracks, and the clips inside a span of ticks. `Project::clips_between`
//! answers it from a per-track index in time proportional to what is visible.
//!
//! ⚠ **The track list is not windowed and does not need to be.** Two hundred
//! track headers is a few kilobytes; two hundred thousand clips is not.
//!
//! # ⛔ One door in
//!
//! Every edit the arrangement can make is one variant of [`ArrangementEdit`],
//! and every variant becomes a `wavelyne_project::ops` gesture. There is no second
//! path from the interface to the model — the same rule `mixer` follows, for
//! the same reason: undo, redo, the journal, Session Rewind and the Split Sheet
//! are four readings of one log, and a mutation that bypasses it breaks all
//! four silently.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use wavelyne_project::clip::{Fade, FadeCurve};
use wavelyne_project::id::{ClipId, MidiSourceId, TrackId};
use wavelyne_project::op::{Edit, OpKind, Operation, ProjectField, Target};
use wavelyne_project::ops;
use wavelyne_project::project::{Marker, ProjectSettings, TimeSigMark};
use wavelyne_project::track::TrackKind;
use wavelyne_project::{length, ClipContent, Project};

/// How many notes a pattern outline carries before it is truncated.
///
/// ⛔ **A bound, because a pattern is untrusted input.** A file can declare a
/// pattern with a million notes in it, and the arrangement draws a clip a
/// centimetre high — past a few thousand strokes there is nothing left to see
/// and every one of them costs a JSON object across the seam. ⚠ The outline says
/// when it was truncated rather than pretending it was not.
pub const MAX_OUTLINE_NOTES: usize = 2_048;

/// One track, as the arrangement's headers draw it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct ArrangementTrack {
    /// Its identity.
    pub id: String,
    /// `audio`, `midi`, `group` or `master`.
    ///
    /// ⛔ **Audio and MIDI are distinct**, because TASK-046 draws them in
    /// different colours *and* different shapes, and TASK-049 refuses a drop of
    /// the wrong kind onto one.
    pub kind: String,
    /// What the producer calls it.
    pub name: String,
    /// Its colour, as `0x00RRGGBB`.
    pub color: u32,
    /// How tall it draws, in pixels.
    pub height: u32,
    /// The group it is folded into, if any.
    pub parent_id: Option<String>,
    /// How deep in the group tree it sits, for the header's indent.
    ///
    /// ⚠ Computed here rather than in the front end: the walk is bounded
    /// against a cyclic file, and doing it per frame in TypeScript would be a
    /// second implementation of the same walk.
    pub depth: u32,
    /// Muted by its own button.
    pub muted: bool,
    /// Soloed.
    pub soloed: bool,
    /// Armed for recording.
    pub armed: bool,
    /// Monitoring its input.
    pub monitor: bool,
    /// Rendered to audio to save CPU.
    pub frozen: bool,
    /// ⚠ Whether the chain has an instrument in it, for the generator badge.
    pub has_generator: bool,
    /// How many clips are on it, so a collapsed group can say what it holds.
    pub clip_count: u32,
    /// ⛔ **Its notes are a drum kit** — TASK-057. What the routing rule reads
    /// to decide that a clip here opens the drum grid rather than the roll.
    pub drum_kit: bool,
    /// ⛔⛔ **Locked: its notes and clips cannot be changed** — TASK-393A. What
    /// the header's lock, the mixer strip's and the sheet tray's chip all draw;
    /// `wavelyne_project`'s `Project::apply` is what refuses.
    ///
    /// ⚠ Always sent. Optional on the page's side, as [`ArrangementView::clip_revision`]
    /// is, so a row a test or an older answer built without it reads unlocked.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub locked: bool,
    /// ⛔ **Its comp** — which take lane plays where — TASK-059.
    ///
    /// ⚠ The list the take lanes draw from and the swipe writes back. It is
    /// the SAME list the planner reads — § 5.
    pub comp: Vec<wavelyne_project::takes::CompRegion>,
    // ⚠ **No `take_lanes` here, and that was measured.** A count of the lanes
    // in use means walking every clip on the track, and `two_hundred_tracks`
    // caught it at once: 119 ms to build a view that has 16 ms. The front end
    // already receives every drawn clip's `take_lane`, so it derives the rows
    // from what it is holding — no walk, and no second answer that could
    // disagree with the clips.
}

/// One clip, as the arrangement draws it.
///
/// ⚠ **Not a `Clip`.** The model's clip carries warp markers and a source start
/// frame that nothing on screen reads; this carries what is drawn, and the
/// content itself arrives separately as an outline that many clips share.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct ArrangementClip {
    /// Its identity.
    pub id: String,
    /// The track it sits on.
    pub track_id: String,
    /// Where it starts, in ticks.
    #[ts(type = "number")]
    pub start_tick: u64,
    /// How long it plays, in ticks.
    #[ts(type = "number")]
    pub length_ticks: u64,
    /// How far into the source it begins.
    #[ts(type = "number")]
    pub content_offset_ticks: u64,
    /// What the producer calls it.
    pub name: String,
    /// Its own colour, or `None` to inherit the track's.
    pub color: Option<u32>,
    /// Muted.
    pub muted: bool,
    /// Clip gain, in decibels.
    pub gain_db: f32,
    /// Whether the content repeats to fill the clip.
    pub loop_enabled: bool,
    /// How long the fade in lasts, in ticks.
    #[ts(type = "number")]
    pub fade_in_ticks: u64,
    /// How long the fade out lasts.
    #[ts(type = "number")]
    pub fade_out_ticks: u64,
    /// `audio` or `midi`.
    pub content: String,
    /// Which source it points at. ⚠ **Many clips share one** — that is what
    /// makes a pattern a pattern (§ 2.4b), and it is why the outline is fetched
    /// by source rather than by clip.
    pub source_id: String,
    /// Per-placement transposition, in semitones.
    pub transpose_semis: i8,
    /// ⛔ How many clips point at this source. What *Make unique* is for, and
    /// what tells a producer an edit is about to change thirty-two placements.
    pub placements: u32,
    /// ⛔ Which take lane it sits on — TASK-059.
    pub take_lane: u32,
    /// ⛔⛔ **WHAT ITS CONTENT IS DRAWN FROM, AS A TOKEN** — M2's `/simplify`,
    /// 2026-10-30. See [`source_revision`].
    ///
    /// ▶ The page kept every source's outline and waveform keyed by the
    /// project's one [`ArrangementView::clip_revision`], so a clip nudged, or
    /// one note written into one pattern, asked again for the outline and the
    /// waveform of every source in the window. ⛔ Per source now: it moves when
    /// what this clip's source draws moves — a pattern's notes and length, a
    /// recording's file — and never for the clip itself, so a clip move re-asks
    /// nothing and a note re-asks its own pattern alone.
    ///
    /// ⚠ **An opaque token: compare it, never order it.** Absent for a blank
    /// clip, which has no source to ask about.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source_revision: String,
    /// ⛔⛔ **WHICH GROUP IT MOVES, MUTES AND DELETES WITH** — TASK-437S: its place in the
    /// project's clip groups, or none. ⚠ Optional on the page's side, as `locked` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub group: Option<u32>,
}

/// What the arrangement needs to draw a frame that is not clips.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct ArrangementView {
    /// Every track, in the order it is drawn.
    pub tracks: Vec<ArrangementTrack>,
    /// ⛔ How far the timeline runs, in ticks — the end marker.
    #[ts(type = "number")]
    pub length_ticks: u64,
    /// Where the last clip, marker or loop end actually falls.
    ///
    /// ⚠ **What makes the ruler grow as content is placed near its end**
    /// (TASK-045A) without an operation being committed for it.
    #[ts(type = "number")]
    pub content_end_ticks: u64,
    /// ⛔ The two-hour ceiling, in ticks, for this project's tempo map.
    #[ts(type = "number")]
    pub max_length_ticks: u64,
    /// The same ceiling in minutes, so the message can name it.
    #[ts(type = "number")]
    pub max_length_minutes: u64,
    /// Ticks per quarter note.
    pub ppq: u32,
    /// The tempo map. ⚠ Everything is in ticks; seconds are derived.
    pub tempo_map: Vec<wavelyne_project::project::TempoMark>,
    /// The time-signature map, which is what the ruler's bars come from.
    pub time_sig_map: Vec<TimeSigMark>,
    /// The loop brace.
    pub loop_span: wavelyne_project::project::LoopSpan,
    /// The markers.
    pub markers: Vec<Marker>,
    /// The grid the arrangement snaps to, and whether the metronome is on.
    pub settings: ProjectSettings,
    /// ⛔⛔ **THE AUDIO ↔ MIDI BALANCE** — TASK-393B: −1 only the audio tracks,
    /// 0 both at full, +1 only the MIDI tracks. What the sheet tray's slider
    /// draws; it moves through [`ArrangementEdit::SetAudioMidiBalance`].
    ///
    /// ⚠ Always sent; optional on the page's side, as `locked` is — absent
    /// reads both at full.
    #[serde(default)]
    #[ts(as = "Option<f32>", optional)]
    pub audio_midi_balance: f32,
    /// How long the whole timeline lasts, in seconds, for the readout.
    pub length_seconds: f64,
    /// ⛔⛔ **WHICH CLIPS THIS ANSWER IS ABOUT** — TASK-368A, M1's reviews of
    /// 2026-10-28. See [`clip_revision`].
    ///
    /// ▶ The clips are a separate read (the window, [`clips`]), so a seam answer
    /// said nothing about whether the clips under it had moved — and every door
    /// that changed them had to remember to fetch them again. The audio editor,
    /// the piano roll and a take landing did not. ⛔ It moves with every change
    /// to a clip or to what one is drawn from, and never for a fader, so the
    /// page fetches the window when, and only when, this differs from the one
    /// it holds.
    ///
    /// ⚠ **An opaque token: compare it, never order it.** ⚠ Optional on the
    /// page's side and never empty here: a view the page did not get from
    /// [`view`] carries none, and a page that has no revision to trust reads the
    /// clips itself.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub clip_revision: String,
    /// ⛔⛔ **THE KUMITE BATTLE THE PROJECT HOLDS, TURN BY TURN** — CRB5, RC
    /// review of 2026-09-24.
    ///
    /// ▶ The battle is project state now, written by an operation every machine
    /// receives — so it arrives with every answer the seam gives, the way the
    /// markers do, and the panel draws the room's ONE turn order instead of
    /// asking a command for this machine's own. ⚠ Absent when no battle is
    /// running; each seat names an author, which the page resolves to a handle
    /// through the room's introductions.
    #[ts(optional)]
    #[serde(default, skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub battle: Option<BattleView>,
    /// ⛔⛔ **THE ARRANGEMENTS, AS THE PICKER DRAWS THEM** — TASK-437S. ⚠
    /// Empty for a project that has only ever had one; optional on the page's
    /// side, as `locked` is.
    #[serde(default, skip_deserializing)]
    #[ts(as = "Option<Vec<crate::arrangements::ArrangementEntry>>", optional)]
    pub arrangements: Vec<crate::arrangements::ArrangementEntry>,
}

/// ⛔ **A running battle, as the panel draws it** — CRB5.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct BattleView {
    /// ⛔ Who opened it — the only producer who may stop it while it runs.
    #[ts(type = "string")]
    pub host: wavelyne_project::id::AuthorId,
    /// Every turn, in order.
    pub seats: Vec<wavelyne_project::kumite::Seat>,
}

/// One note in a pattern's outline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct OutlineNote {
    /// Where it starts, in ticks from the start of the pattern.
    #[ts(type = "number")]
    pub start_tick: u64,
    /// How long it lasts.
    #[ts(type = "number")]
    pub length_ticks: u64,
    /// Its pitch.
    pub pitch: u8,
}

/// ⛔ **What a MIDI clip draws** — TASK-047, *clips drawn from their own
/// content*.
///
/// ⚠ **Fetched by source, not by clip.** Thirty-two placements of one pattern
/// share one outline, so a screen full of them is one round trip rather than
/// thirty-two.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct PatternOutline {
    /// Which pattern this is.
    pub source_id: String,
    /// How long the pattern is.
    #[ts(type = "number")]
    pub length_ticks: u64,
    /// The lowest pitch in it, so the clip can scale its rows to what is there.
    pub low_pitch: u8,
    /// The highest.
    pub high_pitch: u8,
    /// The notes, in time order.
    pub notes: Vec<OutlineNote>,
    /// ⚠ Whether there were more than [`MAX_OUTLINE_NOTES`] of them. Said out
    /// loud rather than drawn as if the pattern were shorter than it is.
    pub truncated: bool,
}

/// ⛔ **Every edit the arrangement can make, as one door.**
///
/// ⚠ Internally tagged and `camelCase`, like every other type that crosses the
/// seam — see `wavelyne_project::op` for why the wire shape is decided once.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "do")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum ArrangementEdit {
    /// Drags clips along the timeline, and between tracks.
    MoveClips {
        /// Where each one lands.
        moves: Vec<ClipLanding>,
    },
    /// ⚠ `Ctrl`/`Cmd`-drag: the same landing, as copies.
    CopyClips {
        /// Where each copy lands.
        moves: Vec<ClipLanding>,
    },
    /// Moves one clip's edge.
    TrimClip {
        /// Which clip.
        clip: String,
        /// Where it starts now.
        #[ts(type = "number")]
        start_tick: u64,
        /// How long it is now.
        #[ts(type = "number")]
        length_ticks: u64,
        /// How far into the source it begins now.
        #[ts(type = "number")]
        content_offset_ticks: u64,
    },
    /// ⛔ The blade. ⚠ Plural: one stroke across four clips is one undo press.
    ///
    /// ⛔⛔ **NOTHING IN THE PRODUCT SENDS THIS TODAY, AND IT IS KEPT ANYWAY.**
    ///
    /// ▶ Wiring review, 2026-09-17. The blade in `Timeline.tsx` emits
    /// `Cut { cuts }`, which carries each stroke's ANGLE and turns it into a
    /// crossfade — see `wavelyne_project::cut`. This is the square cut: split
    /// at a tick, no crossfade, which is what a *Split at the playhead* command
    /// wants and what a peer's edit arrives as.
    ///
    /// ⚠ **Kept because it is not a duplicate.** `SetClipLoop` was deleted in
    /// the same pass and this was not, and the difference is the whole rule: that
    /// one was a second seam door onto `ops::set_clip_loop`, which the audio
    /// editor's *Repeat* already owned — two doors onto one field that could
    /// drift. This is a distinct operation with no second way in.
    SplitClips {
        /// Which clips.
        clips: Vec<String>,
        /// Where the cut falls.
        #[ts(type = "number")]
        at_tick: u64,
    },
    /// ⛔ **Draws a blank audio clip — the span a take will be recorded into.**
    ///
    /// ▶ **Owner instruction, 2026-08-29:** *"draw in a blank audio clip that i
    /// can use to fill with a recording in a loop so that you don't go over
    /// that loop point or the end of the audio clip when recording."* Arming
    /// the track then sets `wavelyne_audio::record::Punch` from it, and the
    /// recorder physically cannot write outside it.
    DrawBlankClip {
        /// Which track it goes on. ⛔ Audio only — see the refusal in `apply`.
        track: String,
        /// Where it starts.
        #[ts(type = "number")]
        start_tick: u64,
        /// How long it is.
        #[ts(type = "number")]
        length_ticks: u64,
    },
    /// Deletes clips.
    RemoveClips {
        /// Which clips.
        clips: Vec<String>,
    },
    /// Renames one.
    RenameClip {
        /// Which clip.
        clip: String,
        /// What it is called now.
        name: String,
    },
    /// Recolours one, or gives it back its track's colour.
    SetClipColor {
        /// Which clip.
        clip: String,
        /// Its colour, or nothing.
        color: Option<u32>,
    },
    /// Moves a clip's gain.
    SetClipGain {
        /// Which clip.
        clip: String,
        /// How much, in decibels.
        gain_db: f32,
    },
    /// Mutes or unmutes a clip.
    SetClipMuted {
        /// Which clip.
        clip: String,
        /// Whether it is muted.
        muted: bool,
    },
    /// ⛔ **Mutes or unmutes many clips as ONE step** — the mute tool's stroke
    /// (TASK-437Q), and the selection's *Mute* and *Unmute*. One undo for the
    /// lot, where a [`Self::SetClipMuted`] per clip would be one each.
    SetClipsMuted {
        /// Which clips.
        clips: Vec<String>,
        /// Whether they are muted.
        muted: bool,
    },
    /// Drags a fade from a clip's top corner.
    SetClipFades {
        /// Which clip.
        clip: String,
        /// How long the fade in is, in ticks.
        #[ts(type = "number")]
        fade_in_ticks: u64,
        /// How long the fade out is.
        #[ts(type = "number")]
        fade_out_ticks: u64,
        /// Which shape both take.
        curve: FadeCurve,
    },
    /// ⛔ **One swipe across the take lanes** — TASK-059, FR-021.
    ///
    /// ⛔ **Choosing, not editing.** No audio moves and nothing is trimmed:
    /// this writes *"these bars play lane N"*, in one operation and one press of
    /// undo. See `takes::swipe`.
    CompSwipe {
        /// Which track.
        track: String,
        /// Where the swipe began.
        #[ts(type = "number")]
        from_tick: u64,
        /// Where it ended.
        #[ts(type = "number")]
        to_tick: u64,
        /// Which lane it chose.
        lane: u32,
    },
    /// ⛔ **Takes one span back out of the comp**, leaving it unchosen.
    ///
    /// ⚠ Different from choosing lane 0 — see `takes::comp_at`.
    CompClear {
        /// Which track.
        track: String,
        /// Where to start.
        #[ts(type = "number")]
        from_tick: u64,
        /// Where to stop.
        #[ts(type = "number")]
        to_tick: u64,
    },
    /// ⛔ How long a crossfade sits at each comp seam — TASK-059.
    SetCompCrossfade {
        /// Which track.
        track: String,
        /// How long, in ticks.
        #[ts(type = "number")]
        ticks: u64,
    },
    /// ⛔ **Deletes ONE take, and its audio with it** — TASK-060, FR-019.
    ///
    /// ⛔ **The only way a take is ever lost.** Nothing else prunes: not
    /// comping, not re-recording, not saving, not flattening. The surface that
    /// sends this confirms first.
    DeleteTake {
        /// Which take.
        clip: String,
    },
    /// ⛔ **THE CUT** — one blade stroke, one operation — TASK-061, FR-020.
    ///
    /// ⛔ **The whole stroke is ONE undo step**, however many clips it crossed.
    /// The front end works out the intersections — it is the only thing that
    /// knows the arrangement's zoom, scroll and row layout — and sends them all
    /// at once. See `ops::cut`.
    Cut {
        /// Every clip the stroke crossed, and where.
        cuts: Vec<wavelyne_project::cut::CutAt>,
    },
    /// ⛔ Forks a clip off the pattern it shares — *Make unique*.
    MakeClipUnique {
        /// Which clip.
        clip: String,
    },
    /// ⛔⛔ **Places a pattern on a MIDI track — an existing one, or a new
    /// empty one.**
    ///
    /// ▶ Until 2026-09-19 this could only ever make an empty pattern: the
    /// handler called `MidiSource::empty` unconditionally, so a producer could
    /// build a pattern in the rack and had **no way at all** to put it on the
    /// timeline. The reuse `ClipContent::Midi` was designed for — *"editing
    /// the source changes every placement of it, which is what a pattern
    /// is"* — had no gesture that could reach it.
    ///
    /// ⛔ **One variant, not two.** A sibling `PlaceExistingPattern` would be
    /// `[[two-doors-onto-one-field]]`, the defect `ArrangementEdit::SetClipLoop`
    /// was deleted on 2026-09-17 for being. `None` is the old behaviour,
    /// exactly.
    PlacePattern {
        /// Which track.
        track: String,
        /// Where it starts.
        #[ts(type = "number")]
        start_tick: u64,
        /// How long it is.
        #[ts(type = "number")]
        length_ticks: u64,
        /// ⛔⛔ **Which notes to point at, or `None` for a new empty
        /// pattern.**
        ///
        /// ⚠ A [`MidiSourceId`](wavelyne_project::id::MidiSourceId), so the
        /// clip is a **live reference**: place it twice and one edit to the
        /// source changes both placements. That is the whole of TASK-037A and
        /// the reason *Make unique* exists to break it on purpose.
        #[serde(default)]
        source: Option<String>,
    },
    /// ⛔⛔ **PLACE PATTERN: A PATTERN RACK PATTERN, EVERY ROW ON ITS OWN TRACK
    /// AT ONCE** — TASK-387B (owner, 2026-10-31: *"Place pattern puts every
    /// row's part on its own track at the playhead as one undo step, linked so
    /// editing the pattern changes every placement"*).
    ///
    /// ⚠ **Through this door, not the rack's**: putting material on the
    /// timeline is an arrangement edit, the rule the rack's per-row Place
    /// already keeps (OWNER-B3). What a pattern is made of is the rack's to say
    /// — `patternrack::place`, from `patternrack::parts_of`'s rows.
    PlaceRackPattern {
        /// Which pattern.
        pattern: String,
        /// Where on the timeline.
        #[ts(type = "number")]
        start_tick: u64,
    },
    /// ⛔⛔ **PAINT: THE PICKED ITEM, COPIED END TO END ALONG A LANE** —
    /// TASK-437O (owner, 2026-11-04: *"the patterns you can click and put into
    /// the actual arrangement view like you can in FL Studio"*). A click is one
    /// start, a stroke many — ⛔ one operation either way, so one undo takes the
    /// whole stroke back. What each kind places is `palette::paint`'s.
    PaintClips {
        /// What the picker's entry is.
        kind: crate::palette::PaletteKind,
        /// Its id, as the picker lists it.
        id: String,
        /// The lane it is painted on. ⚠ A Pattern Rack pattern's rows have their
        /// own tracks, so it reads only the starts.
        track: String,
        /// Where each copy starts.
        #[ts(type = "Array<number>")]
        starts: Vec<u64>,
    },
    /// ⛔⛔ **MERGE: PATTERN CLIPS INTO ONE NEW PATTERN** — TASK-437S (FL's *merge pattern
    /// clips*). See `playlist::merge_patterns`.
    MergePatterns {
        /// The clips, on one track.
        clips: Vec<String>,
    },
    /// ⛔⛔ **STRETCH: AN AUDIO CLIP'S EDGE DRAGGED, ITS MATERIAL FITTED** — TASK-437S (FL's
    /// stretch mode, by function). See `playlist::stretch_clip`.
    StretchClip {
        /// Which clip.
        clip: String,
        /// Where it starts now.
        #[ts(type = "number")]
        start_tick: u64,
        /// How long it is now.
        #[ts(type = "number")]
        length_ticks: u64,
    },
    /// ⛔ **A track cloned with its device chain and clips** — TASK-437S. See
    /// `playlist::clone_track`.
    CloneTrack {
        /// Which track.
        track: String,
    },
    /// ⛔ **A track named after its first clip** — TASK-437S (FL's *auto name*).
    AutoNameTrack {
        /// Which track.
        track: String,
    },
    /// ⛔⛔ **CLIPS GROUPED** — TASK-437S (FL's *group*): they move, mute and delete as one.
    GroupClips {
        /// The clips, two or more.
        clips: Vec<String>,
    },
    /// ⛔ **Their groups undone** — every group one of them is in.
    UngroupClips {
        /// The clips.
        clips: Vec<String>,
    },
    /// ⛔ **A track moved up (−1) or down (+1) past its neighbour** — TASK-437S.
    MoveTrack {
        /// Which track.
        track: String,
        /// Which way.
        step: i32,
    },
    /// ⛔⛔ **OPENS TIME ACROSS THE WHOLE SONG** — TASK-437Q (FL Studio's *insert
    /// space*, by function): every clip and marker at or after `at` moves later
    /// by `ticks`, as one step. See `spans::insert_time`.
    InsertTime {
        /// Where the room opens.
        #[ts(type = "number")]
        at: u64,
        /// How much room.
        #[ts(type = "number")]
        ticks: u64,
    },
    /// ⛔⛔ **TAKES A SPAN OUT OF THE SONG** — TASK-437Q (*delete space*): what is
    /// wholly inside goes, what is after closes up, as one step. See
    /// `spans::delete_time`.
    DeleteTime {
        /// Where the span starts.
        #[ts(type = "number")]
        from: u64,
        /// Where it ends.
        #[ts(type = "number")]
        to: u64,
    },
    /// ⛔ **Every named track at one height, as one step** — TASK-437Q's size
    /// presets.
    SetTracksHeight {
        /// Which tracks.
        tracks: Vec<String>,
        /// How tall, in pixels.
        height: u32,
    },
    /// Drags a track's bottom edge.
    SetTrackHeight {
        /// Which track.
        track: String,
        /// How tall, in pixels.
        height: u32,
    },
    /// Recolours a track.
    SetTrackColor {
        /// Which track.
        track: String,
        /// Its colour, as `0x00RRGGBB`.
        color: u32,
    },
    /// Folds a track into a group, or takes it out of one.
    SetTrackParent {
        /// Which track.
        track: String,
        /// Which group, or nothing.
        parent: Option<String>,
    },
    /// ⛔⛔ **Locks a track, or unlocks it** — TASK-393A (owner, 2026-11-02:
    /// the sheet tray chip's *Lock* locks the track). One undo step, saved
    /// with the project and carried to a room's peers like the colour is.
    /// ⚠ The header's lock, the mixer strip's and the tray's chip all send
    /// this one door.
    SetTrackLocked {
        /// Which track.
        track: String,
        /// Whether its notes and clips are locked.
        locked: bool,
    },
    /// ⛔⛔ **Moves the Audio ↔ MIDI balance** — TASK-393B: −1 only the audio
    /// tracks, 0 both at full, +1 only the MIDI tracks. ⚠ Clamped to its
    /// travel; a value that is not a number is refused. A drag is one undo
    /// step, the way the master fader's is, and nothing is written into any
    /// track's own fader.
    SetAudioMidiBalance {
        /// Where the slider is.
        balance: f32,
    },
    /// ⛔ Drags the end of the timeline. The ceiling is two hours.
    SetLength {
        /// How far it runs now.
        #[ts(type = "number")]
        ticks: u64,
    },
    /// Drags the loop brace.
    SetLoop {
        /// Where it starts.
        #[ts(type = "number")]
        start: u64,
        /// Where it ends.
        #[ts(type = "number")]
        end: u64,
        /// Whether it is on.
        enabled: bool,
    },
    /// Replaces every marker on the timeline.
    SetMarkers {
        /// The markers.
        markers: Vec<Marker>,
    },
    /// Replaces the whole tempo map.
    SetTempoMap {
        /// The map.
        map: Vec<wavelyne_project::project::TempoMark>,
    },
    /// Replaces the whole time-signature map.
    SetTimeSigMap {
        /// The map.
        map: Vec<TimeSigMark>,
    },
    /// ⛔⛔ **RE-ROLL THE PROJECT'S SEED.**
    ///
    /// ▶ **`ops::reroll_seed` had no caller, and that is the seventh time.**
    /// The seed is in the model, it rides with the arrangement index, it
    /// reaches `Context::seed`, and six devices read it — `Wavelyne Stutter`, `Wavelyne Lo-Fi`,
    /// `Wavelyne Granular Player`, `Wavelyne Section Player` and the rest. **Nothing could change it.** A seeded
    /// device whose seed is always zero is a device with one behaviour, and
    /// every gate that hand-made a `Context` was green over it.
    ///
    /// ⚠ **The new seed comes from the CALLER, not from here.** A gesture that
    /// generated its own randomness would not replay: the operation log is
    /// what makes an undo exact, and an operation that answered differently
    /// each time it was applied would make a re-opened project sound different
    /// from the one that was saved.
    RerollSeed {
        /// The seed to move to. ⚠ Below 2⁵³ — see `ops::reroll_seed`.
        #[ts(type = "number")]
        seed: u64,
    },
    /// ⛔⛔ **Changes the snap grid — as a MODE, not a tick count.**
    ///
    /// ▶ It was `ticks: u64`, and `ProjectSettings::snap_ticks` had zero
    /// readers: the `<select>` wrote a local zustand field and the project never
    /// heard about it, so the choice reverted on every restart. ⚠ The modes
    /// are `src/lib/bars.ts`'s `SNAP_MODES`, and a tick count cannot express
    /// `adaptive` (a rule about zoom) or `triplet`/`bar` (which follow the time
    /// signature in force). See `ProjectSettings::snap`.
    SetSnap {
        /// The mode, as its token.
        mode: String,
    },
    /// Turns the metronome on or off.
    SetMetronome {
        /// Whether it clicks.
        on: bool,
    },
    /// ⛔⛔ **WHICH VIEW THE MIXER SHOWS** — TASK-866 (the owner, 2026-11-14:
    /// *"complex & simple view of mixer"*). The project's own setting
    /// (`ProjectSettings::mixer_view`), written like the snap mode: one settings
    /// write, one undo press, every window and every peer on the same view.
    SetMixerView {
        /// The view, as its token: one of `wavelyne_project::project::MIXER_VIEWS`.
        view: String,
    },
    /// ⛔⛔ **EVERY EFFECT ON THE MASTER, OFF OR ON AT ONCE** — TASK-869 (the
    /// owner, 2026-11-14: *"all effects on off for master"*). The project's own
    /// setting (`ProjectSettings::master_effects_off`): one settings write, so
    /// one undo press, and no device's own switch is written.
    SetMasterEffects {
        /// Whether the master's effects play.
        on: bool,
    },
}

/// Where one clip lands.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ClipLanding {
    /// Which clip.
    pub clip: String,
    /// Which track it lands on.
    pub track: String,
    /// Where it starts.
    #[ts(type = "number")]
    pub start_tick: u64,
}

/// Why an arrangement edit could not become a gesture.
///
/// ⚠ **A sentence, not a code.** Every one of these is shown to a producer, and
/// "the timeline runs to 120 minutes" is a thing somebody can act on where
/// "E_RANGE" is not.
pub type EditError = String;

/// ⛔ **Turns one arrangement edit into one gesture.**
///
/// ⚠ It reads the project and never writes to it — `Session::commit` is what
/// applies the result, exactly as everywhere else in the product.
///
/// # Errors
/// Names the thing that was not there, in the producer's words.
#[allow(clippy::too_many_lines)]
pub fn gesture(
    project: &Project,
    edit: &ArrangementEdit,
) -> Result<(OpKind, Vec<Edit>), EditError> {
    match edit {
        ArrangementEdit::MoveClips { moves } => Ok(ops::move_clips_to(project, &landings(moves)?)),
        ArrangementEdit::CopyClips { moves } => {
            Ok(ops::duplicate_clips(project, &landings(moves)?))
        }
        ArrangementEdit::TrimClip {
            clip,
            start_tick,
            length_ticks,
            content_offset_ticks,
        } => Ok(ops::trim_clip(
            project,
            clip_id(clip)?,
            *start_tick,
            *length_ticks,
            *content_offset_ticks,
        )),
        ArrangementEdit::SplitClips { clips, at_tick } => {
            // ⛔ **One operation for the whole stroke.** A blade drawn across
            // four clips is one gesture, so undoing it is one press — see
            // `op::Operation`'s note on granularity.
            let mut edits = Vec::new();
            for text in clips {
                if let Some((_, mut cut)) = ops::split_clip(project, clip_id(text)?, *at_tick) {
                    edits.append(&mut cut);
                }
            }
            if edits.is_empty() {
                return Err("the cut did not fall inside any of those clips".to_owned());
            }
            Ok((OpKind::TrimClip, edits))
        }
        ArrangementEdit::DrawBlankClip {
            track,
            start_tick,
            length_ticks,
        } => {
            let id = track_id(track)?;
            let found = project
                .track(id)
                .ok_or_else(|| "there is no such track".to_owned())?;
            // ⛔ **Audio tracks only, and refused rather than ignored.** A
            // blank span is a place a microphone's take goes; drawing one on a
            // MIDI track would be a clip that can never be filled, and drawing
            // one on the master would be a punch on a bus nothing records.
            // ⚠ An empty pattern clip is a reasonable thing to want and it is
            // NOT this — it needs a `MidiSource` to point at, and inventing one
            // silently here would be a second way to make a pattern.
            if found.kind != TrackKind::Audio {
                return Err(
                    "a blank clip is recorded into, so it goes on an audio track".to_owned(),
                );
            }
            // ⚠ **A zero-length drag is not a clip.** A press with no travel is
            // how a producer cancels, and a span with no length would be a
            // punch whose end is its start — which `Arm::set_punch` refuses
            // anyway, one layer further down.
            if *length_ticks == 0 {
                return Err("that span has no length".to_owned());
            }
            Ok(ops::add_clip(ops::blank_clip(
                id,
                *start_tick,
                *length_ticks,
                // ⚠ Its own word rather than the track's name: a producer
                // looking at four drawn spans wants to know they are empty, and
                // the take renames it when it lands.
                "Take",
            )))
        }
        ArrangementEdit::RemoveClips { clips } => {
            let ids: Result<Vec<ClipId>, EditError> =
                clips.iter().map(|text| clip_id(text)).collect();
            // ⛔ CRPA6: `remove_clips_from`, which sees the pattern rack — a
            // row playing a clip that is gone is cleared in the SAME operation,
            // so one undo puts both back. `remove_clips` takes no project.
            Ok(ops::remove_clips_from(project, &ids?))
        }
        ArrangementEdit::RenameClip { clip, name } => {
            Ok(ops::rename_clip(clip_id(clip)?, name.clone()))
        }
        ArrangementEdit::SetClipColor { clip, color } => {
            ops::set_clip_color(project, clip_id(clip)?, *color)
                .ok_or_else(|| "there is no such clip".to_owned())
        }
        ArrangementEdit::SetClipGain { clip, gain_db } => {
            Ok(ops::set_clip_gain(clip_id(clip)?, *gain_db))
        }
        ArrangementEdit::SetClipMuted { clip, muted } => {
            Ok(ops::set_clip_muted(clip_id(clip)?, *muted))
        }
        ArrangementEdit::SetClipsMuted { clips, muted } => {
            if clips.is_empty() {
                return Err("there are no clips to mute".to_owned());
            }
            let mut edits = Vec::new();
            for clip in clips {
                edits.extend(ops::set_clip_muted(clip_id(clip)?, *muted).1);
            }
            Ok((OpKind::EditClip, edits))
        }
        ArrangementEdit::SetClipFades {
            clip,
            fade_in_ticks,
            fade_out_ticks,
            curve,
        } => ops::set_clip_fades(
            project,
            clip_id(clip)?,
            Fade {
                length_ticks: *fade_in_ticks,
                curve: *curve,
            },
            Fade {
                length_ticks: *fade_out_ticks,
                curve: *curve,
            },
        )
        .ok_or_else(|| "there is no such clip".to_owned()),
        ArrangementEdit::Cut { cuts } => Ok(ops::cut(project, cuts)),

        ArrangementEdit::DeleteTake { clip } => ops::delete_take(project, clip_id(clip)?)
            .ok_or_else(|| "there is no such take".to_owned()),

        ArrangementEdit::CompSwipe {
            track,
            from_tick,
            to_tick,
            lane,
        } => ops::comp_swipe(project, track_id(track)?, *from_tick, *to_tick, *lane)
            .ok_or_else(|| "there is no such track".to_owned()),

        ArrangementEdit::CompClear {
            track,
            from_tick,
            to_tick,
        } => ops::comp_clear(project, track_id(track)?, *from_tick, *to_tick)
            .ok_or_else(|| "there is no such track".to_owned()),

        ArrangementEdit::SetCompCrossfade { track, ticks } => {
            Ok(ops::set_comp_crossfade(track_id(track)?, *ticks))
        }

        ArrangementEdit::MakeClipUnique { clip } => ops::make_clip_unique(project, clip_id(clip)?)
            .ok_or_else(|| "only a MIDI clip can be made unique".to_owned()),
        ArrangementEdit::PlaceRackPattern {
            pattern,
            start_tick,
        } => crate::patternrack::place(project, pattern, *start_tick),
        ArrangementEdit::PaintClips {
            kind,
            id,
            track,
            starts,
        } => crate::palette::paint(project, *kind, id, track, starts),
        ArrangementEdit::MergePatterns { clips } => crate::playlist::merge_patterns(project, clips),
        ArrangementEdit::StretchClip {
            clip,
            start_tick,
            length_ticks,
        } => crate::playlist::stretch_clip(project, clip, *start_tick, *length_ticks),
        ArrangementEdit::CloneTrack { track } => crate::playlist::clone_track(project, track),
        ArrangementEdit::AutoNameTrack { track } => {
            crate::playlist::auto_name_track(project, track)
        }
        ArrangementEdit::GroupClips { clips } => crate::playlist::group_clips(project, clips),
        ArrangementEdit::UngroupClips { clips } => crate::playlist::ungroup_clips(project, clips),
        ArrangementEdit::MoveTrack { track, step } => {
            crate::playlist::move_track(project, track, *step)
        }
        ArrangementEdit::PlacePattern {
            track,
            start_tick,
            length_ticks,
            source,
        } => {
            let id = track_id(track)?;
            let found = project
                .track(id)
                .ok_or_else(|| "there is no such track".to_owned())?;
            if found.kind != TrackKind::Midi {
                // ⛔ TASK-049's rule, at the model rather than at the cursor: a
                // pattern belongs on a MIDI track and nowhere else.
                return Err("a pattern can only go on a MIDI track".to_owned());
            }
            // ⛔⛔ **THE TWO CASES DIFFER BY ONE THING: WHETHER THE NOTES ARE
            // NEW.** ▶ An existing source is pointed AT, never copied — copying
            // here would make every placement its own island and quietly delete
            // the reuse the whole design exists for, while looking identical on
            // screen the day it shipped.
            let (source_id, name, mut edits) = match source {
                Some(source) => {
                    let source_id = self::source_id(source)?;
                    let found = project
                        .midi_source(source_id)
                        .ok_or_else(|| "there is no such pattern".to_owned())?;
                    // ⚠ The clip takes the pattern's OWN name rather than a
                    // fresh *Pattern N*: on the timeline a producer is looking
                    // for *Verse drums*, and two placements of one pattern
                    // reading as two different names is the thing that makes
                    // reuse invisible.
                    (source_id, found.name.clone(), Vec::new())
                }
                None => {
                    let pattern =
                        wavelyne_project::source::MidiSource::empty("Pattern", *length_ticks);
                    let source_id = pattern.id;
                    // ⚠ The pattern first, then the clip that points at it — the
                    // second edit sees the first through `Staged`. Reversed, it
                    // is refused as a dangling reference.
                    let (_, edits) = ops::add_midi_source(pattern);
                    (source_id, pattern_name(project), edits)
                }
            };
            let (_, mut placed) =
                ops::place_pattern(id, source_id, *start_tick, *length_ticks, name);
            edits.append(&mut placed);
            Ok((OpKind::AddClip, edits))
        }
        ArrangementEdit::InsertTime { at, ticks } => {
            crate::spans::insert_time(project, *at, *ticks)
        }
        ArrangementEdit::DeleteTime { from, to } => crate::spans::delete_time(project, *from, *to),
        ArrangementEdit::SetTracksHeight { tracks, height } => {
            crate::spans::set_tracks_height(tracks, *height)
        }
        ArrangementEdit::SetTrackHeight { track, height } => {
            Ok(ops::set_track_height(track_id(track)?, *height))
        }
        ArrangementEdit::SetTrackColor { track, color } => {
            Ok(ops::set_track_color(track_id(track)?, *color))
        }
        ArrangementEdit::SetTrackParent { track, parent } => {
            let parent = match parent {
                Some(text) => Some(track_id(text)?),
                None => None,
            };
            let track = track_id(track)?;
            let fold = ops::set_track_parent(project, track, parent).ok_or_else(|| {
                "a track cannot be folded into itself or into one of its own children".to_owned()
            })?;
            // ⛔⛔ **NOR INTO A GROUP IT ALREADY HEARS** — `/code-review`, Phase
            // M2 (A2-3). ▶ An 808 keyed from *Drums* and then folded into it
            // left the mixer with no order: the whole session stopped
            // rebuilding its plan, and every export failed. Asked of the
            // engine's own order — see `mixer::fold_closes_loop`.
            if parent.is_some_and(|parent| crate::mixer::fold_closes_loop(project, track, parent)) {
                return Err(
                    "a track cannot go into a group it already hears through a sidechain \
                            key or a note route — that would make a loop"
                        .to_owned(),
                );
            }
            Ok(fold)
        }
        ArrangementEdit::SetTrackLocked { track, locked } => {
            let id = track_id(track)?;
            if project.track(id).is_none() {
                return Err("there is no such track".to_owned());
            }
            Ok(ops::set_track_locked(id, *locked))
        }
        ArrangementEdit::SetAudioMidiBalance { balance } => {
            // ⚠ Refused here, in the producer's words, before `apply` refuses
            // it in the model's.
            if !balance.is_finite() {
                return Err("the Audio ↔ MIDI balance has to be a number".to_owned());
            }
            Ok(ops::set_audio_midi_balance(*balance))
        }
        ArrangementEdit::SetLength { ticks } => Ok(ops::set_length(*ticks)),
        ArrangementEdit::SetLoop {
            start,
            end,
            enabled,
        } => Ok(ops::set_loop(*start, *end, *enabled)),
        ArrangementEdit::SetMarkers { markers } => Ok(ops::set_markers(markers.clone())),
        ArrangementEdit::SetTempoMap { map } => Ok(ops::set_tempo_map(map.clone())),
        ArrangementEdit::SetTimeSigMap { map } => Ok(ops::set_time_sig_map(map.clone())),
        ArrangementEdit::RerollSeed { seed } => Ok(ops::reroll_seed(project.settings(), *seed)),
        ArrangementEdit::SetSnap { mode } => Ok(ops::set_settings(ProjectSettings {
            snap: mode.clone(),
            ..project.settings().clone()
        })),
        ArrangementEdit::SetMetronome { on } => Ok(ops::set_settings(ProjectSettings {
            metronome: *on,
            ..project.settings().clone()
        })),
        ArrangementEdit::SetMixerView { view } => {
            // ⚠ Only a view there is: a command can arrive from anywhere, and a
            // token nothing reads would be saved into the project for good.
            if !mixer_view_known(view) {
                return Err("that is not a view the mixer has".to_owned());
            }
            Ok(ops::set_settings(ProjectSettings {
                mixer_view: view.clone(),
                ..project.settings().clone()
            }))
        }
        ArrangementEdit::SetMasterEffects { on } => Ok(ops::set_settings(ProjectSettings {
            master_effects_off: !*on,
            ..project.settings().clone()
        })),
    }
}

/// ⛔ Whether `view` is one of the mixer's views (TASK-866).
fn mixer_view_known(view: &str) -> bool {
    wavelyne_project::project::MIXER_VIEWS.contains(&view)
}

/// A name for a new pattern that says which one it is.
fn pattern_name(project: &Project) -> String {
    format!("Pattern {}", project.midi_sources().count() + 1)
}

/// Parses every landing, or names the first one that is not an id.
fn landings(moves: &[ClipLanding]) -> Result<Vec<(ClipId, TrackId, u64)>, EditError> {
    moves
        .iter()
        .map(|landing| {
            Ok((
                clip_id(&landing.clip)?,
                track_id(&landing.track)?,
                landing.start_tick,
            ))
        })
        .collect()
}

/// ⛔ **What a clip holds, as the page spells it** — `audio`, `midi` or
/// `blank`. ⚠ The one copy: the arrangement and the pattern rack both put it on
/// the wire, because the editor router reads one vocabulary.
///
/// ⛔ **`blank` is its own word, not "audio" with an empty id.** The arrangement
/// draws a blank clip as an outline waiting for a take and the editor router
/// must not open a waveform on it, and both of those ask this string. The
/// *word* is what tells it from a clip whose file went missing.
pub(crate) const fn content_word(content: &wavelyne_project::ClipContent) -> &'static str {
    match content {
        wavelyne_project::ClipContent::Audio { .. } => "audio",
        wavelyne_project::ClipContent::Midi { .. } => "midi",
        wavelyne_project::ClipContent::Blank => "blank",
    }
}

/// ⛔ Garbage is an error, never a nil id — see `wavelyne_project::id`.
/// ⚠ `pub(crate)` for the reason [`track_id`] is: `patternrack.rs` needs the
/// same parser and the same message, and two would drift.
pub(crate) fn clip_id(text: &str) -> Result<ClipId, EditError> {
    ClipId::parse(text).ok_or_else(|| "that is not a clip id".to_owned())
}

/// The same, for a track.
///
/// ⚠ `pub(crate)` because `lyrics.rs` had a byte-identical copy of it. One
/// parser, one message: two would drift the first time the wording changed.
pub(crate) fn track_id(text: &str) -> Result<TrackId, EditError> {
    TrackId::parse(text).ok_or_else(|| "that is not a track id".to_owned())
}

/// The same, for a pattern.
fn source_id(text: &str) -> Result<MidiSourceId, EditError> {
    MidiSourceId::parse(text).ok_or_else(|| "that is not a pattern id".to_owned())
}

/// ⛔ **Everything the arrangement draws that is not a clip.**
///
/// ⚠ Its clip revision read off the log here; a caller holding the session
/// takes [`crate::session::Session::arrangement_view`], which keeps it.
#[must_use]
pub fn view(project: &Project) -> ArrangementView {
    view_at(project, clip_revision(project))
}

/// ⛔ **[`view`], with the clip revision already known** — the session's
/// cached one ([`crate::session::Session::clip_revision`]).
#[must_use]
pub fn view_at(project: &Project, clip_revision: String) -> ArrangementView {
    let tracks = project
        .tracks()
        .iter()
        .map(|track| ArrangementTrack {
            id: track.id.to_string(),
            kind: crate::mixer::kind_name(track.kind).to_owned(),
            name: track.name.clone(),
            color: track.color,
            height: track.height,
            parent_id: track.parent_id.map(|parent| parent.to_string()),
            depth: depth_of(project, track.id),
            muted: track.muted,
            soloed: track.soloed,
            armed: track.armed,
            monitor: track.monitor,
            frozen: track.frozen,
            has_generator: track
                .chain
                .devices
                .iter()
                .any(|device| device.domain == wavelyne_project::track::Domain::Instrument),
            // ⚠ From the index, not by building the list — see
            // `Project::clip_count_on`.
            clip_count: project.clip_count_on(track.id) as u32,
            drum_kit: track.drum_kit,
            locked: track.locked,
            comp: track.comp.clone(),
        })
        .collect();

    let length_ticks = project.length_ticks();
    ArrangementView {
        tracks,
        length_ticks,
        content_end_ticks: project.content_end_tick(),
        max_length_ticks: project.max_length_ticks(),
        max_length_minutes: length::MAX_LENGTH_MINUTES,
        ppq: project.ppq(),
        tempo_map: project.tempo_map().to_vec(),
        time_sig_map: project.time_sig_map().to_vec(),
        loop_span: project.loop_span(),
        markers: project.markers().to_vec(),
        settings: project.settings().clone(),
        audio_midi_balance: project.audio_midi_balance(),
        length_seconds: project.seconds_at(project.timeline_end_tick()),
        clip_revision,
        battle: project.battle().map(|arena| BattleView {
            host: arena.host,
            seats: arena.schedule(),
        }),
        arrangements: crate::arrangements::entries(project),
    }
}

/// How deep in the group tree a track sits.
///
/// ⚠ Bounded by the track count. A project file can carry a parent cycle, and an
/// unbounded walk over one hangs the arrangement on open — the same guard
/// `ops::set_track_parent` and `Mixer::feeds` both carry.
fn depth_of(project: &Project, track: TrackId) -> u32 {
    let mut depth = 0;
    let mut at = project.track(track).and_then(|found| found.parent_id);
    for _ in 0..project.track_count() {
        let Some(current) = at else {
            break;
        };
        depth += 1;
        at = project.track(current).and_then(|found| found.parent_id);
    }
    depth
}

/// ⛔⛔ **THE CLIP REVISION: THE NEWEST OPERATION THAT CHANGED A CLIP, BY ID AND
/// STAMP** — TASK-368A. See [`ArrangementView::clip_revision`].
///
/// # ⛔ Why it is read off the log rather than counted
///
/// ▶ A counter bumped as clip-touching operations apply is the shape this task
/// exists to get rid of: a session method — a commit, an undo, a peer's
/// operation, a recovery, an adoption — that forgot to bump it would draw
/// stale clips with every gate green, exactly as each page door that forgot to
/// fetch them did. ⛔ **The log is the one record every change passes through**
/// — `Project::commit_as` and `Project::accept` both append, an undo is an
/// ordinary operation in it, a journal replays into it — so a revision read
/// off it cannot be forgotten by a door, because no door computes it.
///
/// ⚠ **The id AND the stamp**: a later frame of a drag (a clip's gain) is
/// merged into the operation in place, keeping its id, and a merge always
/// carries a newer stamp — see `OperationLog::mark`. ⚠ **Never the stamp
/// alone**: two peers can stamp different operations with the same Lamport
/// number.
///
/// ⚠ **A project with no clip operation is its own id.** Two template projects
/// hold none at all, and a window that compared one empty answer with the next
/// would keep the first project's clips. A project's later clip operation has a
/// fresh id, so the two never meet.
///
/// # ⚠ What it costs, measured where it is read
///
/// The walk runs from the newest operation back to the newest one that changed
/// a clip, so its length is the number of operations since a clip was last
/// touched: one, almost always, and one per distinct mixer gesture during a
/// mixdown — a fader drag is one operation however many frames it has.
/// `the_clip_revision_follows_the_clips` keeps it inside a frame at twenty
/// thousand of them. ⛔ **And the seam does not walk it per answer**: the
/// session keeps the last one and reads only the operations since
/// ([`crate::session::Session::clip_revision`]) — a fader drag's every frame
/// was a walk back to the last clip edit.
///
/// ⚠ **What it cannot see**: a change made outside the log — `relink_audio`,
/// which points a source at a file that has just arrived or been found. ▶
/// `/code-review`, Phase M2 (A2-5): this said a relink that rides a peer's
/// operation arrives with it. It does not: `sync_admit` (and an adopted
/// project's join) looks for the file AFTER the admit, with the lock given
/// back, and writes it back under a second one — so a window could take this
/// revision between the two and never be told the clip had its file. ⛔ The
/// session counts every relink beside the log's answer
/// ([`crate::session::Session::clip_revision`]), and the seam answers with
/// that; this walk, on a bare project, is the log's alone.
#[must_use]
pub fn clip_revision(project: &Project) -> String {
    newest_clip_edit(project.log().operations()).unwrap_or_else(|| project.id().to_string())
}

/// ⛔ **The revision `operations` name, or `None` when none of them changed a
/// clip** — [`clip_revision`]'s walk, over a slice. ⚠ `pub(crate)` for the
/// session, which walks only the operations it has not read yet.
pub(crate) fn newest_clip_edit(operations: &[Operation]) -> Option<String> {
    operations
        .iter()
        .rev()
        .find(|operation| {
            operation
                .edits
                .iter()
                .any(|edit| redraws_a_clip(&edit.target))
        })
        .map(|operation| format!("{}@{}", operation.id, operation.lamport))
}

/// ⛔⛔ **A FINGERPRINT OF WHAT A CLIP'S CONTENT IS DRAWN FROM** — see
/// [`ArrangementClip::source_revision`].
///
/// ⚠ **Read off the content, not off the log.** A take's file is linked by
/// `relink_audio`, which is no operation — a walk of the log would never see
/// the waveform it brings. ⚠ **Exactly what is drawn, and nothing else**: a
/// pattern's length and each note's start, length and pitch, which is all
/// [`outline`] reads, so a velocity or a chance edit re-asks nothing; and a
/// recording's file, as `arrangement_peaks` resolves it. A clip's own fields
/// — where it sits, its gain, its name, its reverse — are not here at all.
///
/// ⚠ Empty for a blank clip and for a source the project does not hold: there
/// is nothing to ask for.
fn source_revision(project: &Project, content: &ClipContent) -> String {
    let mut hash = DefaultHasher::new();
    match content {
        ClipContent::Midi { source_id, .. } => {
            let Some(pattern) = project.midi_source(*source_id) else {
                return String::new();
            };
            pattern.length_ticks.hash(&mut hash);
            for note in pattern.notes.values() {
                (note.start_tick, note.length_ticks, note.pitch).hash(&mut hash);
            }
        }
        ClipContent::Audio { source_id, .. } => {
            let Some(file) = project.audio_source(*source_id) else {
                return String::new();
            };
            file.path.hash(&mut hash);
            file.embedded.hash(&mut hash);
            file.channels.hash(&mut hash);
            file.sample_rate.hash(&mut hash);
            file.frames.hash(&mut hash);
            file.peaks_chunk.hash(&mut hash);
            file.sha256.hash(&mut hash);
        }
        ClipContent::Blank => return String::new(),
    }
    format!("{:016x}", hash.finish())
}

/// ⛔ **Whether an edit at `target` changes a clip, or what one is drawn from.**
///
/// ⚠ **Exhaustive, with no `_` arm**, so a new target does not compile until
/// somebody has said whether the arrangement draws it.
const fn redraws_a_clip(target: &Target) -> bool {
    match target {
        // ⛔ The clip itself, and what it plays: a pattern's notes, length and
        // controller lanes, and a recording's file — what the outline and the
        // waveform are drawn from.
        Target::Clip { .. }
        | Target::ClipField { .. }
        | Target::MidiSource { .. }
        | Target::MidiSourceField { .. }
        | Target::Note { .. }
        | Target::NoteField { .. }
        | Target::CcLane { .. }
        | Target::AudioSource { .. } => true,
        // ⚠ **A whole track is not a clip.** A track removed takes its clips
        // with it only after they have left in the same operation — a bare
        // removal is refused as `ApplyError::TrackNotEmpty` — and those
        // removals are clip edits of their own. Everything else on a
        // track (its header, comp, kit, automation and chain) arrives in the
        // view itself, with every answer.
        Target::Track { .. }
        | Target::TrackField { .. }
        | Target::DrumLane { .. }
        | Target::Automation { .. }
        | Target::DeviceParam { .. }
        | Target::DeviceParams { .. }
        // ⚠ TASK-378: a device's drawn shapes name no clip either.
        | Target::DeviceState { .. }
        // ⚠ TASK-380D: nor do the files a sampler plays.
        | Target::DeviceSamples { .. } => false,
        // ⛔ R2-8 (488.2): the clip groups ARE drawn with every clip
        // (`ArrangementClip::group`): a press, a sweep and Delete take a
        // clip's group from it, so a group or an ungroup is a clip change.
        Target::ProjectField {
            field: ProjectField::ClipGroups,
        } => true,
        // ⚠ The header (tempo, metre, loop, markers, length, master) is in the
        // view too; the rack, the lyric sheets, the shapes, the branches and the
        // battle name clips without changing one.
        Target::ProjectField { .. }
        | Target::Pattern { .. }
        | Target::Lyrics { .. }
        | Target::Kata { .. }
        | Target::Branch { .. }
        | Target::Battle => false,
        // ⛔ TASK-437S: a switch moves clips through clip edits of its own, and
        // the clips an arrangement holds parked are not drawn — but the page's
        // list of arrangements (and a merge's source) reads them, so a write
        // to one is a change to what the arrangement draws.
        Target::Arrangement { .. } => true,
        Target::ArrangementName { .. } => false,
    }
}

/// ⛔ **The clips inside the visible window** — the virtualised read.
///
/// ⚠ Half-open in ticks, and a clip counts if any part of it is inside. A clip
/// that started before the window and is still playing is the case a naive
/// filter drops, and it draws as a hole in the middle of somebody's arrangement.
#[must_use]
pub fn clips(project: &Project, tracks: &[TrackId], from: u64, to: u64) -> Vec<ArrangementClip> {
    let mut found = Vec::new();
    // ⚠ Each source fingerprinted once, however many clips share it: a pattern
    // placed thirty-two times is read once.
    let mut revisions: BTreeMap<String, String> = BTreeMap::new();
    // ⛔ TASK-437S: which group each grouped clip is in, read once.
    let groups: BTreeMap<ClipId, u32> = project
        .clip_groups()
        .iter()
        .enumerate()
        .flat_map(|(at, group)| {
            let at = u32::try_from(at).unwrap_or(u32::MAX);
            group.clips.iter().map(move |clip| (*clip, at))
        })
        .collect();
    for track in tracks {
        for clip in project.clips_between(*track, from, to) {
            let content = content_word(&clip.content);
            let (source, transpose) = match &clip.content {
                wavelyne_project::ClipContent::Audio {
                    source_id,
                    transpose_semis,
                    ..
                } => (source_id.to_string(), *transpose_semis),
                wavelyne_project::ClipContent::Midi {
                    source_id,
                    transpose_semis,
                } => (source_id.to_string(), *transpose_semis),
                // ⚠ An empty `source` is what "nothing yet" looks like on the
                // wire — see `content_word` for why the word is `blank`.
                wavelyne_project::ClipContent::Blank => (String::new(), 0),
            };
            let source_revision = if source.is_empty() {
                String::new()
            } else {
                revisions
                    .entry(source.clone())
                    .or_insert_with(|| source_revision(project, &clip.content))
                    .clone()
            };
            found.push(ArrangementClip {
                id: clip.id.to_string(),
                track_id: clip.track_id.to_string(),
                start_tick: clip.start_tick,
                length_ticks: clip.length_ticks,
                content_offset_ticks: clip.content_offset_ticks,
                name: clip.name.clone(),
                color: clip.color,
                muted: clip.muted,
                gain_db: clip.gain_db,
                loop_enabled: clip.loop_enabled,
                fade_in_ticks: clip.fade_in.length_ticks,
                fade_out_ticks: clip.fade_out.length_ticks,
                content: content.to_owned(),
                source_id: source,
                transpose_semis: transpose,
                placements: clip
                    .content
                    .midi_source()
                    .map_or(1, |id| project.placements_of(id) as u32),
                take_lane: clip.take_lane,
                source_revision,
                group: groups.get(&clip.id).copied(),
            });
        }
    }
    found
}

/// ⛔ **The takes nobody chose, and what they cost** — TASK-060, FR-019.
///
/// ⛔ **Wavelyne never throws one away.** F-13: *"Never prune automatically, by
/// age, by count or by size. Never hide the storage cost."* The honest way to
/// bound this is to tell the producer the number, which is what this carries.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ShadowTakes {
    /// Which track's.
    pub track: String,
    /// The takes the comp does not choose anywhere.
    pub takes: Vec<ShadowTake>,
    /// ⛔ What they cost, in bytes. ⚠ Said, never used to prune.
    #[ts(type = "number")]
    pub bytes: u64,
}

/// One take nobody chose.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ShadowTake {
    /// Which clip it is.
    pub clip: String,
    /// What the producer called it.
    pub name: String,
    /// Which lane it sits on.
    pub lane: u32,
    /// Where it starts, in ticks.
    #[ts(type = "number")]
    pub start_tick: u64,
    /// How long it is.
    #[ts(type = "number")]
    pub length_ticks: u64,
    /// What it costs, in bytes.
    #[ts(type = "number")]
    pub bytes: u64,
}

/// ⛔ **Which takes on a track nobody is hearing** — TASK-060.
///
/// ⚠ **"Not chosen" is decided at the take's OWN start**, by the same
/// `comp_at` the planner reads. A take the comp points at somewhere else is
/// still a shadow where it sits, and § 5 says both must ask one function.
///
/// # Errors
/// Names the track that is not there.
pub fn shadow_takes(project: &Project, track: &str) -> Result<ShadowTakes, EditError> {
    let id = track_id(track)?;
    let held = project
        .track(id)
        .ok_or_else(|| "there is no such track".to_owned())?;

    let mut takes = Vec::new();
    let mut bytes = 0_u64;
    for clip in project.clips_on(id) {
        // ⚠ Only takes on a lane above the first: lane 0 with no comp is what
        // plays, so calling it a shadow would report every ordinary clip in an
        // uncomped session as one.
        // ⚠ Asked once. The comp is the one answer to *which take plays here*
        // — see `takes::comp_at` — and asking it twice in one loop body is two
        // walks of the region list per clip.
        let chosen = wavelyne_project::takes::comp_at(&held.comp, clip.start_tick);
        if clip.take_lane == 0 && chosen.is_none() {
            continue;
        }
        if chosen == Some(clip.take_lane) {
            continue;
        }
        let cost = clip
            .content
            .audio_source()
            .and_then(|source| project.audio_source(source))
            .map_or(0, wavelyne_project::takes::take_bytes);
        bytes = bytes.saturating_add(cost);
        takes.push(ShadowTake {
            clip: clip.id.to_string(),
            name: clip.name.clone(),
            lane: clip.take_lane,
            start_tick: clip.start_tick,
            length_ticks: clip.length_ticks,
            bytes: cost,
        });
    }
    takes.sort_by_key(|take| (take.start_tick, take.lane));

    Ok(ShadowTakes {
        track: id.to_string(),
        takes,
        bytes,
    })
}

/// ⛔ **What a MIDI clip draws** — one outline per pattern, however many clips
/// point at it.
///
/// # Errors
/// When the id is not a pattern id, or names a pattern this project does not
/// have.
pub fn outline(project: &Project, source: &str) -> Result<PatternOutline, EditError> {
    let id = source_id(source)?;
    let pattern = project
        .midi_source(id)
        .ok_or_else(|| "there is no such pattern".to_owned())?;

    let ordered = pattern.notes_in_time_order();
    let truncated = ordered.len() > MAX_OUTLINE_NOTES;
    let notes: Vec<OutlineNote> = ordered
        .iter()
        .take(MAX_OUTLINE_NOTES)
        .map(|note| OutlineNote {
            start_tick: note.start_tick,
            length_ticks: note.length_ticks,
            pitch: note.pitch,
        })
        .collect();

    // ⚠ The range over EVERY note, not only the ones that survived the cap —
    // otherwise a truncated pattern draws its notes at the wrong height.
    let low = ordered.iter().map(|note| note.pitch).min().unwrap_or(60);
    let high = ordered.iter().map(|note| note.pitch).max().unwrap_or(72);

    Ok(PatternOutline {
        source_id: id.to_string(),
        length_ticks: pattern.length_ticks,
        low_pitch: low,
        high_pitch: high,
        notes,
        truncated,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_project::id::AuthorId;
    use wavelyne_project::track::Track;

    const BAR: u64 = 3840;

    fn session() -> (Project, TrackId, ClipId, MidiSourceId) {
        let author = AuthorId::new();
        let mut project = Project::new(author, "Arrangement", 0);
        let track = Track::new(TrackKind::Midi, "Drums");
        let track_id = track.id;
        project.commit(ops::add_track(track), 1).unwrap().unwrap();

        let pattern = wavelyne_project::source::MidiSource::empty("Verse", BAR);
        let source = pattern.id;
        project
            .commit(ops::add_midi_source(pattern), 2)
            .unwrap()
            .unwrap();
        let placed = project
            .commit(ops::place_pattern(track_id, source, 0, BAR, "Verse 1"), 3)
            .unwrap()
            .unwrap();
        let clip = placed
            .edits
            .iter()
            .find_map(|edit| match &edit.after {
                wavelyne_project::Value::Clip(clip) => Some(clip.id),
                _ => None,
            })
            .expect("a clip");
        (project, track_id, clip, source)
    }

    fn run(project: &mut Project, edit: &ArrangementEdit, at: i64) {
        let gesture = gesture(project, edit).expect("the edit becomes a gesture");
        project
            .commit(gesture, at)
            .expect("and the gesture applies")
            .expect("and it changed something");
    }

    /// ⛔⛔ **THE MIXER'S VIEW IS THE PROJECT'S, AND ONE PRESS OF UNDO** — TASK-866
    /// (the owner, 2026-11-14: *"complex & simple view of mixer - everything
    /// (knobs and view meter), or just faders and regular meters"*). Kept by the
    /// project like its snap mode: set, undone, redone, and saved with it.
    #[test]
    fn the_mixer_view_is_a_project_setting_one_undo_press() {
        let mut session = crate::session::Session::new(
            wavelyne_project::id::AuthorId::new(),
            &wavelyne_project::template::Template::factory(),
            0,
            None,
        );
        // ⚠ The factory project opens on the full view, as the mixer always has.
        assert_eq!(session.project().settings().mixer_view, "full");
        let before = session.project().settings().clone();
        let simple = gesture(
            session.project(),
            &ArrangementEdit::SetMixerView {
                view: "simple".to_owned(),
            },
        )
        .expect("a view the mixer has");
        session.commit(simple, 10).expect("it lands");
        assert_eq!(session.project().settings().mixer_view, "simple");
        assert_eq!(
            ProjectSettings {
                mixer_view: before.mixer_view.clone(),
                ..session.project().settings().clone()
            },
            before,
            "⛔ choosing a view moved another setting"
        );
        // One press of undo puts the view back; redo brings it again.
        session.undo(11).expect("one undo");
        assert_eq!(session.project().settings(), &before);
        session.redo(12).expect("one redo");
        assert_eq!(session.project().settings().mixer_view, "simple");
    }

    /// ⛔ **Only a view the mixer has is kept**: a token nothing reads would be saved
    /// into the project for good, and a command can arrive from anywhere.
    /// ⛔⛔ TASK-869: **the master's effects, off and on, is ONE setting and one
    /// undo press** — and it writes no device's own switch and not the knob.
    #[test]
    fn the_masters_effects_are_held_by_one_setting_one_undo_press() {
        let mut session = crate::session::Session::new(
            wavelyne_project::id::AuthorId::new(),
            &wavelyne_project::template::Template::factory(),
            0,
            None,
        );
        assert!(
            !session.project().settings().master_effects_off,
            "a new project plays its master's effects"
        );
        let before = session.project().settings().clone();
        let chain = session.project().master_chain().clone();
        let granular = session.project().master_granular();

        let off = gesture(
            session.project(),
            &ArrangementEdit::SetMasterEffects { on: false },
        )
        .expect("the master's effects can be held off");
        session.commit(off, 10).expect("it lands");
        assert!(session.project().settings().master_effects_off);
        assert_eq!(
            ProjectSettings {
                master_effects_off: false,
                ..session.project().settings().clone()
            },
            before,
            "⛔ holding the effects off moved another setting"
        );
        assert_eq!(
            session.project().master_chain(),
            &chain,
            "⛔ the switch wrote the chain: a device's own switch is its own"
        );
        assert!(
            (session.project().master_granular() - granular).abs() < f32::EPSILON,
            "⛔ the switch wrote the Granular knob"
        );

        session.undo(11).expect("one undo");
        assert_eq!(
            session.project().settings(),
            &before,
            "⛔ one undo press did not bring the effects back"
        );

        // ⚠ And back on is the same door.
        let off = gesture(
            session.project(),
            &ArrangementEdit::SetMasterEffects { on: false },
        )
        .expect("held off");
        session.commit(off, 12).expect("it lands");
        let on = gesture(
            session.project(),
            &ArrangementEdit::SetMasterEffects { on: true },
        )
        .expect("brought back");
        session.commit(on, 13).expect("it lands");
        assert_eq!(session.project().settings(), &before);
    }

    #[test]
    fn a_mixer_view_the_mixer_does_not_have_is_refused() {
        let (project, _, _, _) = session();
        for wrong in ["", "Simple", "FULL", "narrow", "simple ", "full\u{0}"] {
            assert!(
                gesture(
                    &project,
                    &ArrangementEdit::SetMixerView {
                        view: wrong.to_owned(),
                    },
                )
                .is_err(),
                "⛔ {wrong:?} was taken as a mixer view"
            );
        }
        for right in wavelyne_project::project::MIXER_VIEWS {
            assert!(gesture(
                &project,
                &ArrangementEdit::SetMixerView {
                    view: right.to_owned(),
                },
            )
            .is_ok());
        }
    }

    /// ⛔⛔ **CRPA6 — DELETING A CLIP IN THE ARRANGEMENT CLEARS THE PATTERN ROW
    /// THAT PLAYED IT, IN THE SAME UNDO STEP.** ▶ `ops::remove_clips` takes no
    /// project, so the rack went on naming a clip that was gone — and the next
    /// rack gesture on that pattern was refused for it.
    #[test]
    fn deleting_a_clip_clears_the_pattern_row_that_played_it() {
        let (mut project, track, clip, _) = session();
        let mut pattern = wavelyne_project::pattern::Pattern::new("Verse");
        pattern.rows = vec![wavelyne_project::pattern::PatternRow {
            track,
            clip: Some(clip),
            part: None,
            note: None,
        }];
        let pattern_id = pattern.id;
        project
            .commit(ops::add_pattern(pattern), 4)
            .unwrap()
            .unwrap();

        run(
            &mut project,
            &ArrangementEdit::RemoveClips {
                clips: vec![clip.to_string()],
            },
            5,
        );
        assert!(project.clip(clip).is_none());
        assert_eq!(
            project
                .pattern(pattern_id)
                .and_then(|pattern| pattern.rows.first().map(|row| row.clip)),
            Some(None),
            "⛔⛔ the pattern still plays a clip the arrangement deleted"
        );
    }

    /// ⛔⛔ TASK-393A: **the lock goes through the arrangement's one door, the
    /// row says it, and the arrangement's own clip edits are refused with the
    /// model's sentence** — a move, a trim, a delete — until it is unlocked.
    #[test]
    fn a_locked_track_refuses_the_arrangements_clip_edits_and_says_why() {
        let (mut project, track, clip, _) = session();
        run(
            &mut project,
            &ArrangementEdit::SetTrackLocked {
                track: track.to_string(),
                locked: true,
            },
            4,
        );
        let row = view(&project)
            .tracks
            .into_iter()
            .find(|row| row.id == track.to_string())
            .expect("the row is drawn");
        assert!(row.locked, "the row does not say the track is locked");

        for edit in [
            ArrangementEdit::MoveClips {
                moves: vec![ClipLanding {
                    clip: clip.to_string(),
                    track: track.to_string(),
                    start_tick: BAR,
                }],
            },
            ArrangementEdit::TrimClip {
                clip: clip.to_string(),
                start_tick: 0,
                length_ticks: BAR / 2,
                content_offset_ticks: 0,
            },
            ArrangementEdit::RemoveClips {
                clips: vec![clip.to_string()],
            },
        ] {
            let planned = gesture(&project, &edit).expect("the edit plans");
            let refused = project.commit(planned, 5).map(|_| ());
            let said = refused.map_err(|error| error.to_string());
            // ⚠ The model's refusal, said by its catalog key and the track's
            // name, which the page translates (R6, the M4 code review).
            assert_eq!(
                said,
                Err(wavelyne_project::ApplyError::locked(track, "Drums").to_string()),
                "⛔⛔ {edit:?} on a locked track: {said:?}"
            );
        }

        run(
            &mut project,
            &ArrangementEdit::SetTrackLocked {
                track: track.to_string(),
                locked: false,
            },
            6,
        );
        run(
            &mut project,
            &ArrangementEdit::RemoveClips {
                clips: vec![clip.to_string()],
            },
            7,
        );
        assert!(
            project.clip(clip).is_none(),
            "unlocked, the delete did not land"
        );
        // ⚠ And a track that is not there is said, not committed.
        assert!(gesture(
            &project,
            &ArrangementEdit::SetTrackLocked {
                track: TrackId::new().to_string(),
                locked: true,
            }
        )
        .is_err());
    }

    /// ⛔⛔ TASK-393B: **the balance goes through the arrangement's one door,
    /// clamped, the view says it, and a value that is not a number is refused
    /// with a sentence.**
    #[test]
    fn the_audio_midi_balance_is_an_arrangement_edit_the_view_reads_back() {
        let (mut project, _, _, _) = session();
        assert!(view(&project).audio_midi_balance == 0.0);
        run(
            &mut project,
            &ArrangementEdit::SetAudioMidiBalance { balance: -0.75 },
            4,
        );
        assert!((view(&project).audio_midi_balance + 0.75).abs() < f32::EPSILON);
        run(
            &mut project,
            &ArrangementEdit::SetAudioMidiBalance { balance: 3.0 },
            5,
        );
        assert!((view(&project).audio_midi_balance - 1.0).abs() < f32::EPSILON);
        let refused = gesture(
            &project,
            &ArrangementEdit::SetAudioMidiBalance { balance: f32::NAN },
        );
        assert!(
            refused.as_ref().is_err_and(|said| said.contains("number")),
            "a balance that is not a number: {refused:?}"
        );
        // ⚠ The wire shape the tray sends.
        let sent: ArrangementEdit =
            serde_json::from_str(r#"{"do":"setAudioMidiBalance","balance":0.5}"#)
                .expect("the tray's edit parses");
        assert_eq!(sent, ArrangementEdit::SetAudioMidiBalance { balance: 0.5 });
        let locked: ArrangementEdit = serde_json::from_str(
            r#"{"do":"setTrackLocked","track":"11111111-1111-4111-8111-111111111111","locked":true}"#,
        )
        .expect("the chip's edit parses");
        assert!(matches!(
            locked,
            ArrangementEdit::SetTrackLocked { locked: true, .. }
        ));
    }

    // ───────────────────────────────────────────────────────────────────
    // ⛔ The pencil's blank clip — owner instruction, 2026-08-29
    // ───────────────────────────────────────────────────────────────────

    #[test]
    fn drawing_a_blank_span_puts_an_empty_clip_on_an_audio_track() {
        // ⛔ *"Draw in a blank audio clip that i can use to fill with a
        // recording."* The span is the clip; `mixer::punch_span` turns it into
        // the range the recorder may write into.
        let (mut project, _, _, _) = session();
        let track = Track::new(TrackKind::Audio, "Vocal");
        let audio = track.id;
        project.commit(ops::add_track(track), 4).unwrap().unwrap();

        run(
            &mut project,
            &ArrangementEdit::DrawBlankClip {
                track: audio.to_string(),
                start_tick: BAR,
                length_ticks: BAR * 2,
            },
            5,
        );

        let clips = project.clips_on(audio);
        assert_eq!(clips.len(), 1);
        assert!(clips[0].content.is_blank(), "it holds nothing yet");
        assert_eq!(clips[0].start_tick, BAR);
        assert_eq!(clips[0].length_ticks, BAR * 2);
        // ⚠ It does not loop. A span that repeated to fill itself would be a
        // punch range that moved.
        assert!(!clips[0].loop_enabled);
    }

    #[test]
    fn a_blank_span_is_refused_on_a_midi_track_rather_than_drawn() {
        // ⛔ A blank clip is recorded into, and nothing records into a MIDI
        // track. ⚠ Refused with a sentence rather than ignored, because a
        // gesture that silently did nothing would look like a broken pencil.
        let (project, midi, _, _) = session();
        let refusal = gesture(
            &project,
            &ArrangementEdit::DrawBlankClip {
                track: midi.to_string(),
                start_tick: 0,
                length_ticks: BAR,
            },
        )
        .expect_err("a MIDI track is refused");
        assert!(refusal.contains("audio track"), "{refusal}");
        assert!(project
            .clips_on(midi)
            .iter()
            .all(|clip| !clip.content.is_blank()));
    }

    #[test]
    fn a_span_with_no_length_is_refused() {
        // ⚠ A press with no travel is how a producer cancels. It is refused
        // here as well as in the gesture, because a command can arrive from
        // anywhere — the front end is not the only caller.
        let (mut project, _, _, _) = session();
        let track = Track::new(TrackKind::Audio, "Vocal");
        let audio = track.id;
        project.commit(ops::add_track(track), 4).unwrap().unwrap();

        assert!(gesture(
            &project,
            &ArrangementEdit::DrawBlankClip {
                track: audio.to_string(),
                start_tick: BAR,
                length_ticks: 0,
            },
        )
        .is_err());
    }

    #[test]
    fn the_view_carries_what_the_ruler_and_the_headers_need() {
        let (project, track, _, _) = session();
        let view = view(&project);
        assert_eq!(view.tracks.len(), 1);
        assert_eq!(view.tracks[0].id, track.to_string());
        assert_eq!(view.tracks[0].kind, "midi");
        assert_eq!(view.tracks[0].clip_count, 1);
        assert_eq!(view.ppq, 960);
        assert_eq!(view.max_length_minutes, 120);
        assert!(view.max_length_ticks > view.length_ticks);
        assert!(view.length_seconds > 0.0);
    }

    /// ⛔⛔ **TASK-368A — THE VIEW SAYS WHICH CLIPS IT IS ABOUT.** ▶ The page
    /// fetches the clip window when this moves, so a header edit that moved it
    /// would be a clip read the view already answered, and a clip edit that did
    /// not would be a clip drawn as it was. ⚠ The session-level cases — undo,
    /// a peer, a merged drag — are `tests/the_clip_revision_follows_the_clips`.
    #[test]
    fn the_view_carries_a_clip_revision_that_moves_with_what_a_clip_draws() {
        let (mut project, track, clip, source) = session();
        let placed = view(&project).clip_revision;
        assert_eq!(placed, clip_revision(&project));

        // ⚠ A track's header and the ruler's markers arrive in the view itself.
        run(
            &mut project,
            &ArrangementEdit::SetTrackColor {
                track: track.to_string(),
                color: 0x00FF_0000,
            },
            10,
        );
        run(
            &mut project,
            &ArrangementEdit::SetMarkers {
                markers: vec![Marker {
                    tick: BAR,
                    name: "Drop".to_owned(),
                    color: 0x00FF_0055,
                    action: wavelyne_project::project::MarkerAction::None,
                }],
            },
            11,
        );
        assert_eq!(
            view(&project).clip_revision,
            placed,
            "⛔ a track colour and a marker moved the clip revision"
        );

        // ⛔ A clip's name is drawn on it.
        run(
            &mut project,
            &ArrangementEdit::RenameClip {
                clip: clip.to_string(),
                name: "Chorus".to_owned(),
            },
            12,
        );
        let renamed = view(&project).clip_revision;
        assert_ne!(
            renamed, placed,
            "⛔ a renamed clip left the clip revision where it was"
        );

        // ⛔ And a note is what its pattern's outline is drawn from.
        project
            .commit(
                ops::add_notes(source, vec![ops::note(AuthorId::nil(), 0, 240, 60, 100)]),
                13,
            )
            .unwrap()
            .unwrap();
        assert_ne!(
            view(&project).clip_revision,
            renamed,
            "⛔ a note written into the pattern left the clip revision where it was"
        );
    }

    #[test]
    fn the_window_asks_for_what_is_on_screen_and_gets_it() {
        let (project, track, clip, _) = session();
        let visible = clips(&project, &[track], 0, BAR * 4);
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].id, clip.to_string());
        assert_eq!(visible[0].content, "midi");
        assert!(clips(&project, &[track], BAR * 8, BAR * 9).is_empty());
    }

    #[test]
    fn a_blade_across_four_clips_is_one_operation() {
        // ⛔ Granularity is a product decision: one stroke, one undo press.
        let (mut project, track, _, source) = session();
        let mut ids = Vec::new();
        for n in 1..4 {
            let placed = project
                .commit(
                    ops::place_pattern(track, source, BAR * n, BAR, format!("Verse {n}")),
                    10 + n as i64,
                )
                .unwrap()
                .unwrap();
            ids.push(
                placed
                    .edits
                    .iter()
                    .find_map(|edit| match &edit.after {
                        wavelyne_project::Value::Clip(clip) => Some(clip.id.to_string()),
                        _ => None,
                    })
                    .expect("a clip"),
            );
        }
        // The blade falls in the middle of the second clip only.
        let edit = ArrangementEdit::SplitClips {
            clips: ids.clone(),
            at_tick: BAR + BAR / 2,
        };
        let (kind, edits) = gesture(&project, &edit).expect("a cut");
        assert_eq!(kind, OpKind::TrimClip);
        assert_eq!(edits.len(), 2, "one clip cut, two halves");

        // ⚠ And a stroke that misses everything says so rather than committing
        // an operation that changes nothing.
        let miss = ArrangementEdit::SplitClips {
            clips: ids,
            at_tick: BAR * 40,
        };
        assert!(gesture(&project, &miss).is_err());
    }

    #[test]
    fn a_pattern_can_only_be_placed_on_a_midi_track() {
        // ⛔ TASK-049's rule, at the model. The cursor refuses it too, but the
        // model is what makes the refusal true.
        let (mut project, _, _, _) = session();
        let audio = Track::new(TrackKind::Audio, "Vocal");
        let audio_id = audio.id;
        project.commit(ops::add_track(audio), 20).unwrap().unwrap();

        let edit = ArrangementEdit::PlacePattern {
            track: audio_id.to_string(),
            start_tick: 0,
            length_ticks: BAR,
            source: None,
        };
        let refused = gesture(&project, &edit);
        assert!(refused.is_err(), "{refused:?}");
        assert!(refused.unwrap_err().contains("MIDI"));
    }

    #[test]
    fn placing_a_pattern_brings_the_pattern_with_it() {
        let (mut project, track, _, _) = session();
        let before = project.midi_sources().count();
        run(
            &mut project,
            &ArrangementEdit::PlacePattern {
                track: track.to_string(),
                start_tick: BAR * 4,
                length_ticks: BAR * 2,
                source: None,
            },
            21,
        );
        assert_eq!(project.midi_sources().count(), before + 1);
        assert_eq!(project.clips_on(track).len(), 2);
    }

    /// ⛔⛔ **THE TEST THAT MATTERS: A PLACEMENT IS A REFERENCE, NOT A COPY.**
    ///
    /// ▶ Place one pattern twice, edit the notes **once**, and both placements
    /// must have changed — because they are two windows onto one `MidiSource`,
    /// which is the whole of TASK-037A. ⚠ **Anything less passes on a
    /// copy-on-place implementation**, and a copy-on-place implementation looks
    /// identical on screen the day it ships and is impossible to unpick later.
    #[test]
    fn placing_an_existing_pattern_twice_is_one_pattern_in_two_places() {
        let (mut project, track, _, source) = session();
        let sources_before = project.midi_sources().count();

        for (at, when) in [(BAR * 4, 21), (BAR * 8, 22)] {
            run(
                &mut project,
                &ArrangementEdit::PlacePattern {
                    track: track.to_string(),
                    start_tick: at,
                    length_ticks: BAR,
                    source: Some(source.to_string()),
                },
                when,
            );
        }

        // ⛔ **Nothing new was written.** ▶ A copy-on-place implementation adds
        // a `MidiSource` per placement, and this is the cheapest question that
        // tells the two designs apart.
        assert_eq!(
            project.midi_sources().count(),
            sources_before,
            "placing an existing pattern must point at it, never copy it"
        );

        let placements: Vec<_> = project
            .clips_on(track)
            .iter()
            .filter(|clip| clip.start_tick != 0)
            .map(|clip| (clip.id, clip.content.midi_source()))
            .collect();
        assert_eq!(placements.len(), 2, "both placements are on the track");
        for (id, points_at) in &placements {
            assert_eq!(
                *points_at,
                Some(source),
                "placement {id} points at the pattern that was placed"
            );
        }

        // ⚠ The clip is named after the pattern, not *Pattern N* — two
        // placements of *Verse* reading as two different names is what makes
        // reuse invisible on the timeline.
        for clip in project.clips_on(track).iter().filter(|c| c.start_tick != 0) {
            assert_eq!(clip.name, "Verse");
        }

        // ▶ **One edit, to the source.**
        project
            .commit(
                ops::add_notes(source, vec![ops::note(AuthorId::nil(), 0, 240, 60, 100)]),
                23,
            )
            .unwrap()
            .unwrap();

        // ⛔ And it reached **both**, because there is only one of them.
        assert_eq!(
            project
                .midi_source(source)
                .expect("the pattern")
                .notes
                .len(),
            1
        );

        // ⛔⛔ **AND *MAKE UNIQUE* STILL BREAKS THE LINK ON PURPOSE.** ▶ The
        // reference is only worth having if a producer can opt out of it for one
        // placement without touching the other — the second half of the design,
        // and the half a copy-on-place implementation makes meaningless.
        let (first, _) = placements[0];
        let (second, _) = placements[1];
        run(
            &mut project,
            &ArrangementEdit::MakeClipUnique {
                clip: second.to_string(),
            },
            24,
        );

        let forked = project.clip(second).expect("the forked clip");
        assert_ne!(
            forked.content.midi_source(),
            Some(source),
            "*Make unique* must move this placement off the shared pattern"
        );
        assert_eq!(
            project
                .clip(first)
                .expect("the other clip")
                .content
                .midi_source(),
            Some(source),
            "and must leave the other one exactly where it was"
        );
    }

    /// ⚠ **`None` is still the old gesture, unchanged** — the double-click on
    /// empty timeline that makes a brand new empty pattern.
    #[test]
    fn placing_with_no_source_still_makes_a_new_empty_pattern() {
        let (mut project, track, _, source) = session();
        let before = project.midi_sources().count();
        run(
            &mut project,
            &ArrangementEdit::PlacePattern {
                track: track.to_string(),
                start_tick: BAR * 4,
                length_ticks: BAR * 2,
                source: None,
            },
            21,
        );
        assert_eq!(project.midi_sources().count(), before + 1);
        let placed = project
            .clips_on(track)
            .into_iter()
            .find(|clip| clip.start_tick == BAR * 4)
            .expect("the new placement");
        assert_ne!(
            placed.content.midi_source(),
            Some(source),
            "a sourceless placement must not land on some other clip's pattern"
        );
    }

    /// ⛔ **A source that is not there is a sentence, not a dangling clip.**
    #[test]
    fn placing_a_pattern_that_does_not_exist_is_refused() {
        let (project, track, _, _) = session();
        let refused = gesture(
            &project,
            &ArrangementEdit::PlacePattern {
                track: track.to_string(),
                start_tick: 0,
                length_ticks: BAR,
                source: Some(MidiSourceId::new().to_string()),
            },
        );
        assert!(refused.is_err(), "{refused:?}");
        assert!(refused.unwrap_err().contains("no such pattern"));
    }

    /// ⛔ **And the MIDI-track rule still holds with a source in hand.** ▶ The
    /// guard is before the new branch; this is what says so, because a reader
    /// cannot tell the order from the type.
    #[test]
    fn an_existing_pattern_still_cannot_go_on_an_audio_track() {
        let (mut project, _, _, source) = session();
        let audio = Track::new(TrackKind::Audio, "Vocal");
        let audio_id = audio.id;
        project.commit(ops::add_track(audio), 20).unwrap().unwrap();

        let refused = gesture(
            &project,
            &ArrangementEdit::PlacePattern {
                track: audio_id.to_string(),
                start_tick: 0,
                length_ticks: BAR,
                source: Some(source.to_string()),
            },
        );
        assert!(refused.is_err(), "{refused:?}");
        assert!(refused.unwrap_err().contains("MIDI"));
    }

    #[test]
    fn every_clip_edit_reaches_the_clip_through_the_one_door() {
        let (mut project, track, clip, _) = session();
        let text = clip.to_string();

        run(
            &mut project,
            &ArrangementEdit::RenameClip {
                clip: text.clone(),
                name: "Chorus".to_owned(),
            },
            30,
        );
        assert_eq!(project.clip(clip).unwrap().name, "Chorus");

        run(
            &mut project,
            &ArrangementEdit::SetClipGain {
                clip: text.clone(),
                gain_db: -3.0,
            },
            31,
        );
        assert!((project.clip(clip).unwrap().gain_db + 3.0).abs() < f32::EPSILON);

        run(
            &mut project,
            &ArrangementEdit::SetClipFades {
                clip: text.clone(),
                fade_in_ticks: 120,
                fade_out_ticks: 240,
                curve: FadeCurve::EqualPower,
            },
            32,
        );
        assert_eq!(project.clip(clip).unwrap().fade_in.length_ticks, 120);

        run(
            &mut project,
            &ArrangementEdit::MoveClips {
                moves: vec![ClipLanding {
                    clip: text.clone(),
                    track: track.to_string(),
                    start_tick: BAR * 6,
                }],
            },
            33,
        );
        assert_eq!(project.clip(clip).unwrap().start_tick, BAR * 6);

        run(
            &mut project,
            &ArrangementEdit::CopyClips {
                moves: vec![ClipLanding {
                    clip: text.clone(),
                    track: track.to_string(),
                    start_tick: BAR * 8,
                }],
            },
            34,
        );
        assert_eq!(project.clips_on(track).len(), 2);

        run(
            &mut project,
            &ArrangementEdit::MakeClipUnique { clip: text.clone() },
            35,
        );
        assert_eq!(project.midi_sources().count(), 2, "the clip forked");

        run(
            &mut project,
            &ArrangementEdit::RemoveClips { clips: vec![text] },
            36,
        );
        assert!(project.clip(clip).is_none());
    }

    #[test]
    fn the_timeline_edits_reach_the_project_header() {
        let (mut project, _, _, _) = session();

        run(
            &mut project,
            &ArrangementEdit::SetLength { ticks: BAR * 64 },
            40,
        );
        assert_eq!(project.length_ticks(), BAR * 64);

        run(
            &mut project,
            &ArrangementEdit::SetLoop {
                start: BAR,
                end: BAR * 5,
                enabled: true,
            },
            41,
        );
        assert!(project.loop_span().enabled);

        run(
            &mut project,
            &ArrangementEdit::SetMarkers {
                markers: vec![Marker {
                    tick: BAR * 2,
                    name: "Drop".to_owned(),
                    color: 0x00FF_0055,
                    action: wavelyne_project::project::MarkerAction::None,
                }],
            },
            42,
        );
        assert_eq!(project.markers().len(), 1);

        run(
            &mut project,
            &ArrangementEdit::SetSnap {
                mode: "sixteenth".to_owned(),
            },
            43,
        );
        assert_eq!(project.settings().snap, "sixteenth");
        run(
            &mut project,
            &ArrangementEdit::SetMetronome { on: true },
            44,
        );
        assert!(project.settings().metronome);
        // ⚠ And the snap survived the metronome edit, which a settings replace
        // that did not read the existing block would have wiped.
        assert_eq!(project.settings().snap, "sixteenth");

        run(
            &mut project,
            &ArrangementEdit::SetTimeSigMap {
                map: vec![TimeSigMark {
                    tick: 0,
                    numerator: 7,
                    denominator: 8,
                }],
            },
            45,
        );
        assert_eq!(project.time_sig_map()[0].numerator, 7);
    }

    #[test]
    fn an_outline_is_fetched_once_however_many_placements_share_it() {
        let (mut project, track, _, source) = session();
        let author = project.log().author();
        project
            .commit(
                ops::add_notes(
                    source,
                    vec![
                        ops::note(author, 0, 240, 36, 100),
                        ops::note(author, 960, 240, 42, 90),
                    ],
                ),
                50,
            )
            .unwrap()
            .unwrap();
        for n in 1..8 {
            project
                .commit(
                    ops::place_pattern(track, source, BAR * n, BAR, "Verse"),
                    50 + n as i64,
                )
                .unwrap()
                .unwrap();
        }

        let outline = outline(&project, &source.to_string()).expect("an outline");
        assert_eq!(outline.notes.len(), 2);
        assert_eq!(outline.low_pitch, 36);
        assert_eq!(outline.high_pitch, 42);
        assert!(!outline.truncated);

        // ⛔ Eight clips, one pattern — which is what makes a pattern a pattern.
        let drawn = clips(&project, &[track], 0, BAR * 16);
        assert_eq!(drawn.len(), 8);
        for clip in &drawn {
            assert_eq!(clip.source_id, source.to_string());
            assert_eq!(clip.placements, 8);
        }
    }

    #[test]
    fn a_pattern_with_more_notes_than_the_cap_says_so() {
        // ⛔ Untrusted input. A file can declare a million notes and the clip is
        // a centimetre high; the outline is bounded and honest about it.
        let (mut project, _, _, source) = session();
        let author = project.log().author();
        let notes: Vec<_> = (0..(MAX_OUTLINE_NOTES as u64 + 10))
            .map(|n| ops::note(author, n * 4, 4, 60, 100))
            .collect();
        project
            .commit(ops::add_notes(source, notes), 60)
            .unwrap()
            .unwrap();

        let outline = outline(&project, &source.to_string()).expect("an outline");
        assert_eq!(outline.notes.len(), MAX_OUTLINE_NOTES);
        assert!(outline.truncated);
    }

    #[test]
    fn garbage_from_the_webview_is_an_error_and_never_a_nil_id() {
        let (project, _, _, _) = session();
        for edit in [
            ArrangementEdit::RenameClip {
                clip: "not-an-id".to_owned(),
                name: "x".to_owned(),
            },
            ArrangementEdit::SetTrackHeight {
                track: String::new(),
                height: 100,
            },
        ] {
            assert!(gesture(&project, &edit).is_err(), "{edit:?}");
        }
        assert!(outline(&project, "nonsense").is_err());
    }

    #[test]
    fn a_group_reports_its_depth_so_the_header_can_indent_it() {
        let (mut project, track, _, _) = session();
        let group = Track::new(TrackKind::Group, "Bus");
        let group_id = group.id;
        project.commit(ops::add_track(group), 70).unwrap().unwrap();

        run(
            &mut project,
            &ArrangementEdit::SetTrackParent {
                track: track.to_string(),
                parent: Some(group_id.to_string()),
            },
            71,
        );
        let view = view(&project);
        let child = view
            .tracks
            .iter()
            .find(|found| found.id == track.to_string())
            .expect("the child");
        assert_eq!(child.depth, 1);
        assert_eq!(child.parent_id, Some(group_id.to_string()));

        // ⛔ And a fold into itself is refused with a sentence, not a panic.
        let refused = gesture(
            &project,
            &ArrangementEdit::SetTrackParent {
                track: group_id.to_string(),
                parent: Some(group_id.to_string()),
            },
        );
        assert!(refused.is_err());
    }

    /// ⛔⛔ **A FOLD THAT WOULD CLOSE A LOOP THROUGH A SIDECHAIN KEY IS REFUSED
    /// WITH A SENTENCE** — `/code-review`, Phase M2 (A2-3).
    ///
    /// ▶ Only `mixer_set_key_from` asked the engine's order. An 808 keyed from
    /// the group "Drums" and then folded into it committed cleanly — and the
    /// mixer that waits on the group for the 808's key and on the 808 for the
    /// group's sum had no order: `to_graph` failed for the whole session, the
    /// engine kept its last plan, and every export failed.
    #[test]
    fn a_fold_into_a_group_the_track_is_keyed_from_is_refused_and_the_mix_still_builds() {
        let (mut project, _, _, _) = session();
        let group = Track::new(TrackKind::Group, "Drums");
        let drums = group.id;
        let eight = Track::new(TrackKind::Audio, "808");
        let other = Track::new(TrackKind::Audio, "Snare");
        let (eight_id, snare) = (eight.id, other.id);
        for (at, track) in [group, eight, other].into_iter().enumerate() {
            project
                .commit(ops::add_track(track), 80 + i64::try_from(at).unwrap_or(0))
                .unwrap()
                .unwrap();
        }
        let mut keyed = project.track(eight_id).expect("the 808").clone();
        keyed.input.key_from = Some(drums);
        project
            .commit(ops::replace_track(keyed), 90)
            .unwrap()
            .unwrap();

        let fold = |track: TrackId| ArrangementEdit::SetTrackParent {
            track: track.to_string(),
            parent: Some(drums.to_string()),
        };
        let refused = gesture(&project, &fold(eight_id));
        assert!(
            refused.as_ref().is_err_and(|why| why.contains("loop")),
            "⛔ the 808 folded into the group it is keyed from was let through: {refused:?}"
        );
        // ⚠ The negative half: a track nothing loops through still folds.
        run(&mut project, &fold(snare), 91);

        let mut mixer = wavelyne_audio::mixer::Mixer::new();
        crate::mixer::Projection::default().apply(&project, &mut mixer);
        assert!(mixer.orders(), "the mix no longer builds");
    }

    #[test]
    fn the_seed_can_actually_be_re_rolled() {
        // ⛔⛔ **THE SEVENTH INSTANCE, AND THE GATE THAT CLOSES IT.**
        //
        // ▶ `ops::reroll_seed` was written in Phase 3 and **had no caller until
        // 2026-08-30**. Six devices draw every random decision from
        // `rng::stream(project seed ^ their own, domain)` — `Wavelyne Stutter`, `Wavelyne Lo-Fi`,
        // `Wavelyne Granular Player`, `Wavelyne Section Player` among them — so with nothing able to change the
        // seed each of them had exactly one behaviour for the life of a
        // project. ⚠ Every gate that hand-made a `Context` was green over it,
        // because a hand-made context can carry any seed it likes.
        //
        // ⚠ **This one goes through `gesture`**, which is the function the
        // command calls, rather than through `ops::reroll_seed` — the door with
        // a user behind it. That is the lesson `plugins::state` taught the same
        // week.
        let mut project =
            wavelyne_project::Project::new(wavelyne_project::id::AuthorId::new(), "Seeded", 0);
        let was = project.settings().seed;

        let change = gesture(&project, &ArrangementEdit::RerollSeed { seed: 424_242 })
            .expect("a re-roll is a legal gesture");
        project.commit(change, 1).expect("committed");
        assert_eq!(project.settings().seed, 424_242);
        assert_ne!(project.settings().seed, was, "the seed did not move");

        // ⚠ **Undo is not asserted here and that is deliberate.** A re-roll is
        // an ordinary operation in the log, and `session.rs`'s
        // `undo_and_redo_reach_the_project_through_the_seam` already proves the
        // log undoes what it is given — asserting it again here would be a
        // second opinion about the log rather than a fact about the seed.
    }

    /// ⛔⛔ **R2-8 (488.2): A GROUP OR AN UNGROUP MOVES THE CLIP REVISION.** ▶ It changes
    /// what every clip in it draws with ([`ArrangementClip::group`]), and the page reads its
    /// clip window again only when the revision moves: `ProjectField::ClipGroups` fell in the
    /// header's `false`, so after *Group* a press still took one clip, and after *Ungroup* a
    /// press, the erase and mute sweeps and Delete still took the whole old group.
    #[test]
    fn a_group_made_in_one_arrangement_step_moves_the_clip_revision() {
        let (mut project, track, first, source) = session();
        let placed = project
            .commit(ops::place_pattern(track, source, BAR, BAR, "Verse 2"), 4)
            .unwrap()
            .unwrap();
        let second = placed
            .edits
            .iter()
            .find_map(|edit| match &edit.after {
                wavelyne_project::Value::Clip(clip) => Some(clip.id),
                _ => None,
            })
            .expect("a clip");
        let clips = vec![first.to_string(), second.to_string()];
        let before = clip_revision(&project);
        run(
            &mut project,
            &ArrangementEdit::GroupClips {
                clips: clips.clone(),
            },
            5,
        );
        let grouped = clip_revision(&project);
        assert_ne!(
            grouped, before,
            "⛔⛔ a group left the clip revision where it was"
        );
        run(&mut project, &ArrangementEdit::UngroupClips { clips }, 6);
        assert_ne!(
            clip_revision(&project),
            grouped,
            "⛔⛔ an ungroup left the clip revision where it was"
        );
    }

    /// ⛔ **The mute tool's stroke is ONE step** — TASK-437Q: every clip it
    /// crossed muted together, so one undo unmutes them all.
    #[test]
    fn a_mute_stroke_mutes_every_clip_it_crossed_in_one_step() {
        let (mut project, track, first, source) = session();
        let placed = project
            .commit(ops::place_pattern(track, source, BAR, BAR, "Verse 2"), 4)
            .unwrap()
            .unwrap();
        let second = placed
            .edits
            .iter()
            .find_map(|edit| match &edit.after {
                wavelyne_project::Value::Clip(clip) => Some(clip.id),
                _ => None,
            })
            .expect("a clip");
        let before = project.log().len();
        run(
            &mut project,
            &ArrangementEdit::SetClipsMuted {
                clips: vec![first.to_string(), second.to_string()],
                muted: true,
            },
            5,
        );
        assert_eq!(project.log().len(), before + 1, "one stroke, one operation");
        for clip in [first, second] {
            assert!(project.clip(clip).expect("the clip").muted);
        }
        assert!(gesture(
            &project,
            &ArrangementEdit::SetClipsMuted {
                clips: Vec::new(),
                muted: true
            }
        )
        .is_err());
    }
}
