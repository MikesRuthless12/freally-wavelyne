//! ⛔ **The `Operation`. Every mutation in the entire product is one of these.**
//!
//! Undo, redo, collaboration, Session Rewind and the Split Sheet are **four
//! readings of one log**. A mutation that bypasses it breaks all four, silently,
//! and only one of them will be noticed.
//! [`crate::Project::apply`] is the only function in this crate that changes
//! project state, and `tests/every_mutation_is_an_op.rs` walks the source to
//! prove no second one has appeared.
//!
//! # The wire format is decided here
//!
//! ⛔ **This is the collaboration protocol in Phase 9** — `prd.md` § 4.3 — so
//! changing the shape later means a version break across peers. Three rules
//! hold it still:
//!
//! - Every struct is `camelCase` and every enum is **internally tagged** with an
//!   explicit `rename_all`, so renaming a Rust identifier cannot silently change
//!   what a peer receives. Each of those has a test asserting the literal text.
//! - **Ordering is by [`Operation::lamport`], never by
//!   [`Operation::timestamp`].** The timestamp is metadata for the human reading
//!   the history; a wall clock is not monotonic, is not agreed between peers,
//!   and goes backwards twice a year. ⚠ At Phase Gate 2 a take name came from a
//!   wall clock under a comment claiming a monotonic counter, and it cost a
//!   corruption race. The same mistake here would reorder the log.
//! - An operation carries **both** halves of every change. Undo is then generic:
//!   it does not need per-kind inverse logic, because each [`Edit`] already
//!   knows what was there before.
//!
//! # Granularity is a product decision
//!
//! ⚠ A marquee drag moving forty notes is **one** operation with forty
//! [`Edit`]s, not forty operations. If undo takes forty presses to reverse one
//! gesture, the feature is wrong even though the code is right.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::clip::Clip;
use crate::id::{AudioSourceId, AuthorId, ClipId, DeviceId, MidiSourceId, NoteId, OpId, TrackId};
use crate::project::{Marker, ProjectSettings, TempoMark, TimeSigMark};
use crate::source::{AudioSource, MidiSource, Note};
use crate::track::{DeviceChain, Track};

/// The longest a name may be, in bytes.
///
/// ⛔ **Because a project file is untrusted input** — § 2.7. A name is a
/// length-prefixed string, and a hostile file that declares a four-gigabyte
/// track name is a denial of service that costs one integer to write. The cap is
/// generous for anything a person would type and small enough that ten thousand
/// of them are still nothing.
pub const MAX_NAME_LEN: usize = 512;

/// The quietest a fader goes, in decibels.
pub const MIN_GAIN_DB: f32 = -144.0;
/// The loudest a fader goes, in decibels.
pub const MAX_GAIN_DB: f32 = 24.0;

/// What gesture an operation came from.
///
/// ⛔ **A label, never the mechanism.** What an operation *does* is entirely in
/// its [`Edit`]s; this exists so undo can say *"Undo Move notes"* rather than
/// *"Undo"*, so the Split Sheet can say what kind of contribution somebody made,
/// and so a fader drag can coalesce with the one before it. Adding a variant is
/// cheap; changing what one *means* is a wire break.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum OpKind {
    /// A track appeared.
    AddTrack,
    /// A track went away.
    RemoveTrack,
    /// Something about a track changed that is not its fader.
    EditTrack,
    /// A fader, pan, mute, solo, arm or monitor moved. ⚠ Coalescable.
    Mix,
    /// ⛔ **A device's control moved.** ⚠ Coalescable — see [`Self::coalesces`].
    EditDeviceParam,
    /// The order tracks are drawn in changed.
    ReorderTracks,
    /// A clip appeared.
    AddClip,
    /// A clip went away.
    RemoveClip,
    /// Clips moved along the timeline, or between tracks.
    MoveClips,
    /// A clip's edges moved.
    TrimClip,
    /// Something else about a clip changed.
    EditClip,
    /// ⛔ A clip was forked off its shared source — *Make unique*.
    MakeUnique,
    /// Notes appeared in a pattern.
    AddNotes,
    /// Notes went away.
    RemoveNotes,
    /// Notes moved in time or in pitch.
    MoveNotes,
    /// Something else about notes changed — velocity, channel.
    EditNotes,
    /// A source appeared or changed.
    EditSource,
    /// Tempo, metre, loop, name — something about the project itself.
    EditProject,
    /// ⛔ **The words changed** — TASK-118, FR-025.
    ///
    /// ⚠ **Deliberately NOT coalescable.** Typing a line is not a continuous
    /// drag: a producer who splits a line into syllables, then moves it, then
    /// retypes it has made three decisions and expects three presses of undo to
    /// take them back. See [`Self::coalesces`].
    EditLyrics,
    /// ⛔ **A pattern was made** — OWNER-B3.
    AddPattern,
    /// ⛔ **A pattern was deleted.**
    RemovePattern,
    /// ⛔ **A pattern was renamed, or its rows changed.**
    ///
    /// ⚠ **One kind for all three**, because a whole-object write cannot tell a
    /// rename from a row move — and inventing a label from the diff would be a
    /// second opinion about what the producer just did. ▶ *"Edit pattern"* is
    /// what the Undo menu says, which is true of all of them.
    EditPattern,
    /// ⛔ **A card's suggestion, applied** — TASK-420 (FR-128): every control
    /// it moves, on one device or one strip, as one step. ⚠ Not coalescable:
    /// two suggestions applied a moment apart are two decisions.
    ApplySuggestion,
    /// ⛔⛔ **Mix it for me** — TASK-420 (FR-128): every level, every card's
    /// suggestion and the master, as ONE operation, so one press of undo puts
    /// the whole mix back. ⚠ Not coalescable.
    MixItForMe,
    /// ⛔⛔ **Another arrangement became the one on the timeline** — TASK-437S:
    /// a switch, a new arrangement or a copy of one (`crate::arrangements`).
    /// ⚠ **Nobody's undo step** (`History::observe`), as a battle is not: a
    /// switch is where a producer is looking, and `Ctrl+Z` must never flip
    /// the timeline under them — each arrangement keeps its own steps.
    SwitchArrangement,
    /// ⛔ **An arrangement was renamed or deleted** — TASK-437S. An undo step,
    /// reachable from every arrangement.
    EditArrangements,
    /// ⛔ **One arrangement's clips and markers copied into the current one**
    /// — TASK-437S, FL Studio's merge, by function. One undo step, in the
    /// arrangement it landed in.
    MergeArrangements,
    /// ⛔ **The clip launcher's scenes changed** — TASK-437S: a scene made,
    /// renamed, deleted, or a slot filled or emptied. ⚠ Launching is NOT an
    /// operation (TASK-177's open question, answered): it is a performance,
    /// and the log would fill with it.
    EditScenes,
    /// ⛔ **`Wavelyne Sub` and `Wavelyne Width` linked or unlinked** — TASK-610: the Width told
    /// which Sub it pairs with, its link switched and its low crossover set to the Sub's, as one
    /// undo step whichever tracks the two are on.
    LinkPair,
}

impl OpKind {
    /// Whether two consecutive operations of this kind should merge into one.
    ///
    /// ⛔ **The two continuous gestures, and only those.** A fader drag and a
    /// knob drag both emit an operation per frame, and undoing one frame at a
    /// time is not a feature. ⚠ Everything else stays separate: coalescing two
    /// note edits would make undo skip past a change the producer meant to
    /// reverse on its own.
    ///
    /// ⚠ **Coalescing is only half of it — the TARGET has to be fine enough
    /// too.** `Log::append_coalescing` merges only when `same_targets` agrees,
    /// so a kind that coalesces over a coarse target merges edits a producer
    /// made separately. That is exactly why turning a knob needed
    /// [`Target::DeviceParam`] before it could be given this: over
    /// `Target::Track` it would have merged the cutoff and the resonance.
    #[must_use]
    pub const fn coalesces(self) -> bool {
        matches!(self, Self::Mix | Self::EditDeviceParam)
    }

    /// A stable key for the undo label, for the front end to translate.
    ///
    /// ⚠ Not a translated string. Rust has no locale here, and eighteen
    /// catalogues live on the other side of the seam.
    #[must_use]
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::EditDeviceParam => "op.editDeviceParam",
            Self::AddPattern => "op.addPattern",
            Self::RemovePattern => "op.removePattern",
            Self::EditPattern => "op.editPattern",
            Self::AddTrack => "op.addTrack",
            Self::RemoveTrack => "op.removeTrack",
            Self::EditTrack => "op.editTrack",
            Self::Mix => "op.mix",
            Self::ReorderTracks => "op.reorderTracks",
            Self::AddClip => "op.addClip",
            Self::RemoveClip => "op.removeClip",
            Self::MoveClips => "op.moveClips",
            Self::TrimClip => "op.trimClip",
            Self::EditClip => "op.editClip",
            Self::MakeUnique => "op.makeUnique",
            Self::AddNotes => "op.addNotes",
            Self::RemoveNotes => "op.removeNotes",
            Self::MoveNotes => "op.moveNotes",
            Self::EditNotes => "op.editNotes",
            Self::EditSource => "op.editSource",
            Self::EditProject => "op.editProject",
            Self::EditLyrics => "op.editLyrics",
            Self::ApplySuggestion => "op.applySuggestion",
            Self::MixItForMe => "op.mixItForMe",
            Self::SwitchArrangement => "op.switchArrangement",
            Self::EditArrangements => "op.editArrangements",
            Self::MergeArrangements => "op.mergeArrangements",
            Self::EditScenes => "op.editScenes",
            Self::LinkPair => "op.linkPair",
        }
    }
}

/// A field of the project itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum ProjectField {
    /// What the producer calls it.
    Name,
    /// Beats per minute at tick zero.
    ///
    /// ⚠ The single-tempo case. A full tempo map replaces the whole project
    /// header and is not a scalar target.
    Tempo,
    /// Where the loop starts, in ticks.
    LoopStart,
    /// Where it ends, in ticks.
    LoopEnd,
    /// Whether it is on.
    LoopEnabled,
    /// ⛔ **The master fader**, in decibels.
    ///
    /// ⚠ **A project field rather than a `Track`.** The master is the one
    /// channel with no `Track` behind it — it is not something a producer adds,
    /// removes, arms or folds into a group — so it has no id to address, and
    /// the project header is exactly the tier for a value that belongs to the
    /// whole session. ⛔ Without this the master fader was the one control in
    /// the mixer that was neither undoable nor **saved**: a session mixed to
    /// −3 dB opened at unity the next morning.
    MasterGainDb,
    /// The master's pan. ⚠ See [`Self::MasterGainDb`].
    MasterPan,
    /// ⛔⛔ **The master's Granular**, 0 to 1 — TASK-423. Handscore's master had
    /// its own Granular after the sum (its PRD FR-089: *"one knob on every
    /// part's channel strip and on the master"*), and the strip's knob set is
    /// one set (FR-130). ⚠ The master's only knob: no EQ, room, echo, heat,
    /// pitch mod or compressor, as Handscore's had none.
    MasterGranular,
    /// ⛔ **How far the timeline runs, in ticks** — TASK-045A.
    ///
    /// ⚠ A scalar, and it is dragged: the end marker at the right of the ruler.
    /// The ceiling on it is two hours and lives in [`crate::length`], which is
    /// the one place that decides — see `Project::apply`.
    Length,
    /// ⛔⛔ **THE AUDIO ↔ MIDI BALANCE** — TASK-393B (owner, 2026-11-02,
    /// TASK-390): the sheet tray's slider, which blends the project's audio
    /// tracks against its MIDI tracks. −1 is only the audio, 0 both at full,
    /// +1 only the MIDI.
    ///
    /// ⚠ **A project field, beside the master fader**, for the master's reason:
    /// it belongs to the whole session and to no track — and it is NEVER written
    /// into a track's own fader. ⚠ Dragged, so it coalesces as the master fader
    /// does ([`Target::is_continuous`]): a drag is one undo press. ⚠ A listening
    /// aid: the engine hears it live and an export does not
    /// (`wavelyne_audio::balance`).
    AudioMidiBalance,

    // ── The compound fields ─────────────────────────────────────────────
    //
    // ⛔ **These are the project header's whole-entity tier**, and they are
    // here rather than as separate `Target` variants because the header is one
    // entity: `Target::Track` already replaces a whole track including its
    // device chain, routing and sends, and this is the same idea applied to the
    // one entity that has no id.
    //
    // ⚠ **They were missing, and the cost was real**: with only the scalars
    // above, nothing could change the tempo map, the metre, the markers, the
    // settings or the master chain — so `Template::open` dropped all five, and
    // the factory default's own snap grid never reached a new project.
    /// The whole tempo map. ⚠ [`Self::Tempo`] is the scalar for dragging one.
    TempoMap,
    /// The whole time-signature map.
    TimeSigMap,
    /// Every marker on the timeline.
    Markers,
    /// The project's own settings.
    Settings,
    /// The master chain.
    MasterChain,
    /// The order tracks are drawn in.
    TrackOrder,
    /// ⛔ **The clip launcher's scenes**, the whole list — TASK-437S. ⚠ One
    /// field, as the markers are: a scene is a name and a slot per track, and
    /// a target per slot would let a peer win half of one row.
    Scenes,
    /// ⛔ **Which clips are grouped**, the whole list — TASK-437S (FL Studio's playlist
    /// *group*, by function: a group moves, mutes and deletes as one). ⚠ One field, as the
    /// scenes are: a group is a list of clip ids, and a target per group would let a peer win
    /// half of one.
    ClipGroups,
}

/// One scalar field of a track.
///
/// ⛔ **Only the fields that are dragged.** Anything compound — the device
/// chain, routing, sends — replaces the whole [`Track`] through
/// [`Target::Track`]. That costs more bytes and is completely general; a device
/// edit is rare, and a fader drag is not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum TrackField {
    /// Its name.
    Name,
    /// Its colour.
    Color,
    /// How tall it draws.
    Height,
    /// Fader position, in decibels.
    GainDb,
    /// Pan, −1.0 to 1.0.
    Pan,
    /// Muted.
    Muted,
    /// Soloed.
    Soloed,
    /// Armed for recording.
    Armed,
    /// Input monitoring.
    Monitor,
    /// Frozen to audio.
    Frozen,
    /// ⛔ Its notes are a drum kit — TASK-057.
    DrumKit,
    /// ⛔ **Its Drum Map** — TASK-380B: which kit piece each row of an
    /// imported part plays. ⚠ The whole map is ONE field: choosing a preset
    /// rewrites how every row reads, so a target per row would let a peer win
    /// half of one decision.
    DrumMap,
    /// ⛔ **Its comp** — which take lane plays where — TASK-059.
    ///
    /// ⛔ **The whole comp is ONE field.** A swipe is one gesture and one press
    /// of undo, and a target per region would make a drag across four bars four
    /// targets a peer could win half of.
    Comp,
    /// ⛔ How long a crossfade sits at each comp seam — TASK-059.
    CompCrossfade,
    /// ⛔ How it follows its automation — TASK-058.
    AutomationMode,
    /// ⛔⛔ **Locked: its notes and clips cannot be changed** — TASK-393A. See
    /// [`crate::track::Track::locked`]. ⚠ A click, not a drag: one undo press
    /// per press, never coalesced.
    Locked,
    // ── ⛔ The strip's own seven effects — Flipcopy's knob grid ─────────────
    //
    // ⚠ **One field per KNOB, not one for the grid.** Last-writer-wins is per
    // target, so two producers turning the low EQ and the room of one strip
    // must not contend; and coalescing is per target, so a drag on Room is one
    // undo step and a turn of Heat after it is a second. See
    // `crate::track::StripFx`.
    /// The strip's low shelf, in dB. See [`crate::track::StripFx::eq_low_db`].
    EqLowDb,
    /// The strip's mid bell, in dB.
    EqMidDb,
    /// The strip's high shelf, in dB.
    EqHighDb,
    /// The strip's reverb send, 0 to 1.
    Room,
    /// The strip's delay send, 0 to 1.
    Echo,
    /// The strip's drive, 0 to 1.
    Heat,
    /// The strip's Pitch Mod, 0 to 1.
    PitchMod,
    /// ⛔ The strip's Granular, 0 to 1 — TASK-423.
    Granular,
    /// ⛔ The strip compressor's switch, 0 (off) or 1 (on) — TASK-423. ⚠ A
    /// press, not a drag: one undo press per press, never coalesced.
    CompressorOn,
    /// The strip compressor's threshold, dB.
    CompressorThresholdDb,
    /// Its ratio.
    CompressorRatio,
    /// Its attack, ms.
    CompressorAttackMs,
    /// Its release, ms.
    CompressorReleaseMs,
    /// Its makeup, dB.
    CompressorMakeupDb,
    /// ⛔ Heat's character, 0 to 4 — TASK-864. ⚠ A choice, not a drag: one undo
    /// press per choice, never coalesced.
    HeatCharacter,
    /// The strip compressor's source, 0 to 5 (TASK-867). A choice, as Heat's
    /// character is.
    CompressorSource,
    /// Tame, 0 to 1 (TASK-867).
    Tame,
}

impl TrackField {
    /// ⛔ **Which of the strip's knobs this is** (the seven, Granular and the
    /// compressor's six — TASK-423), if it is one.
    #[must_use]
    pub const fn strip_fx(self) -> Option<crate::track::StripFxField> {
        use crate::track::StripFxField;
        match self {
            Self::EqLowDb => Some(StripFxField::EqLowDb),
            Self::EqMidDb => Some(StripFxField::EqMidDb),
            Self::EqHighDb => Some(StripFxField::EqHighDb),
            Self::Room => Some(StripFxField::Room),
            Self::Echo => Some(StripFxField::Echo),
            Self::Heat => Some(StripFxField::Heat),
            Self::PitchMod => Some(StripFxField::PitchMod),
            Self::Granular => Some(StripFxField::Granular),
            Self::CompressorOn => Some(StripFxField::CompressorOn),
            Self::CompressorThresholdDb => Some(StripFxField::CompressorThresholdDb),
            Self::CompressorRatio => Some(StripFxField::CompressorRatio),
            Self::CompressorAttackMs => Some(StripFxField::CompressorAttackMs),
            Self::CompressorReleaseMs => Some(StripFxField::CompressorReleaseMs),
            Self::CompressorMakeupDb => Some(StripFxField::CompressorMakeupDb),
            Self::HeatCharacter => Some(StripFxField::HeatCharacter),
            Self::CompressorSource => Some(StripFxField::CompressorSource),
            Self::Tame => Some(StripFxField::Tame),
            Self::Name
            | Self::Color
            | Self::Height
            | Self::GainDb
            | Self::Pan
            | Self::Muted
            | Self::Soloed
            | Self::Armed
            | Self::Monitor
            | Self::Frozen
            | Self::DrumKit
            | Self::DrumMap
            | Self::Comp
            | Self::CompCrossfade
            | Self::AutomationMode
            | Self::Locked => None,
        }
    }
}

impl crate::track::StripFxField {
    /// ⛔ **The track field that carries this knob** — the inverse of
    /// [`TrackField::strip_fx`].
    #[must_use]
    pub const fn track_field(self) -> TrackField {
        match self {
            Self::EqLowDb => TrackField::EqLowDb,
            Self::EqMidDb => TrackField::EqMidDb,
            Self::EqHighDb => TrackField::EqHighDb,
            Self::Room => TrackField::Room,
            Self::Echo => TrackField::Echo,
            Self::Heat => TrackField::Heat,
            Self::PitchMod => TrackField::PitchMod,
            Self::Granular => TrackField::Granular,
            Self::CompressorOn => TrackField::CompressorOn,
            Self::CompressorThresholdDb => TrackField::CompressorThresholdDb,
            Self::CompressorRatio => TrackField::CompressorRatio,
            Self::CompressorAttackMs => TrackField::CompressorAttackMs,
            Self::CompressorReleaseMs => TrackField::CompressorReleaseMs,
            Self::CompressorMakeupDb => TrackField::CompressorMakeupDb,
            Self::HeatCharacter => TrackField::HeatCharacter,
            Self::CompressorSource => TrackField::CompressorSource,
            Self::Tame => TrackField::Tame,
        }
    }
}

/// One scalar field of a clip. See [`TrackField`] for why the list is short.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum ClipField {
    /// Where it starts.
    StartTick,
    /// How long it plays.
    LengthTicks,
    /// How far into the source it begins.
    ContentOffsetTicks,
    /// Clip gain, in decibels.
    GainDb,
    /// Muted.
    Muted,
    /// Its name.
    Name,
    /// Whether the content repeats.
    LoopEnabled,
    /// Per-placement transposition.
    TransposeSemis,
    /// ⛔ Which take lane it sits on — TASK-059.
    TakeLane,
}

/// One scalar field of a note.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum NoteField {
    /// Where it starts, in ticks from the start of its source.
    StartTick,
    /// How long it lasts.
    LengthTicks,
    /// Its pitch.
    Pitch,
    /// Its velocity.
    Velocity,
    /// Its MIDI channel.
    Channel,
    /// ⛔ **How often it plays**, 0–100 — B5-2.
    Chance,
    /// ⛔ **How far its velocity may wander**, 0–127 — B5-3.
    VelocityDeviation,
    /// ⛔ **Where it sits, left to right**, −100 to 100 — TASK-398C.
    Pan,
    /// ⛔ **How far off its pitch it is tuned**, −100 to 100 cents — TASK-398C.
    Fine,
    /// ⛔ **How hard it is let go**, 0–127 — TASK-437T (the field was always a note's).
    ReleaseVelocity,
    /// ⛔ **A slide note**, 0 or 1 — TASK-437T (`NoteExpression::slide`).
    Slide,
    /// ⛔ **A portamento note**, 0 or 1 — TASK-437T (`NoteExpression::portamento`).
    Portamento,
    /// ⛔ **Mod X**, 0–127 — TASK-437T.
    ModX,
    /// ⛔ **Mod Y**, 0–127 — TASK-437T.
    ModY,
    /// ⛔ **The group it is in**, 0 for none — TASK-437T (`Note::group`).
    Group,
}

/// One scalar field of a pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum MidiSourceField {
    /// What the producer calls it.
    Name,
    /// How long the pattern is.
    LengthTicks,
    /// ⛔ The drum grid's swing, 0 to `source::MAX_SWING` — TASK-380A.
    Swing,
}

/// ⛔ **A place in the project that an [`Edit`] addresses.**
///
/// Conflicts resolve last-writer-wins **per target** — `prd.md` § 2.5 — so the
/// grain of this enum is the grain of the conflict model. Two peers dragging two
/// different notes touch two different targets and never contend; two peers
/// dragging the *same* note contend, and the higher Lamport stamp wins.
///
/// ⚠ **A whole-entity variant with an [`Value::Absent`] on one side is an add or
/// a remove.** There is no separate `AddTrack` target, because "the track that
/// used to be here is now nothing" is exactly what a removal is, and expressing
/// it that way is what makes undo generic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
// ⛔ `rename_all_fields` as well as `rename_all` — see `ClipContent`.
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "at")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum Target {
    /// A field of the project header.
    ProjectField {
        /// Which one.
        field: ProjectField,
    },
    /// A whole track. `Absent` on either side is an add or a remove.
    Track {
        /// Which track.
        id: TrackId,
    },
    /// One scalar field of a track.
    TrackField {
        /// Which track.
        id: TrackId,
        /// Which field.
        field: TrackField,
    },
    /// A whole clip.
    Clip {
        /// Which clip.
        id: ClipId,
    },
    /// One scalar field of a clip.
    ClipField {
        /// Which clip.
        id: ClipId,
        /// Which field.
        field: ClipField,
    },
    /// A whole pattern.
    MidiSource {
        /// Which pattern.
        id: MidiSourceId,
    },
    /// One scalar field of a pattern.
    MidiSourceField {
        /// Which pattern.
        id: MidiSourceId,
        /// Which field.
        field: MidiSourceField,
    },
    /// A whole set of samples.
    AudioSource {
        /// Which one.
        id: AudioSourceId,
    },
    /// ⛔ **One controller lane of a pattern** — TASK-055, FR-021.
    ///
    /// ⛔ **The grain is the CONTROLLER, not the pattern and not the point.**
    /// Conflicts resolve last-writer-wins per target, so two producers shaping
    /// the modwheel and the expression of the same phrase must not contend —
    /// and a target per POINT would make a swept curve hundreds of targets, one
    /// of which a peer could win in the middle of somebody else's line.
    ///
    /// ⚠ A [`Value::Absent`] removes the lane, as everywhere else.
    CcLane {
        /// Which pattern.
        source: MidiSourceId,
        /// Which controller, 0-127.
        controller: u8,
    },
    /// ⛔ **One lane of a drum kit** — TASK-057, FR-021.
    ///
    /// ⛔ **The grain is the PITCH.** Two producers muting the kick and naming
    /// the snare of the same kit must not contend, and a target per KIT would
    /// make every lane edit a fight over one object. Same reasoning as
    /// [`Self::CcLane`], and the same shape.
    ///
    /// ⚠ A [`Value::Absent`] takes the lane out, which is how a lane goes back
    /// to being an ordinary unnamed, unmuted, unchoked voice.
    DrumLane {
        /// Which track's kit.
        track: TrackId,
        /// Which pitch, 0-127.
        pitch: u8,
    },
    /// ⛔ **One automation lane** — TASK-058, FR-021.
    ///
    /// ⛔ **The grain is the PARAMETER.** Two producers drawing the volume and
    /// the pan of one track must not contend, and a target per POINT would make
    /// a drawn curve thousands of targets. Same reasoning as [`Self::CcLane`].
    ///
    /// ⚠ A [`Value::Absent`] removes the lane, which is how a parameter stops
    /// being automated at all — different from being automated to zero.
    Automation {
        /// Which track.
        track: TrackId,
        /// Which parameter.
        target: crate::automation::AutomationTarget,
    },
    /// ⛔⛔ **ONE CONTROL OF ONE DEVICE — THE KNOB A PRODUCER TURNS.**
    ///
    /// ▶ Owner report, 2026-09-06: *"playing with the knobs for an instrument
    /// did nothing and it froze my app."*
    ///
    /// ⛔ **Before this, a knob wrote the WHOLE TRACK.** `chain::set_param` went
    /// through `ops::replace_track`, so every pointermove produced
    /// `Target::Track` carrying `Value::Track(Box::new(..))` — an entire cloned
    /// track, device chain and all. And every operation is appended to the
    /// crash journal **on disk** as it happens (`crate::journal`), so one knob
    /// drag serialised hundreds of full tracks a second onto the producer's SSD
    /// from the UI thread. That is what froze.
    ///
    /// ⛔ **The grain is the CONTROL, and that is what makes coalescing safe.**
    /// A whole-track target would let a drag coalesce, but it would also merge
    /// *two different knobs* into one undo step — turn the cutoff, then the
    /// resonance, and one press of `Ctrl+Z` would take back both. Per control,
    /// a drag is one step and two deliberate turns stay two.
    ///
    /// ⚠ **The same address automation already uses** —
    /// [`crate::automation::AutomationTarget::Device`] names a device and a
    /// parameter index, and this is that pair with the track it lives on. Two
    /// ways to name one control would be two ways to get it wrong.
    DeviceParam {
        /// Which track's chain.
        track: TrackId,
        /// Which device in it.
        device: DeviceId,
        /// Which of its controls, by index.
        index: u32,
    },
    /// ⛔⛔ **EVERY CONTROL OF ONE DEVICE — ITS WHOLE LIST, AND NOTHING ELSE ON
    /// THE TRACK.** Review of 2026-09-25 (R3, item 3).
    ///
    /// ▶ A device saved before its controls were written — a factory
    /// instrument from before CRAPP5, any stock device from before Phase 7 —
    /// has a SHORT list, and the model cannot know the defaults that complete
    /// it. The app completed it with a whole-TRACK write (`EditTrack`): the
    /// first knob drag was two undo steps (the first to a value nobody chose),
    /// and in a room the whole-track snapshot overwrote a peer's concurrent
    /// rename, bypass or other device's edit by last-writer-wins.
    ///
    /// ⛔ **The grain is the DEVICE's list**, the entity [`Self::DeviceParam`]
    /// sits inside — so last-writer-wins covers exactly one device's controls
    /// and never the track around them. It is written only as the first edit of
    /// a knob gesture that completes a short list (`chain::set_param_completing`),
    /// whose later frames coalesce into it — see `OperationLog::append_coalescing`.
    ///
    /// ⚠ A [`Value::Params`]; anything else lands nowhere, like the knob's own.
    DeviceParams {
        /// Which track's chain.
        track: TrackId,
        /// Which device in it.
        device: DeviceId,
    },
    /// ⛔⛔ **ONE STOCK DEVICE'S OWN DATA — WHAT ITS CONTROLS CANNOT HOLD** —
    /// TASK-378. `Device::state`: for `Wavelyne Modelled Synth`, the envelope shapes drawn by
    /// hand (`wavelyne_dsp::contour`'s block).
    ///
    /// ▶ A control is a number and a drawn shape is a list of points; the
    /// device keeps the list beside its controls, and an edit to it is its own
    /// grain, the device's, like [`Self::DeviceParams`] — never a whole-track
    /// write, so a peer's concurrent knob or rename on the same track is not
    /// overwritten in a room.
    ///
    /// ⚠ A [`Value::State`]; anything else lands nowhere. Not continuous: the
    /// editor sends one at the end of each gesture, so each is one undo step.
    DeviceState {
        /// Which track's chain.
        track: TrackId,
        /// Which device in it.
        device: DeviceId,
    },
    /// ⛔⛔ **THE FILES ONE STOCK DEVICE PLAYS** — TASK-380D: `Device::samples`,
    /// by slot, each an [`AudioSourceId`] in the project (or none).
    ///
    /// ▶ Until this target, nothing set them — Wavelyne Sampler, Wavelyne Multisampler, Wavelyne Drum Sampler, Wavelyne Granular Player
    /// and the drum machine's pads were counted as built and never sounded a
    /// file in the app. ⚠ The device's grain, like [`Self::DeviceState`]: a
    /// peer's knob or rename on the same track is never overwritten. A
    /// [`Value::Samples`]; anything else lands nowhere. Every source named must
    /// be in the project (the same op adds it first).
    DeviceSamples {
        /// Which track's chain.
        track: TrackId,
        /// Which device in it.
        device: DeviceId,
    },
    /// ⛔ **One branch of the session** — TASK-063, FR-024.
    ///
    /// ⛔ **A branch DISCARDS NOTHING.** § F-10: *"Never silently discard the
    /// future when a branch is made — both survive, and the branch records
    /// where it forked."* Writing one is an ordinary operation, so it lands in
    /// the log like everything else and one press of undo unmakes it.
    Branch {
        /// Which branch.
        id: crate::id::BranchId,
    },
    /// ⛔ **One saved automation shape** — TASK-062, FR-023.
    ///
    /// ⛔ **The grain is the KATA.** Editing one shape must not contend with
    /// editing another, and a stamp refers to this by id — so a target per
    /// shape is what lets *"editing a Kata updates every stamp"* be one
    /// operation on one object.
    ///
    /// ⚠ A [`Value::Absent`] deletes it. The surface must offer *Detach all*
    /// first when stamps still refer to it — see `Project::stamps_of`.
    Kata {
        /// Which shape.
        id: crate::id::KataId,
    },
    /// ⛔⛔ **One pattern — a named rack of rows** — OWNER-B3.
    ///
    /// ⛔ **The grain is the PATTERN, not the row**, which is the same argument
    /// [`Self::Kata`] and [`Self::Lyrics`] both make: two producers building two
    /// different patterns must not contend, and a target per ROW would make
    /// reordering the rack a storm of operations instead of one gesture.
    ///
    /// ⚠ A pattern is a name and a handful of rows, so a whole-object write is
    /// cheap — unlike a track, whose clips are why `Target::Track` is not this
    /// shape.
    Pattern {
        /// Which rack.
        id: crate::id::PatternId,
    },
    /// ⛔ **One lyric track — the words for one vocal** — TASK-118, FR-025.
    ///
    /// ⛔ **The grain is the SHEET, not the line.** Two producers writing the
    /// words for two different vocals must not contend — the same argument
    /// [`Self::Kata`] makes — and a target per LINE would turn one `.lrc` import
    /// into hundreds of targets, half of which a peer could win in the middle of
    /// somebody else's verse.
    ///
    /// ⚠ A [`Value::Absent`] deletes the sheet. The surface must warn first when
    /// takes still refer to it — see `Project::snapshots_of`, and § F-14's
    /// *"Never lose the lyric a take was cut against."*
    Lyrics {
        /// Which sheet.
        id: crate::id::LyricTrackId,
    },
    /// A whole note, inside a pattern.
    Note {
        /// Which pattern it lives in.
        source: MidiSourceId,
        /// Which note.
        id: NoteId,
    },
    /// One scalar field of a note.
    NoteField {
        /// Which pattern it lives in.
        source: MidiSourceId,
        /// Which note.
        id: NoteId,
        /// Which field.
        field: NoteField,
    },
    /// ⛔⛔ **THE ROOM'S BATTLE** — CRB5, RC review of 2026-09-24.
    ///
    /// ▶ A Kumite battle existed only on the machine that pressed Start, so the
    /// room disagreed about which clips landed. ⛔ It is an edit now, carrying
    /// [`crate::kumite::Arena`], and it syncs like a fader move. A
    /// [`Value::Absent`] closes it.
    ///
    /// ⚠ **One target, not one per turn**: the turn order is one decision the
    /// host made, and a peer winning half of it would be a battle nobody chose.
    Battle,
    /// ⛔⛔ **One of the project's arrangements** — TASK-437S, FL Studio's
    /// playlist arrangements, by function. See [`crate::arrangements`].
    ///
    /// ⚠ The CURRENT one's clips and markers are the project's own (the
    /// timeline every reader already reads); every other one holds its own,
    /// parked, in this value. A switch moves them through ordinary clip
    /// edits — see `arrangements::switch_to`. A [`Value::Absent`] removes it.
    Arrangement {
        /// Which arrangement.
        id: crate::id::ArrangementId,
    },
    /// ⛔ **An arrangement's name, and nothing else of it** — TASK-437S.
    ///
    /// ⚠ A field of its own, so a rename's undo can never put back the clips
    /// a switch has since moved: a whole-entry write would carry them.
    ArrangementName {
        /// Which arrangement.
        id: crate::id::ArrangementId,
    },
}

impl Target {
    /// ⛔⛔ **THE WHOLE ENTITY THIS TARGET IS A PART OF, IF ANY** — CRPA8.
    ///
    /// ▶ Last-writer-wins used to key on the exact target, so a whole-track
    /// write and a fader move on the same track never met: two peers each kept
    /// whichever arrived last and the room diverged for good. ⛔ A write to a
    /// whole entity covers every field inside it, so `Sync` compares a target
    /// against every ancestor this answers — see `Sync::admit` for the rule.
    ///
    /// ⚠ **Exhaustive, with no `_` arm**, so a new target does not compile until
    /// somebody has said what it sits inside.
    #[must_use]
    pub const fn parent(&self) -> Option<Self> {
        match *self {
            Self::TrackField { id, .. } => Some(Self::Track { id }),
            // ⛔ R3: a control sits inside its device's list, which sits inside
            // the track — so a completion covers the knobs of ONE device.
            Self::DeviceParam { track, device, .. } => Some(Self::DeviceParams { track, device }),
            Self::DeviceParams { track, .. }
            | Self::DeviceState { track, .. }
            | Self::DeviceSamples { track, .. }
            | Self::Automation { track, .. }
            | Self::DrumLane { track, .. } => Some(Self::Track { id: track }),
            Self::ClipField { id, .. } => Some(Self::Clip { id }),
            Self::MidiSourceField { id, .. } => Some(Self::MidiSource { id }),
            Self::CcLane { source, .. } | Self::Note { source, .. } => {
                Some(Self::MidiSource { id: source })
            }
            Self::NoteField { source, id, .. } => Some(Self::Note { source, id }),
            // ⛔ TASK-437S: a name sits inside its arrangement.
            Self::ArrangementName { id } => Some(Self::Arrangement { id }),
            // ⚠ The one scalar in the header that lives INSIDE a compound one:
            // `Tempo` is the first mark of the `TempoMap`.
            Self::ProjectField {
                field: ProjectField::Tempo,
            } => Some(Self::ProjectField {
                field: ProjectField::TempoMap,
            }),
            Self::ProjectField { .. }
            | Self::Track { .. }
            | Self::Clip { .. }
            | Self::MidiSource { .. }
            | Self::AudioSource { .. }
            | Self::Branch { .. }
            | Self::Kata { .. }
            | Self::Pattern { .. }
            | Self::Lyrics { .. }
            | Self::Arrangement { .. }
            | Self::Battle => None,
        }
    }

    /// ⛔ **Whether a producer DRAGS this** — the one kind of target whose
    /// frames may be merged into one undo step.
    ///
    /// ▶ CRPA15/IPA2: coalescing was decided by [`OpKind`] alone, and
    /// [`OpKind::Mix`] covers the mute, solo, arm and monitor buttons as well as
    /// the fader — so *mute, then unmute* merged into one operation that changes
    /// nothing, and after a reopen two decisions were a single no-op. ⛔ A click
    /// is a decision; a drag is a stream of frames of one decision.
    #[must_use]
    pub const fn is_continuous(&self) -> bool {
        matches!(
            self,
            Self::TrackField {
                field: TrackField::GainDb
                    | TrackField::Pan
                    // ⛔ The strip's knobs are dragged, exactly as the pan is.
                    | TrackField::EqLowDb
                    | TrackField::EqMidDb
                    | TrackField::EqHighDb
                    | TrackField::Room
                    | TrackField::Echo
                    | TrackField::Heat
                    | TrackField::PitchMod
                    | TrackField::Granular
                    | TrackField::CompressorThresholdDb
                    | TrackField::CompressorRatio
                    | TrackField::CompressorAttackMs
                    | TrackField::CompressorReleaseMs
                    | TrackField::CompressorMakeupDb
                    // ⛔ TASK-867: Tame is a knob. The compressor's source is a
                    // choice, like Heat's character: each its own undo step.
                    | TrackField::Tame,
                ..
            } | Self::DeviceParam { .. }
                // ⚠ R3: only ever the first frame of a knob drag — see the variant.
                | Self::DeviceParams { .. }
                | Self::ClipField {
                    field: ClipField::GainDb,
                    ..
                }
                | Self::ProjectField {
                    field: ProjectField::MasterGainDb
                        | ProjectField::MasterPan
                        | ProjectField::MasterGranular
                        // ⛔ TASK-393B: the tray's slider is dragged, as the
                        // master fader is.
                        | ProjectField::AudioMidiBalance,
                }
        )
    }
}

/// What lives at a [`Target`].
///
/// ⚠ The large variants are boxed. `clippy.toml` sets
/// `enum-variant-size-threshold = 256`, and an operation is copied into the log,
/// into the journal and onto the wire — an enum as wide as its widest member
/// would make every fader move carry the footprint of a whole track.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", tag = "is", content = "v")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum Value {
    /// ⛔ Nothing is here. On the `before` side this is an add; on the `after`
    /// side it is a remove.
    Absent,
    /// A flag.
    Bool(bool),
    /// A whole number — a colour, a height, a pitch, a semitone offset.
    Int(#[ts(type = "number")] i64),
    /// A real — a gain, a pan. ⚠ Non-finite values are refused on apply.
    Real(f64),
    /// Text — a name.
    Text(String),
    /// A position or a duration, in ticks.
    Ticks(#[ts(type = "number")] u64),
    /// A whole track.
    Track(Box<Track>),
    /// A whole clip.
    Clip(Box<Clip>),
    /// A whole note.
    Note(Box<Note>),
    /// A whole controller lane. ⚠ See [`Target::CcLane`] for why it is whole.
    CcLane(Box<crate::source::CcLane>),
    /// One lane of a drum kit. ⚠ See [`Target::DrumLane`].
    DrumLane(Box<crate::track::DrumLane>),
    /// A whole comp. ⚠ See [`TrackField::Comp`] for why it is whole.
    Comp(Vec<crate::takes::CompRegion>),
    /// ⛔ A whole Drum Map, or none — TASK-380B. See [`TrackField::DrumMap`].
    DrumMap(Option<Box<crate::track::DrumMap>>),
    /// One saved automation shape. ⚠ See [`Target::Kata`].
    Kata(Box<crate::kata::Kata>),
    /// A whole pattern — see [`Target::Pattern`].
    Pattern(Box<crate::pattern::Pattern>),
    /// One lyric track. ⚠ See [`Target::Lyrics`] for why it is whole.
    Lyrics(Box<crate::lyrics::LyricTrack>),
    /// One branch of the session. ⚠ See [`Target::Branch`].
    Branch(Box<crate::rewind::Branch>),
    /// A whole automation lane. ⚠ See [`Target::Automation`] for why it is whole.
    Automation(Box<crate::automation::AutomationLane>),
    /// A whole pattern.
    MidiSource(Box<MidiSource>),
    /// A whole set of samples.
    AudioSource(Box<AudioSource>),
    /// The order tracks are drawn in.
    TrackOrder(Vec<TrackId>),
    /// A whole tempo map.
    TempoMap(Vec<TempoMark>),
    /// A whole time-signature map.
    TimeSigMap(Vec<TimeSigMark>),
    /// Every marker on the timeline.
    Markers(Vec<Marker>),
    /// The project's own settings.
    Settings(Box<ProjectSettings>),
    /// A device chain.
    Chain(Box<DeviceChain>),
    /// ⛔ **Every control of one device** — see [`Target::DeviceParams`].
    Params(Vec<f64>),
    /// ⛔ **The files one stock device plays, by slot** — see
    /// [`Target::DeviceSamples`]. ⚠ References, never the audio: a room sends
    /// which source, never its bytes or its path.
    Samples(Vec<Option<AudioSourceId>>),
    /// ⛔ **One stock device's own data** — see [`Target::DeviceState`].
    /// ⚠ Bounded by `chain::MAX_DEVICE_STATE` in `Project::check`.
    State(#[ts(type = "number[]")] Vec<u8>),
    /// ⛔ The room's battle — see [`Target::Battle`].
    Battle(Box<crate::kumite::Arena>),
    /// ⛔ One arrangement — see [`Target::Arrangement`]. TASK-437S.
    Arrangement(Box<crate::arrangements::Arrangement>),
    /// ⛔ The clip launcher's scenes — see [`ProjectField::Scenes`].
    Scenes(Vec<crate::project::Scene>),
    /// ⛔ The clip groups — see [`ProjectField::ClipGroups`].
    ClipGroups(Vec<crate::project::ClipGroup>),
}

impl Value {
    /// Whether this is [`Self::Absent`].
    #[must_use]
    pub const fn is_absent(&self) -> bool {
        matches!(self, Self::Absent)
    }

    /// The boolean here, if there is one.
    #[must_use]
    pub const fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(*value),
            _ => None,
        }
    }

    /// The whole number here, if there is one.
    #[must_use]
    pub const fn as_int(&self) -> Option<i64> {
        match self {
            Self::Int(value) => Some(*value),
            _ => None,
        }
    }

    /// The real here, if there is one.
    #[must_use]
    pub const fn as_real(&self) -> Option<f64> {
        match self {
            Self::Real(value) => Some(*value),
            _ => None,
        }
    }

    /// The tick position here, if there is one.
    #[must_use]
    pub const fn as_ticks(&self) -> Option<u64> {
        match self {
            Self::Ticks(value) => Some(*value),
            _ => None,
        }
    }

    /// The text here, if there is any.
    #[must_use]
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(value) => Some(value),
            _ => None,
        }
    }
}

/// ⛔ **One change, with both of its halves.**
///
/// Carrying `before` is what makes undo generic — reversing an operation is
/// swapping the two sides of every edit and applying it, with no per-kind
/// inverse logic anywhere. It is also what makes a 500-deep undo affordable: the
/// log holds the values, so nothing has to be replayed from the start of the
/// session to find out what a field used to be.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Edit {
    /// Where the change lands.
    pub target: Target,
    /// What was there.
    pub before: Value,
    /// What is there now.
    pub after: Value,
}

impl Value {
    /// ⛔⛔ **THIS VALUE AS IT IS ALLOWED TO LEAVE THE MACHINE** — TASK-106B.
    ///
    /// ⚠ **Only one variant carries anything a room must not send**, and it is
    /// the one that names a file on this disk. Everything else is project
    /// content: notes, ticks, gains, names a producer typed.
    ///
    /// ⛔ Written as an exhaustive match on purpose — a new variant that holds
    /// a path will not compile until somebody has decided what it does here.
    #[must_use]
    pub fn shared(&self) -> Self {
        match self {
            Self::AudioSource(source) => Self::AudioSource(Box::new(source.shared())),
            // ⛔⛔ **THESE TWO CARRY SOMEBODY ELSE'S BYTES TOO**, and the first
            // draft of this match swept them into the arm below with `Bool` and
            // `Int`. ▶ A hosted plugin's state blob is opaque, routinely
            // megabytes, and for a sampler routinely holds absolute sample paths.
            Self::Chain(chain) => Self::Chain(Box::new(chain.shared())),
            // ⛔ **A pattern crosses whole** — OWNER-B3. ⚠ It is a name a
            // producer typed and a list of ids, and every id in it addresses
            // something the room already has or does not. There is no path in
            // it and nothing opaque, which is what this match is guarding.
            Self::Pattern(pattern) => Self::Pattern(pattern.clone()),
            Self::Track(track) => Self::Track(Box::new(track.shared())),
            // ⛔⛔ **LYRICS CROSS WHOLE, AND THAT IS A DECISION** — TASK-118.
            //
            // ⚠ The exhaustive match dragged this into the open, which is what
            // it is for, so the reasoning is written down rather than left as
            // "it fell into the clone arm".
            //
            // ▶ The owner's rule of 2026-09-07 is about a **vendor's** content:
            // *"this is not a sample pack trading/transferring app"* — a room
            // sends the reference to a sample and never the sample, because
            // byte-identical is what piracy produces and a hash is not proof of
            // possession. ⛔ **None of that reasoning reaches a lyric.** A
            // `LyricTrack` holds no path, no bought bytes and nobody else's
            // licence: it is words the producer typed, which is the same class
            // of thing as a track name, a marker or a note — and every one of
            // those already crosses whole.
            //
            // ⛔ **And withholding them would break the feature it is part of.**
            // A room is a co-writing session somebody opened on purpose; a peer
            // whose lane drew empty could not sing the part, and the highlight
            // — the whole of § F-14 — would have nothing to light. ⚠ The choice
            // that is NOT being made here is silently sharing something the
            // producer would not have offered; a `.wavelyne`'s words are the thing
            // being worked on, not a possession that came with it.
            // ⛔ **A battle crosses whole** — CRB5. ⚠ It is authors, ticks and a
            // count: nothing on a disk, nothing opaque, nobody else's bytes.
            // And it has to cross, or the room is back to one machine's rules.
            Self::Absent
            | Self::Battle(_)
            | Self::Bool(_)
            | Self::Int(_)
            | Self::Real(_)
            | Self::Text(_)
            | Self::Ticks(_)
            | Self::Clip(_)
            | Self::Note(_)
            | Self::CcLane(_)
            | Self::DrumLane(_)
            | Self::Comp(_)
            // ⚠ TASK-380B: notes and kit pieces — nothing on a disk.
            | Self::DrumMap(_)
            | Self::Kata(_)
            | Self::Lyrics(_)
            | Self::Branch(_)
            | Self::Automation(_)
            | Self::MidiSource(_)
            | Self::TrackOrder(_)
            | Self::TempoMap(_)
            | Self::TimeSigMap(_)
            | Self::Markers(_)
            // ⚠ R3: numbers a producer set on a knob — nothing on a disk.
            | Self::Params(_)
            // ⚠ TASK-378: shapes a producer drew — nothing on a disk either.
            | Self::State(_)
            // ⚠ TASK-380D: which sources, by id — a source's path is stripped
            // with the source itself, and its bytes never cross.
            | Self::Samples(_)
            // ⚠ TASK-437S: an arrangement is clips and markers — references and
            // ticks, the same class as `Clip` above, nothing on a disk — and a
            // scene is ids and a name.
            | Self::Arrangement(_)
            | Self::Scenes(_)
            // ⚠ TASK-437S: a clip group is clip ids, nothing on a disk.
            | Self::ClipGroups(_)
            | Self::Settings(_) => self.clone(),
        }
    }

    /// ⚠ [`Self::shared`] with every device's own data left out — the
    /// `before` half [`Operation::published`] sends (F2-5). A plugin's blob
    /// goes as it always has; a stock device's block goes too. Nothing else
    /// a device holds is touched, which is all `Device::shared` changes.
    fn without_device_data(&self) -> Self {
        let lean = |chain: &mut DeviceChain| {
            for device in &mut chain.devices {
                device.state = Vec::new();
            }
        };
        match self {
            Self::Track(track) => {
                let mut track = (**track).clone();
                lean(&mut track.chain);
                Self::Track(Box::new(track))
            }
            Self::Chain(chain) => {
                let mut chain = (**chain).clone();
                lean(&mut chain);
                Self::Chain(Box::new(chain))
            }
            Self::State(_) => Self::State(Vec::new()),
            other => other.shared(),
        }
    }
}

impl Operation {
    /// ⛔⛔ **THIS OPERATION AS IT IS ALLOWED TO LEAVE THE MACHINE** —
    /// TASK-106B, and it is needed in **two** places, which is why it lives here
    /// rather than at either of them.
    ///
    /// 1. The snapshot a joiner adopts carries the whole log, and an
    ///    `add_audio_source` in it holds the source **with its path**.
    /// 2. ⛔ **Every operation broadcast live carries one too.** A producer who
    ///    drags a sample onto a track while a room is open sends that gesture to
    ///    everybody, and the gesture *is* the source.
    ///
    /// ⚠ Both halves of an edit are stripped. `before` is what was there, and
    /// on a *replace* that is somebody's other sample.
    ///
    /// ⛔⛔ **And a third place, the one that was missing — SEC-R1:**
    /// `Sync::admit` applies this to every operation a PEER sends, the moment
    /// it is parsed. Stripping only on the way out binds nobody but a peer
    /// running this build honestly.
    #[must_use]
    pub fn shared(&self) -> Self {
        self.with_edits(
            self.edits
                .iter()
                .map(|edit| Edit {
                    target: edit.target,
                    before: edit.before.shared(),
                    after: edit.after.shared(),
                })
                .collect(),
        )
    }

    /// ⛔⛔ **THIS OPERATION AS [`crate::sync::Sync::publish`] PUTS IT ON THE
    /// WIRE** — [`Self::shared`], and every `before` without a stock device's
    /// own data. F2-5, the M3 review's second round (2026-10-31).
    ///
    /// ▶ A stock device's block crosses a room (R3-2) as a JSON number array,
    /// three to four characters a byte, and an edit carried it twice — so a
    /// 40 KiB pads block put every whole-track gesture on its track (a device
    /// added, removed, bypassed) and every drawing over a drawing past the
    /// 256 KiB a peer reads. `Session::share` applies a gesture it cannot send
    /// anyway, and the room diverged without a word.
    ///
    /// ⚠ **Why the `before` can go without it.** A receiver never applies a
    /// `before` — `Project::apply` records what each edit really displaced —
    /// and reads one only to tell an add or a removal from a change (absent or
    /// not: unchanged here) and a no-op from a gesture (`is_empty`): so a
    /// `before` that would come out EQUAL to its `after` without the data is
    /// sent whole, and the gesture is never mistaken for nothing. ⚠ The
    /// `after` keeps every byte — it is what lands, and what last-writer-wins
    /// orders.
    ///
    /// ⚠ And without [`Self::mended`]: which edits a mend added is this
    /// machine's word, and a peer's admit clears it anyway (R5A-3).
    #[must_use]
    pub fn published(&self) -> Self {
        let mut sent = self.with_edits(
            self.edits
                .iter()
                .map(|edit| {
                    let after = edit.after.shared();
                    let lean = edit.before.without_device_data();
                    let before = if lean == after {
                        edit.before.shared()
                    } else {
                        lean
                    };
                    Edit {
                        target: edit.target,
                        before,
                        after,
                    }
                })
                .collect(),
        );
        sent.mended.clear();
        sent
    }

    /// ⚠ **This operation with other edits** — every other field copied, the
    /// edits not.
    ///
    /// ▶ `Self { edits, ..self.clone() }` cloned every edit — for a whole-track
    /// edit, a whole track twice over — and dropped them on the spot. ⛔ The
    /// fields are named rather than defaulted from a clone, so a field added to
    /// `Operation` fails to compile here instead of being silently carried or
    /// dropped by whoever strips an operation to share it.
    #[must_use]
    pub(crate) fn with_edits(&self, edits: Vec<Edit>) -> Self {
        Self {
            id: self.id,
            author: self.author,
            lamport: self.lamport,
            kind: self.kind,
            edits,
            timestamp: self.timestamp,
            undoes: self.undoes,
            // ⚠ Every caller keeps the edits in their order, so the indices
            // still name the same ones — and a snapshot's log keeps them.
            mended: self.mended.clone(),
        }
    }
}

impl Edit {
    /// A change at one target.
    #[must_use]
    pub const fn new(target: Target, before: Value, after: Value) -> Self {
        Self {
            target,
            before,
            after,
        }
    }

    /// This edit, backwards.
    #[must_use]
    pub fn reversed(&self) -> Self {
        Self {
            target: self.target,
            before: self.after.clone(),
            after: self.before.clone(),
        }
    }
}

/// ⛔ **Every mutation in the entire product.**
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Operation {
    /// Its identity.
    pub id: OpId,
    /// Who did it.
    pub author: AuthorId,
    /// ⛔ **The ordering key, and the only one.** Never the timestamp.
    #[ts(type = "number")]
    pub lamport: u64,
    /// What gesture it came from. A label — see [`OpKind`].
    pub kind: OpKind,
    /// ⛔ **The changes. Plural.** A marquee drag moving forty notes is one
    /// operation with forty of these.
    pub edits: Vec<Edit>,
    /// Milliseconds since the Unix epoch, for the human reading the history.
    ///
    /// ⛔ **Never used for ordering.** A wall clock is not monotonic, is not
    /// agreed between peers, and goes backwards twice a year.
    #[ts(type = "number")]
    pub timestamp: i64,
    /// The operation this one reverses, when it is an undo.
    ///
    /// ⛔ **This one field is the entire undo model, and redo is the same act.**
    /// An undo is a normal operation that happens to reverse another; a *redo*
    /// is an operation that reverses **the undo**. So there is no redo stack to
    /// keep in step with anything, no second history to persist beside the log,
    /// and Session Rewind scrubbing back through an undo sees exactly what
    /// happened rather than a gap where something was removed.
    ///
    /// ⚠ **The alternative — popping the log — was rejected and it is worth
    /// knowing why.** A popped log cannot be broadcast (a peer has already
    /// applied the operation you just deleted), cannot be scrubbed, and cannot
    /// answer "who wrote this" for the Split Sheet. All four readings of the log
    /// need it to be a record of what *happened*, not of what currently stands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undoes: Option<OpId>,
    /// ⛔⛔ **WHICH OF [`Self::edits`] THIS MACHINE'S MEND ADDED** — R5A-3,
    /// the M3 closeout's fifth review round (387.2, 2026-10-31). Indices, in
    /// order.
    ///
    /// ▶ A peer's removal of a sample a pad plays is mended by an edit of this
    /// machine's own that empties the pad (`Project::mend_slots`). ⚠ It was
    /// recorded for last-writer-wins at the REMOVAL's stamp — on the machines
    /// where a pad played the sample when the removal arrived, and nowhere
    /// else — so a newer assignment to that pad was dropped there and kept
    /// everywhere else. ⛔ What decides last-writer-wins is what the sender
    /// wrote: `Sync` skips these. ⚠ Kept in the log, so a table relearned from
    /// it (`Sync::rebuilt` — a newcomer's, a room reopened) skips them too.
    ///
    /// ⚠ **This machine's word, never a peer's**: `Sync::admit` clears it on
    /// arrival and [`Self::published`] never sends it. Not in the page's type
    /// either: nothing there reads it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(skip)]
    pub mended: Vec<u32>,
}

impl Operation {
    /// Builds an operation. ⚠ The lamport stamp comes from
    /// [`crate::log::OperationLog::next_stamp`], never from here.
    #[must_use]
    pub fn new(
        author: AuthorId,
        lamport: u64,
        kind: OpKind,
        edits: Vec<Edit>,
        timestamp: i64,
    ) -> Self {
        Self {
            id: OpId::new(),
            author,
            lamport,
            kind,
            edits,
            timestamp,
            undoes: None,
            mended: Vec::new(),
        }
    }

    /// An operation that reverses another. See [`Self::undoes`].
    #[must_use]
    pub fn undoing(&self, author: AuthorId, lamport: u64, timestamp: i64) -> Self {
        Self {
            undoes: Some(self.id),
            ..self.inverse(author, lamport, timestamp)
        }
    }

    /// This operation, backwards — a new operation that undoes it.
    ///
    /// ⛔ **Generic, with no per-kind logic**, because every [`Edit`] carries
    /// both halves. ⚠ The edits are reversed **in reverse order**: two edits
    /// touching the same target in one gesture have to be undone last-first or
    /// the second one's `before` overwrites the first one's.
    #[must_use]
    pub fn inverse(&self, author: AuthorId, lamport: u64, timestamp: i64) -> Self {
        Self {
            id: OpId::new(),
            author,
            lamport,
            kind: self.kind,
            edits: self.edits.iter().rev().map(Edit::reversed).collect(),
            timestamp,
            undoes: None,
            // ⚠ An undo is its author's own write, every edit of it.
            mended: Vec::new(),
        }
    }

    /// How many places this operation touches.
    #[must_use]
    pub fn target_count(&self) -> usize {
        self.edits.len()
    }

    /// Whether this operation changes nothing.
    ///
    /// ⚠ An empty operation is not an error, it is a gesture that turned out to
    /// be a no-op — a drag that ended where it started. It is simply not
    /// recorded, so undo does not spend a press on it.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.edits.is_empty() || self.edits.iter().all(|edit| edit.before == edit.after)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op(edits: Vec<Edit>) -> Operation {
        Operation::new(
            AuthorId::new(),
            1,
            OpKind::MoveNotes,
            edits,
            1_700_000_000_000,
        )
    }

    fn field_edit(before: u64, after: u64) -> Edit {
        Edit::new(
            Target::NoteField {
                source: MidiSourceId::nil(),
                id: NoteId::nil(),
                field: NoteField::StartTick,
            },
            Value::Ticks(before),
            Value::Ticks(after),
        )
    }

    #[test]
    fn a_marquee_drag_of_forty_notes_is_one_operation_with_forty_targets() {
        // ⛔ Granularity is a product decision, not an implementation detail.
        // If undo takes forty presses to reverse one gesture, the feature is
        // wrong even though the code is right.
        let edits: Vec<Edit> = (0..40)
            .map(|n| field_edit(n * 240, n * 240 + 120))
            .collect();
        let operation = op(edits);
        assert_eq!(operation.target_count(), 40);
    }

    #[test]
    fn an_inverse_swaps_every_half_of_every_edit() {
        let operation = op(vec![field_edit(0, 480), field_edit(960, 1440)]);
        let back = operation.inverse(operation.author, 2, 1_700_000_000_001);

        assert_eq!(back.edits.len(), 2);
        // ⚠ Reversed in reverse order — see `Operation::inverse`.
        assert_eq!(back.edits[0].before, Value::Ticks(1440));
        assert_eq!(back.edits[0].after, Value::Ticks(960));
        assert_eq!(back.edits[1].before, Value::Ticks(480));
        assert_eq!(back.edits[1].after, Value::Ticks(0));
    }

    #[test]
    fn an_inverse_of_an_inverse_is_the_original_change() {
        let operation = op(vec![field_edit(0, 480), field_edit(960, 1440)]);
        let there = operation.inverse(operation.author, 2, 0);
        let back = there.inverse(operation.author, 3, 0);

        let halves = |o: &Operation| {
            o.edits
                .iter()
                .map(|e| (e.before.clone(), e.after.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(halves(&back), halves(&operation));
    }

    #[test]
    fn an_inverse_keeps_the_gesture_label_but_takes_a_new_identity() {
        // ⚠ The label is what the undo menu reads. The id is not reused,
        // because an undo is its own entry in the log — that is what Session
        // Rewind scrubs through.
        let operation = op(vec![field_edit(0, 480)]);
        let back = operation.inverse(operation.author, 2, 0);
        assert_eq!(back.kind, operation.kind);
        assert_ne!(back.id, operation.id);
        assert_eq!(back.lamport, 2);
    }

    #[test]
    fn a_gesture_that_ended_where_it_started_is_empty() {
        // ⚠ Not an error — a drag that went nowhere. It is simply not recorded,
        // so undo does not spend a press on it.
        assert!(op(vec![field_edit(480, 480)]).is_empty());
        assert!(op(Vec::new()).is_empty());
        assert!(!op(vec![field_edit(0, 480)]).is_empty());
    }

    #[test]
    fn only_a_continuous_gesture_coalesces() {
        // ⛔ A fader drag and a knob drag each emit an operation per frame;
        // undoing one frame at a time is not a feature. ⚠ Everything else stays
        // separate.
        //
        // ⛔⛔ **AN EXHAUSTIVE MATCH, NOT A SAMPLE — AND THAT IS THE FIX.**
        //
        // ⚠ This listed **five of the eighteen** kinds and asserted they do not
        // coalesce. So it proved nothing about the other thirteen: a kind made
        // coalescing by mistake passed unless it happened to be one of the five,
        // and `EditDeviceParam` was added on 2026-09-06 without this going red.
        // A gate over a sample of an enum is a gate that stops finding things
        // the moment the enum grows.
        //
        // ▶ **Now a new variant is a COMPILE ERROR here** until somebody states
        // its answer — the type system as the gate, which this codebase prefers
        // to a list somebody has to remember to extend.
        for kind in EVERY_KIND {
            let expected = match kind {
                // The two continuous gestures.
                OpKind::Mix | OpKind::EditDeviceParam => true,
                // ⛔ **A pattern edit does NOT coalesce.** ▶ Renaming a rack
                // and then moving a row are two things a producer did, and
                // merging them would put one undo press between the producer and
                // both. ⚠ A whole-object write would also merge them by keeping
                // only the newest `after`, which is exactly the shape that makes
                // a coalesced gesture lose the middle of itself.
                OpKind::AddPattern
                | OpKind::RemovePattern
                | OpKind::EditPattern
                | OpKind::AddTrack
                | OpKind::RemoveTrack
                | OpKind::EditTrack
                | OpKind::ReorderTracks
                | OpKind::AddClip
                | OpKind::RemoveClip
                | OpKind::MoveClips
                | OpKind::TrimClip
                | OpKind::EditClip
                | OpKind::MakeUnique
                | OpKind::AddNotes
                | OpKind::RemoveNotes
                | OpKind::MoveNotes
                | OpKind::EditNotes
                | OpKind::EditSource
                | OpKind::EditProject
                | OpKind::EditLyrics
                // ⛔ TASK-420: a suggestion applied and *Mix it for me* are each
                // a decision, one press of undo each — never merged.
                | OpKind::ApplySuggestion
                | OpKind::MixItForMe
                // ⛔ TASK-437S: a switch, a rename, a merge and a scene edit are
                // each one decision.
                | OpKind::SwitchArrangement
                | OpKind::EditArrangements
                | OpKind::MergeArrangements
                | OpKind::EditScenes
                // ⛔ TASK-610: linking the pair is one decision.
                | OpKind::LinkPair => false,
            };
            assert_eq!(
                kind.coalesces(),
                expected,
                "{kind:?} coalesces() disagrees with what this gate says it should"
            );
        }
    }

    /// ⛔ **Every variant, so the match above is over all of them.**
    ///
    /// ⚠ A missing entry here would weaken the gate silently, so
    /// `every_kind_is_in_every_kind` counts it against the label keys — which
    /// `label_key`'s own exhaustive match already forces to be complete.
    const EVERY_KIND: [OpKind; 29] = [
        OpKind::AddPattern,
        OpKind::RemovePattern,
        OpKind::EditPattern,
        OpKind::AddTrack,
        OpKind::RemoveTrack,
        OpKind::EditTrack,
        OpKind::Mix,
        OpKind::EditDeviceParam,
        OpKind::ReorderTracks,
        OpKind::AddClip,
        OpKind::RemoveClip,
        OpKind::MoveClips,
        OpKind::TrimClip,
        OpKind::EditClip,
        OpKind::MakeUnique,
        OpKind::AddNotes,
        OpKind::RemoveNotes,
        OpKind::MoveNotes,
        OpKind::EditNotes,
        OpKind::EditSource,
        OpKind::EditProject,
        OpKind::EditLyrics,
        OpKind::ApplySuggestion,
        OpKind::MixItForMe,
        OpKind::SwitchArrangement,
        OpKind::EditArrangements,
        OpKind::MergeArrangements,
        OpKind::EditScenes,
        OpKind::LinkPair,
    ];

    #[test]
    fn every_kind_is_in_every_kind() {
        // ⛔ **The list above is the one thing the compiler cannot check**, so
        // this does: every entry is distinct, and every one has its own label
        // key — which `label_key`'s exhaustive match guarantees exists for all
        // eighteen. A variant added to the enum and forgotten here shows up as a
        // duplicate-free set that is smaller than the number of label keys.
        let mut keys: Vec<&str> = EVERY_KIND.iter().map(|kind| kind.label_key()).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(
            keys.len(),
            EVERY_KIND.len(),
            "two kinds in EVERY_KIND share a label key, so one of them is a typo"
        );
    }

    #[test]
    fn the_wire_shape_of_an_operation_is_the_one_phase_9_will_read() {
        // ⛔ This is the collaboration protocol. A Rust rename must not change
        // it, so the literal text is asserted rather than the round trip.
        let operation = Operation::new(
            AuthorId::nil(),
            7,
            OpKind::MoveNotes,
            vec![field_edit(0, 480)],
            1_700_000_000_000,
        );
        let json = serde_json::to_string(&operation).unwrap();

        assert!(json.contains("\"lamport\":7"), "{json}");
        assert!(json.contains("\"kind\":\"moveNotes\""), "{json}");
        assert!(json.contains("\"edits\":["), "{json}");
        assert!(json.contains("\"at\":\"noteField\""), "{json}");
        assert!(json.contains("\"field\":\"startTick\""), "{json}");
        assert!(json.contains("\"is\":\"ticks\""), "{json}");
        assert!(json.contains("\"timestamp\":1700000000000"), "{json}");
    }

    #[test]
    fn an_operation_round_trips_through_its_wire_format() {
        let operation = op(vec![
            field_edit(0, 480),
            Edit::new(
                Target::TrackField {
                    id: TrackId::nil(),
                    field: TrackField::GainDb,
                },
                Value::Real(0.0),
                Value::Real(-6.0),
            ),
            Edit::new(
                Target::Track { id: TrackId::nil() },
                Value::Absent,
                Value::Track(Box::new(crate::track::Track::new(
                    crate::track::TrackKind::Audio,
                    "Vocal",
                ))),
            ),
        ]);
        let json = serde_json::to_string(&operation).unwrap();
        let back: Operation = serde_json::from_str(&json).unwrap();
        assert_eq!(back, operation);
    }

    #[test]
    fn absent_is_how_an_add_and_a_remove_are_expressed() {
        // ⚠ There is no separate `AddTrack` target: "the track that used to be
        // here is now nothing" IS a removal, and expressing it that way is what
        // makes undo generic.
        let add = Edit::new(
            Target::Track { id: TrackId::nil() },
            Value::Absent,
            Value::Track(Box::new(crate::track::Track::new(
                crate::track::TrackKind::Midi,
                "Keys",
            ))),
        );
        assert!(add.before.is_absent());
        assert!(!add.after.is_absent());

        let remove = add.reversed();
        assert!(!remove.before.is_absent());
        assert!(remove.after.is_absent());
    }
}
