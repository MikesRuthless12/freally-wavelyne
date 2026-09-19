//! The project itself, and ⛔ **the one function in this crate that changes it.**
//!
//! # Why every field here is private
//!
//! ⛔ **The rule "every mutation is an `Operation`" is structural, not
//! remembered.** `Project`'s collections are private and every accessor hands
//! back a shared reference, so there is no way to obtain a `&mut Track` at all —
//! [`Project::apply`] is the only path from an edit to the model.
//!
//! ⚠ **A `pub` field would have defeated the whole phase in one keystroke.**
//! `tests/every_mutation_is_an_op.rs` walks this crate's source and fails on any
//! public `&mut self` method outside a short allowlist, but no test can catch
//! `project.tracks.get_mut(&id).unwrap().name = …` if the field is reachable.
//! Making it unreachable is cheaper than watching for it.
//!
//! # Why clips are a flat map
//!
//! ⚠ `prd.md` § 3 draws `Track { clips: [Clip] }`, and the relationship is
//! preserved — a clip carries its `track_id`. The **storage** is flat because
//! every operation addresses a clip by id: with clips nested, `Target::Clip`
//! costs a scan across every track, and FR-013's 200 tracks × 2,000 clips is
//! 400,000 of them. FR-012 wants ten thousand operations undone in under 16 ms,
//! which a linear scan per edit cannot do.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use ts_rs::TS;

use crate::clip::{Clip, ClipContent};
use crate::id::{AudioSourceId, AuthorId, ClipId, MidiSourceId, NoteId, ProjectId, TrackId};
use crate::length;
use crate::log::OperationLog;
use crate::op::{
    ClipField, Edit, MidiSourceField, NoteField, OpKind, Operation, ProjectField, Target,
    TrackField, Value, MAX_GAIN_DB, MAX_NAME_LEN, MIN_GAIN_DB,
};
use crate::source::{AudioSource, MidiSource, Note};
use crate::track::{DeviceChain, Track};

/// Ticks per quarter note. ⛔ Fixed for the life of the format.
pub const PPQ: u32 = 960;

/// The schema this build reads and writes.
///
/// ⛔ **A project written by a newer Wavelyne refuses to open, names both
/// versions, and never silently drops fields it does not understand** — FR-010
/// and `prd.md` § 12.
pub const SCHEMA_VERSION: u32 = 1;

/// The slowest tempo a project may hold.
pub const MIN_TEMPO: f64 = 5.0;
/// The fastest tempo a project may hold.
pub const MAX_TEMPO: f64 = 999.0;

/// How a tempo change arrives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum TempoCurve {
    /// It happens on the tick.
    #[default]
    Instant,
    /// It ramps from the previous mark.
    Linear,
}

/// One entry in the tempo map.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct TempoMark {
    /// Where it takes effect.
    #[ts(type = "number")]
    pub tick: u64,
    /// Beats per minute from here.
    pub bpm: f64,
    /// How it arrives.
    pub curve: TempoCurve,
}

/// One entry in the time-signature map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct TimeSigMark {
    /// Where it takes effect.
    #[ts(type = "number")]
    pub tick: u64,
    /// Beats per bar.
    pub numerator: u8,
    /// What kind of beat.
    pub denominator: u8,
}

/// The loop brace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct LoopSpan {
    /// Where it starts, in ticks.
    #[ts(type = "number")]
    pub start: u64,
    /// Where it ends, in ticks.
    #[ts(type = "number")]
    pub end: u64,
    /// Whether it is on.
    pub enabled: bool,
}

impl Default for LoopSpan {
    /// ⛔ **Bar 1 to bar 5, and OFF.**
    ///
    /// **Owner's requirement, 2026-08-26:** *"a loop is already there when a
    /// project opens — bar 0 to bar 4, so a producer never has to discover how
    /// to make one. It starts off."* A brace of zero length is one nothing can
    /// draw and nothing can be grabbed by, so the feature was reachable only by
    /// a gesture you had to already know about.
    ///
    /// ⚠ Four bars of 4/4 at the default [`PPQ`], because that is what a new
    /// project opens in. A project that opens in another metre keeps whatever
    /// its own file says — this is only the value a *new* one starts with.
    fn default() -> Self {
        Self {
            start: 0,
            end: 16 * PPQ as u64,
            enabled: false,
        }
    }
}

/// A named position on the timeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Marker {
    /// Where it sits.
    #[ts(type = "number")]
    pub tick: u64,
    /// What it is called.
    pub name: String,
    /// Its colour.
    pub color: u32,
}

/// A row of the clip launcher.
///
/// ⚠ **Post-1.0 (TASK-177).** The field exists in [`Project`] from Phase 3 so
/// the container format does not need a schema bump when the launcher arrives;
/// it is written empty and read back until then.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Scene {
    /// What it is called.
    pub name: String,
    /// Which clip sits in each track's slot.
    pub slots: Vec<(TrackId, Option<ClipId>)>,
}

/// ⛔ **Which notes belong**, for the piano roll to highlight and fold — FR-021.
///
/// ⛔ **It lives on the PROJECT, not in the editor.** *"The scale picker writes
/// through to the project rather than holding a second opinion"* — Build
/// Philosophy § 5. A scale held in a panel's own state is a scale that
/// disagrees with the session the moment a second editor opens, is not saved,
/// is not undoable, and cannot reach a generator or a peer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Scale {
    /// The tonic, as a pitch class 0-11 where 0 is C.
    pub root: u8,
    /// Which set of intervals.
    pub kind: ScaleKind,
}

impl Default for Scale {
    /// ⚠ C major, because a producer who has not chosen has not asked for
    /// anything to be greyed out — and every project written before this field
    /// existed gets it through `serde(default)`.
    fn default() -> Self {
        Self {
            root: 0,
            kind: ScaleKind::Major,
        }
    }
}

/// The interval sets a scale can have.
///
/// ⚠ **Chromatic is one of them, and it is how a producer turns the feature
/// off.** A separate "scale highlighting: on/off" switch would be a second
/// place that decides, and the two would disagree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum ScaleKind {
    /// Ionian.
    #[default]
    Major,
    /// Aeolian — the natural minor.
    Minor,
    /// Natural minor with a raised seventh. ⚠ The one with the augmented second.
    HarmonicMinor,
    /// Natural minor with a raised sixth and seventh, ascending.
    MelodicMinor,
    /// Minor with a raised sixth.
    Dorian,
    /// Minor with a flattened second.
    Phrygian,
    /// Major with a raised fourth.
    Lydian,
    /// Major with a flattened seventh.
    Mixolydian,
    /// Minor with a flattened second and fifth.
    Locrian,
    /// Five notes: major without the fourth or seventh.
    PentatonicMajor,
    /// Five notes: minor without the second or sixth.
    PentatonicMinor,
    /// Minor pentatonic with the flattened fifth between them.
    Blues,
    /// ⚠ Everything belongs, so nothing is dimmed.
    Chromatic,
}

impl ScaleKind {
    /// The semitones above the root that belong, in order.
    #[must_use]
    pub const fn intervals(self) -> &'static [u8] {
        match self {
            Self::Major => &[0, 2, 4, 5, 7, 9, 11],
            Self::Minor => &[0, 2, 3, 5, 7, 8, 10],
            Self::HarmonicMinor => &[0, 2, 3, 5, 7, 8, 11],
            Self::MelodicMinor => &[0, 2, 3, 5, 7, 9, 11],
            Self::Dorian => &[0, 2, 3, 5, 7, 9, 10],
            Self::Phrygian => &[0, 1, 3, 5, 7, 8, 10],
            Self::Lydian => &[0, 2, 4, 6, 7, 9, 11],
            Self::Mixolydian => &[0, 2, 4, 5, 7, 9, 10],
            Self::Locrian => &[0, 1, 3, 5, 6, 8, 10],
            Self::PentatonicMajor => &[0, 2, 4, 7, 9],
            Self::PentatonicMinor => &[0, 3, 5, 7, 10],
            Self::Blues => &[0, 3, 5, 6, 7, 10],
            Self::Chromatic => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
        }
    }
}

impl Scale {
    /// Whether a MIDI pitch belongs to this scale.
    ///
    /// ⚠ By pitch CLASS, so it is true in every octave — which is what makes
    /// the piano roll's highlighting readable rather than a stripe in one place.
    #[must_use]
    pub fn contains(self, pitch: u8) -> bool {
        let degree = (i16::from(pitch % 12) - i16::from(self.root % 12)).rem_euclid(12);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let degree = degree as u8;
        self.kind.intervals().contains(&degree)
    }

    /// ⛔ **The pitches that belong, in order** — what note FOLDING hides down to.
    ///
    /// ⚠ Ascending and inside 0-127, so a caller can index it directly. A
    /// folded piano roll draws one row per entry here rather than one per
    /// semitone, which is the whole point of folding.
    #[must_use]
    pub fn pitches(self) -> Vec<u8> {
        (0..=127_u8).filter(|pitch| self.contains(*pitch)).collect()
    }
}

/// Settings that belong to the project rather than to the machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ProjectSettings {
    /// ⛔⛔ **THE GRID THE ARRANGEMENT SNAPS TO, AS A MODE RATHER THAN A TICK
    /// COUNT.**
    ///
    /// ▶ Wiring review, 2026-09-17. This was `snap_ticks: u64` and had **zero
    /// readers anywhere** — the `<select>` in `Arrangement.tsx` wrote a local
    /// zustand field and nothing else, so a producer's grid choice reverted to
    /// *Adaptive* on every restart and differed between the main window and each
    /// detached one, which each hold their own store.
    ///
    /// ⛔ **And a tick count could not have held the answer anyway.** The modes
    /// a producer picks from are `adaptive`, `bar`, `half`, `quarter`, `eighth`,
    /// `sixteenth`, `triplet` and `off` — see `src/lib/bars.ts`'s `SNAP_MODES`.
    /// *Adaptive* is a rule about zoom and has no fixed tick count; *triplet* and
    /// *bar* depend on the time signature in force, which changes down the
    /// timeline. Storing ticks would have frozen one answer to a question whose
    /// answer moves.
    ///
    /// ⚠ **A token, for the reason `Format` has one**: a vocabulary crossing
    /// the seam is a string, and a typo in one is a picker that silently never
    /// matches. An unknown token reads as `adaptive`, which is the default and
    /// is never wrong, only unasked for.
    ///
    /// ⚠ `serde(default)` so a `.wavelyne` written before this opens — and
    /// the field it replaces was read by nothing, so no project loses anything
    /// it had. ⛔ An absent field defaults to the **empty string**, which is
    /// not a mode either; the reader treats anything it does not know as
    /// `adaptive`, so one rule covers the empty case and the typo case at once.
    #[serde(default)]
    pub snap: String,
    /// Whether the metronome is on.
    pub metronome: bool,
    /// ⛔ **The session's scale** — FR-021. See [`Scale`].
    ///
    /// ⚠ `serde(default)` is what lets a `.wavelyne` written before this field
    /// existed open in this build. A project file is a document a producer may
    /// have made months ago, and a missing field must be a default rather than
    /// a refusal.
    #[serde(default)]
    pub scale: Scale,
    /// ⛔⛔ **NOTHING MAY BE WRITTEN OUT OF KEY** — B5-9.
    ///
    /// ▶ **Owner, 2026-09-16:** *"can i have an option to have end users only be
    /// able to play in keys with their midi keyboard or by drawing them in only
    /// within the scale that they are in so that way they never get out of key
    /// or scale?"*
    ///
    /// ⚠ **A PROJECT setting, not a preference**, and that is a decision. ▶ The
    /// scale it locks to is already one, so putting the lock beside it keeps one
    /// answer to *"what key is this session in, and is it enforced"* — and in a
    /// room every peer writes under the same rule, which a per-machine
    /// preference could not promise. A producer who wants it off for their own
    /// part turns it off, and everybody sees that they did.
    ///
    /// ⛔⛔ **IT DOES NOT REACH A DRUM-KIT TRACK**, and that exception is not
    /// optional: on a kit a pitch is a VOICE, so snapping one to the scale moves
    /// the snare to wherever C is. See `editor::in_key`.
    ///
    /// ⚠ `serde(default)` — `false` — so every `.wavelyne` written before this
    /// field opens exactly as it sounded. ▶ A migration that switched this ON
    /// would silently rewrite the accidentals in somebody's finished song the
    /// first time they touched it.
    #[serde(default)]
    pub scale_lock: bool,
    /// ⛔⛔ **THE PROJECT'S SEED**, and there was none at all until now.
    ///
    /// ▶ **`wavelyne_dsp::device::Context::seed` is documented as *"the project's
    /// seed. Every device that draws noise takes its stream from this and its
    /// own domain"*, and there was nothing to take it from.** Six note devices —
    /// `Runner`, `Weight`, `Scatter`, `Hand`, `Turn`, `Approach` — call
    /// `rng::stream(context.seed, …)`, the graph built its `Context` with
    /// `..Context::default()`, and the field is zero there. Every project
    /// humanised identically, on every machine, for ever.
    ///
    /// ⛔ **It is what makes a re-roll one undoable operation.** *"A re-roll is
    /// a seed change, which is one undoable operation rather than a render you
    /// cannot get back."* Changing this number is an edit in the log like any
    /// other, so `Ctrl+Z` puts the take back exactly.
    ///
    /// ⚠ **`serde(default)` and zero is a real seed**, not "unset". A `.wavelyne`
    /// written before this field opens at seed 0 and sounds exactly as it did,
    /// which is the only behaviour that does not change somebody's finished mix
    /// when they update.
    ///
    /// ⛔ **It crosses the seam as a `number`, and the RE-ROLL is what keeps
    /// that honest.** ts-rs sends a `u64` as a `bigint` by default, which every
    /// other 64-bit field here overrides to `number` — and for a tick that is
    /// safe because a two-hour timeline is nowhere near 2⁵³. A seed could
    /// legitimately use the whole range, and a value above 2⁵³ would come back
    /// from JavaScript changed, so a project saved from the interface would
    /// render differently from the one that was open. ⚠ **So the re-roll draws
    /// below 2⁵³** — see `ops::reroll_seed` — and the type is exact on both
    /// sides rather than merely convenient on one.
    #[serde(default)]
    #[ts(type = "number")]
    pub seed: u64,
}

/// Why an operation could not be applied.
///
/// ⛔ **Every one of these is an error, never a panic and never an abort.** A
/// project file and a peer's message are both untrusted input — `prd.md` § 2.7
/// and § 12 — and "corrupt or hostile project file" must error with a reason.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ApplyError {
    /// The target names something that is not there.
    #[error("nothing to change at {0}")]
    NoSuchTarget(String),
    /// The value is the wrong kind for the target.
    #[error("{target} cannot hold {value}")]
    WrongValue {
        /// Where the edit landed.
        target: String,
        /// What it tried to put there.
        value: String,
    },
    /// The value is the right kind and out of range.
    #[error("{what} is out of range: {detail}")]
    OutOfRange {
        /// Which field.
        what: String,
        /// Why it was refused.
        detail: String,
    },
    /// The edit would leave a device chain that is not `Note* Instrument? Audio*`.
    #[error("that would leave an invalid device chain on track {0}")]
    InvalidChain(TrackId),
    /// A clip would point at a source that is not in the project.
    #[error("clip {clip} points at a source that is not in this project")]
    DanglingSource {
        /// Which clip.
        clip: ClipId,
    },
    /// ⛔ A track would be removed with clips still on it.
    ///
    /// ⚠ Not a tidiness rule — an **undo** rule. [`Project::apply`] records one
    /// `before` per edit, and a track edit's `before` is the track. The clips
    /// that go with it are recorded nowhere, so undoing such an edit brings the
    /// track back **empty and the clips are gone with no inverse in the log**.
    /// [`crate::ops::remove_track`] emits a removal per clip first, which is
    /// what makes the gesture reversible; this refuses the shape that is not.
    #[error("track {0} still has clips on it, so removing it would not be undoable")]
    TrackNotEmpty(TrackId),
}

/// ⛔ **The project.** One file, one operation log, one way in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Project {
    schema_version: u32,
    id: ProjectId,
    name: String,
    #[ts(type = "number")]
    created_at: i64,
    #[ts(type = "number")]
    modified_at: i64,
    wavelyne_version: String,
    tempo_map: Vec<TempoMark>,
    time_sig_map: Vec<TimeSigMark>,
    sample_rate: u32,
    ppq: u32,
    loop_span: LoopSpan,
    markers: Vec<Marker>,
    tracks: BTreeMap<TrackId, Track>,
    track_order: Vec<TrackId>,
    clips: BTreeMap<ClipId, Clip>,
    midi_sources: BTreeMap<MidiSourceId, MidiSource>,
    audio_sources: BTreeMap<AudioSourceId, AudioSource>,
    master_chain: DeviceChain,
    scenes: Vec<Scene>,
    /// ⛔ **The saved automation shapes** — TASK-062, FR-023.
    ///
    /// ⛔ **On the PROJECT, not on a track.** A Kata is stamped onto any lane of
    /// any parameter of any track — that is the whole idea — so it cannot live
    /// inside one of them.
    ///
    /// ⚠ `serde(default)` so a `.wavelyne` written before it opens.
    #[serde(default)]
    katas: Vec<crate::kata::Kata>,
    /// ⛔⛔ **THE PATTERN RACKS** — OWNER-B3.
    ///
    /// ⛔ **On the PROJECT, not on a track.** A pattern names rows across many
    /// tracks — that is what it is — so it cannot live inside one of them. The
    /// same argument [`Self::katas`] makes one field above.
    ///
    /// ⚠ `serde(default)` so every `.wavelyne` written before this opens, and
    /// opens with no patterns rather than refusing.
    #[serde(default)]
    patterns: Vec<crate::pattern::Pattern>,
    /// ⛔ **The lyric sheets** — TASK-118, FR-025, § F-14.
    ///
    /// ⛔ **On the PROJECT, not on a track**, for the reason the Katas are. A
    /// sheet names the vocal it belongs to
    /// ([`crate::lyrics::LyricTrack::linked_track_id`]) and a *take* refers to
    /// it by id ([`crate::clip::Clip::lyric_snapshot`]) — so a sheet nested
    /// inside a track would be one that no other take could ever point at, and
    /// § F-14's *"never lose the lyric a take was cut against"* would die the
    /// first time somebody moved a take.
    ///
    /// ⚠ `serde(default)` so a `.wavelyne` written before it opens.
    /// [`SCHEMA_VERSION`] does not move for this, exactly as it did not for
    /// `katas` and `branches` — FR-010 forbids refusing a file for a field it
    /// could not have had.
    #[serde(default)]
    lyrics: Vec<crate::lyrics::LyricTrack>,
    /// ⛔ **The branches of this session** — TASK-063, FR-024.
    ///
    /// ⛔ **Part of the FILE.** § F-10: *"the branch list is part of the file."*
    /// A branch a producer made and could not find after reopening is a branch
    /// they will not trust the feature enough to make again.
    ///
    /// ⚠ `serde(default)` so a `.wavelyne` written before it opens.
    #[serde(default)]
    branches: Vec<crate::rewind::Branch>,
    settings: ProjectSettings,
    /// ⛔ **The master fader and pan** — see [`crate::op::ProjectField`].
    ///
    /// ⚠ `serde(default)` for the same reason `length_ticks` has one: a
    /// `.wavelyne` written before these existed opens at unity and centred, which
    /// is what it sounded like when it was saved.
    #[serde(default)]
    master_gain_db: f32,
    #[serde(default)]
    master_pan: f32,
    /// ⛔ **How far the timeline runs** — TASK-045A, owner's requirement.
    ///
    /// ⚠ `serde(default)` because it arrives in schema 1 after the first
    /// projects were written: a `.wavelyne` saved before this field existed opens
    /// with a zero here, and [`Self::length_ticks`] answers with the default
    /// length rather than with a timeline of nothing. ⛔ FR-010 — never refuse a
    /// file for a field it could not have had.
    #[serde(default)]
    #[ts(type = "number")]
    length_ticks: u64,
    log: OperationLog,
    /// ⛔ **Which clips sit on which track, in tick order.**
    ///
    /// ⚠ **Derived, never authored.** [`Self::write`] is the only thing that
    /// touches it, and it is rebuilt by [`Self::reindex`] at the two doors a
    /// project can arrive through from disk.
    ///
    /// ⛔ **Why it exists at all.** `clips_on` used to filter the whole clip
    /// map, which is O(every clip in the project) per call. FR-013 is 200 tracks
    /// × 2 000 clips — 400 000 of them — and the arrangement view asks per
    /// track, per frame. The flat map is still the storage (see the module
    /// header for why); this is the order the arrangement reads it in.
    ///
    /// ⚠ **It is compared by `PartialEq` on purpose.** That is what makes a
    /// door that forgets to `reindex` fail `a_session_survives_a_round_trip`
    /// loudly instead of silently answering "no clips on that track".
    #[serde(skip)]
    #[ts(skip)]
    index: ClipIndex,
}

/// ⛔ **The per-track clip index.** See [`Project::index`].
///
/// ⚠ A `BTreeSet` of `(start_tick, id)` rather than a `Vec`: a clip's start
/// moves on every drag, and keeping a vector sorted through that is a linear
/// remove plus a linear insert per moved clip — one gesture moving eight clips
/// on a 2 000-clip track would walk 32 000 entries. The set is `log n` both
/// ways, and `(start, id)` keeps two clips that begin on the same tick
/// distinct and deterministically ordered.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ClipIndex {
    by_track: BTreeMap<TrackId, TrackClips>,
    /// ⛔ **How many clips point at each pattern.**
    ///
    /// ⚠ **Found by the FR-013 perf gate, and it was the worst thing in Phase
    /// 4.** `placements_of` counted by walking every clip in the project — and
    /// the arrangement asks it **once per visible clip**, so a screenful of
    /// sixty-five clips over a 400 000-clip project was sixty-five scans of four
    /// hundred thousand entries. Measured: **57 seconds for one frame's query.**
    /// A count kept here is `log n` and cannot drift, because
    /// [`Project::write`] is the only thing that changes a clip.
    by_source: BTreeMap<MidiSourceId, u32>,
    /// ⛔ **Every clip's end tick, as a multiset.**
    ///
    /// ⚠ Same shape and same reason as [`TrackClips::lengths`]: the arrangement
    /// asks `content_end_tick` on every read to decide how far the ruler runs,
    /// and answering it by walking every clip cost 22 ms at FR-013's size —
    /// more than a frame, for one number. A high-water mark would not do: it
    /// never comes back down when the last clip is deleted, and a value that
    /// differed between a live project and the same project reopened would
    /// break the `PartialEq` that catches a door forgetting to reindex.
    ends: BTreeMap<u64, u32>,
}

/// One track's clips, in the order the arrangement draws them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct TrackClips {
    /// `(start_tick, id)`, so two clips beginning on the same tick stay
    /// distinct and deterministically ordered.
    order: BTreeSet<(u64, ClipId)>,
    /// ⛔ **How long the longest clip on this track is**, as a multiset of
    /// lengths.
    ///
    /// ⚠ **This is what makes the window query exact rather than nearly
    /// right.** The index is keyed by *start*, so a clip that began four bars
    /// before the visible window and runs into it sorts before the window and a
    /// forward-only scan misses it — which draws as a hole in the middle of
    /// somebody's arrangement. Knowing the longest clip on the track bounds how
    /// far back the scan has to reach, exactly.
    ///
    /// ⚠ A multiset rather than a single `u64` high-water mark, because a
    /// high-water mark never comes back down after the long clip is deleted —
    /// and a value that differs between a live project and the same project
    /// reopened would break the `PartialEq` that catches a door forgetting to
    /// reindex.
    lengths: BTreeMap<u64, u32>,
}

impl TrackClips {
    /// The longest clip on this track, in ticks.
    fn longest(&self) -> u64 {
        self.lengths.keys().next_back().copied().unwrap_or(0)
    }
}

impl ClipIndex {
    /// Puts a clip in its track's order.
    fn insert(&mut self, clip: &Clip) {
        let track = self.by_track.entry(clip.track_id).or_default();
        track.order.insert((clip.start_tick, clip.id));
        *track.lengths.entry(clip.length_ticks).or_insert(0) += 1;
        *self.ends.entry(clip.end_tick()).or_insert(0) += 1;
        if let Some(source) = clip.content.midi_source() {
            *self.by_source.entry(source).or_insert(0) += 1;
        }
    }

    /// Decrements a multiset entry, dropping it at zero.
    ///
    /// ⚠ Shared by all three counters so they cannot fall out of step with each
    /// other — three copies of "subtract one, remove at zero" is three places
    /// for an off-by-one that only shows up after a delete.
    fn release<K: Ord + Copy>(counts: &mut BTreeMap<K, u32>, key: K) {
        if let Some(count) = counts.get_mut(&key) {
            *count -= 1;
            if *count == 0 {
                counts.remove(&key);
            }
        }
    }

    /// Takes a clip out of its track's order.
    ///
    /// ⚠ Takes the clip **as it was**, not the id alone: the key carries the
    /// start tick, so removing by id would need a scan of the whole track.
    fn remove(&mut self, clip: &Clip) {
        if !self.by_track.contains_key(&clip.track_id) {
            return;
        }
        Self::release(&mut self.ends, clip.end_tick());
        if let Some(source) = clip.content.midi_source() {
            Self::release(&mut self.by_source, source);
        }
        let Some(track) = self.by_track.get_mut(&clip.track_id) else {
            return;
        };
        track.order.remove(&(clip.start_tick, clip.id));
        Self::release(&mut track.lengths, clip.length_ticks);
        if track.order.is_empty() {
            // ⚠ Emptied rather than left behind. A session that adds and
            // removes ten thousand tracks would otherwise keep ten thousand
            // empty sets alive for the life of the project.
            self.by_track.remove(&clip.track_id);
        }
    }
}

impl Project {
    /// An empty project belonging to one author.
    #[must_use]
    pub fn new(author: AuthorId, name: impl Into<String>, created_at: i64) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            id: ProjectId::new(),
            name: name.into(),
            created_at,
            modified_at: created_at,
            wavelyne_version: env!("CARGO_PKG_VERSION").to_owned(),
            tempo_map: vec![TempoMark {
                tick: 0,
                bpm: 120.0,
                curve: TempoCurve::Instant,
            }],
            time_sig_map: vec![TimeSigMark {
                tick: 0,
                numerator: 4,
                denominator: 4,
            }],
            sample_rate: 48_000,
            ppq: PPQ,
            loop_span: LoopSpan::default(),
            markers: Vec::new(),
            tracks: BTreeMap::new(),
            track_order: Vec::new(),
            clips: BTreeMap::new(),
            midi_sources: BTreeMap::new(),
            audio_sources: BTreeMap::new(),
            master_chain: DeviceChain::default(),
            scenes: Vec::new(),
            katas: Vec::new(),
            patterns: Vec::new(),
            lyrics: Vec::new(),
            branches: Vec::new(),
            settings: ProjectSettings::default(),
            master_gain_db: 0.0,
            master_pan: 0.0,
            // ⚠ Read from the tempo map that was just built, not from a
            // constant: five minutes is five minutes at whatever tempo the
            // project opens at. See `length`.
            length_ticks: length::default_ticks(
                PPQ,
                &[TempoMark {
                    tick: 0,
                    bpm: 120.0,
                    curve: TempoCurve::Instant,
                }],
            ),
            log: OperationLog::new(author),
            index: ClipIndex::default(),
        }
    }

    // ── Reading ─────────────────────────────────────────────────────────────
    //
    // ⚠ Every one of these hands back a shared reference. There is deliberately
    // no `_mut` anywhere in this file except inside `apply`.

    /// The schema this project was written against.
    #[must_use]
    pub const fn schema_version(&self) -> u32 {
        self.schema_version
    }

    /// Its identity.
    #[must_use]
    pub const fn id(&self) -> ProjectId {
        self.id
    }

    /// What the producer calls it.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// When it was made, in milliseconds since the Unix epoch.
    #[must_use]
    pub const fn created_at(&self) -> i64 {
        self.created_at
    }

    /// When it last changed.
    #[must_use]
    pub const fn modified_at(&self) -> i64 {
        self.modified_at
    }

    /// Which Wavelyne wrote it.
    #[must_use]
    pub fn wavelyne_version(&self) -> &str {
        &self.wavelyne_version
    }

    /// The tempo map.
    #[must_use]
    pub fn tempo_map(&self) -> &[TempoMark] {
        &self.tempo_map
    }

    /// The tempo at tick zero.
    #[must_use]
    pub fn tempo(&self) -> f64 {
        self.tempo_map.first().map_or(120.0, |mark| mark.bpm)
    }

    /// The time-signature map.
    #[must_use]
    pub fn time_sig_map(&self) -> &[TimeSigMark] {
        &self.time_sig_map
    }

    /// The session's sample rate.
    #[must_use]
    pub const fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Ticks per quarter note.
    #[must_use]
    pub const fn ppq(&self) -> u32 {
        self.ppq
    }

    /// The loop brace.
    #[must_use]
    pub const fn loop_span(&self) -> LoopSpan {
        self.loop_span
    }

    /// The markers.
    #[must_use]
    pub fn markers(&self) -> &[Marker] {
        &self.markers
    }

    /// One track.
    #[must_use]
    pub fn track(&self, id: TrackId) -> Option<&Track> {
        self.tracks.get(&id)
    }

    /// Every track, in the order it is drawn.
    #[must_use]
    pub fn tracks(&self) -> Vec<&Track> {
        self.track_order
            .iter()
            .filter_map(|id| self.tracks.get(id))
            .collect()
    }

    /// How many tracks there are.
    #[must_use]
    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    /// ⛔⛔ **WHERE A PITCH IS ALLOWED TO LAND** — B5-9.
    ///
    /// ▶ **Owner, 2026-09-16:** *"can i have an option to have end users only be
    /// able to play in keys with their midi keyboard or by drawing them in only
    /// within the scale that they are in so that way they never get out of key
    /// or scale?"*
    ///
    /// # ⛔⛔ DERIVED HERE, NEVER PASSED IN
    ///
    /// ⚠ **No caller gets to say whether the lock is on.** ▶ This codebase has
    /// already paid for the other shape — a consent passed as an argument is one
    /// somebody gets wrong, and it was wrong in three places from one mistake.
    /// ⛔ So a caller asks **this**, and this reads the project.
    ///
    /// # ⛔⛔ AND HERE IS EXACTLY WHICH DOORS ASK IT, BECAUSE THIS COMMENT USED
    /// # TO CLAIM MORE THAN IT DELIVERED
    ///
    /// ⚠ **The first draft said *"every pitch that enters the model asks this"*
    /// and named a peer's operation and a dropped `.mid` as the reason for the
    /// design.** ▶ Neither asked. A doc that names the gaps as its own
    /// justification and then leaves them open is the *declared number* failure
    /// applied to a product rule — so the list is now exhaustive and honest:
    ///
    /// | asks | does not ask |
    /// |---|---|
    /// | a note drawn in the roll | a peer's operation arriving over the room |
    /// | a note dragged in the roll | a dropped `.mid` file |
    /// | a note **duplicated** in the roll | an audio clip transcribed to notes |
    /// | every note transform | |
    /// | a **recorded** take | |
    ///
    /// ⛔ **The three on the right are deliberate, not forgotten.** ▶ Coercing a
    /// **peer's** operation would silently rewrite what they played and leave
    /// the two machines holding different music; *refusing* it would make the
    /// operation fail to apply and the room diverge. Neither is better than
    /// letting their notes in and letting a producer run *Move to scale* over
    /// them. ⚠ An **imported or transcribed** file is somebody else's
    /// performance, and a lock a producer turned on to help them write is not a
    /// reason to rewrite a file they just opened.
    ///
    /// ⚠ **`Project::apply` would be the one true funnel** — `check_note` is
    /// already there, and the track is derivable from the source. It is not used
    /// as one because of the peer case above, and that is the whole argument.
    ///
    /// # ⛔⛔ AND IT STOPS AT A DRUM KIT
    ///
    /// ⚠ **On a kit a pitch is a VOICE, not a note.** Snapping pitch 38 to the
    /// nearest degree of C major moves the **snare** to wherever C is and
    /// silences the lane the producer was writing. ▶ There is no key to be out
    /// of on a drum track, so the lock does not reach one — the one thing about
    /// this feature that would ruin a session, and the gate watches it.
    #[must_use]
    pub fn in_key(&self, track: TrackId, pitch: u8) -> u8 {
        if !self.settings.scale_lock {
            return pitch;
        }
        // ⛔⛔ **A TRACK THIS PROJECT DOES NOT HAVE FAILS SAFE — IT DOES NOT
        // SNAP.** ▶ The exemption exists to protect drum lanes, and a track
        // that cannot be found might be one: it is a race with a delete, a
        // pattern with no placement yet, or a peer's operation arriving ahead
        // of the track it names. ⚠ `is_some_and` would have snapped all three,
        // which is moving somebody's pitch on the strength of not knowing. The
        // honest failure is to leave it alone.
        if self.track(track).is_none_or(|found| found.drum_kit) {
            return pitch;
        }
        // ⛔ **The same arithmetic `ToScale` uses.** A second rounding rule
        // would put a note a producer DREW and the same note after *Move to
        // scale* on different degrees of one scale.
        crate::transform::nearest_in_scale(pitch, &self.settings.scale)
    }

    /// One clip.
    #[must_use]
    pub fn clip(&self, id: ClipId) -> Option<&Clip> {
        self.clips.get(&id)
    }

    /// Every clip on one track, in tick order.
    ///
    /// ⛔ **O(the clips on that track)**, through [`Self::index`], not O(every
    /// clip in the project). The arrangement asks this per track while it
    /// draws, and FR-013's project has 400 000 clips in it.
    #[must_use]
    pub fn clips_on(&self, track: TrackId) -> Vec<&Clip> {
        self.index
            .by_track
            .get(&track)
            .map(|entry| {
                entry
                    .order
                    .iter()
                    .filter_map(|(_, id)| self.clips.get(id))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// ⛔ **Every clip on one track that is visible in a span of ticks.**
    ///
    /// What the arrangement's virtualised window actually asks for. `from` and
    /// `to` are half-open, and a clip counts if any part of it is inside —
    /// including one that starts before the window and runs into it, which is
    /// the case a naive `start >= from` filter drops and which draws as a hole
    /// in the middle of somebody's arrangement.
    ///
    /// ⚠ The scan starts at the **first clip that could still be playing**
    /// rather than at the head of the track, which is what keeps this
    /// proportional to what is on screen. ⛔ It cannot simply start at `from`:
    /// the index is keyed by start tick, and a two-minute clip that began four
    /// bars ago sorts before the window.
    #[must_use]
    pub fn clips_between(&self, track: TrackId, from: u64, to: u64) -> Vec<&Clip> {
        let Some(entry) = self.index.by_track.get(&track) else {
            return Vec::new();
        };
        if to <= from {
            return Vec::new();
        }
        // ⛔ **Exactly as far back as the longest clip on this track**, and no
        // further. Anything starting earlier than that cannot possibly still be
        // playing at `from`. See `TrackClips::lengths`.
        let reach = from.saturating_sub(entry.longest());
        let mut found: Vec<&Clip> = Vec::new();
        for (_, id) in entry
            .order
            .range((reach, ClipId::nil())..(to, ClipId::nil()))
        {
            if let Some(clip) = self.clips.get(id) {
                if clip.end_tick() > from {
                    found.push(clip);
                }
            }
        }
        found
    }

    /// ⛔ **How many clips are on one track**, without building a list of them.
    ///
    /// ⚠ **Found by the FR-013 perf gate**, not by review. The arrangement's
    /// track headers show a clip count, and `clips_on(id).len()` was answering
    /// it — which allocates a `Vec` of every clip on the track, per track, per
    /// read. At 200 tracks × 2 000 clips that is four hundred thousand
    /// references materialised to produce two hundred integers, and it put the
    /// whole-project cost back into a call that had just been made proportional
    /// to the window.
    #[must_use]
    pub fn clip_count_on(&self, track: TrackId) -> usize {
        self.index
            .by_track
            .get(&track)
            .map_or(0, |entry| entry.order.len())
    }

    /// ⛔ **The tick the last clip in the project ends on.**
    ///
    /// What makes the ruler *grow as content is placed near its end* — TASK-045A
    /// — without any operation being committed for it. The timeline the
    /// arrangement draws is the larger of this and [`Self::length_ticks`], so
    /// dropping a clip past the end extends the view and costs no undo press.
    #[must_use]
    pub fn content_end_tick(&self) -> u64 {
        // ⚠ The clips' end comes from the index — see `ClipIndex::ends`. The
        // markers and the loop brace are walked, and that is fine: there are
        // tens of them, not four hundred thousand.
        self.index
            .ends
            .keys()
            .next_back()
            .copied()
            .into_iter()
            .chain(self.markers.iter().map(|marker| marker.tick))
            // ⛔ **The loop brace counts only when it is ON.**
            //
            // A new project now opens with a four-bar brace so a producer never
            // has to discover how to make one — see `LoopSpan::default` — and it
            // opens **off**. Counting a brace nobody has switched on would make
            // every empty project claim four bars of content it does not have,
            // and the ruler would run to bar 5 over nothing at all.
            .chain(self.loop_span.enabled.then_some(self.loop_span.end))
            .max()
            .unwrap_or(0)
    }

    /// ⛔ **How far the timeline runs**, in ticks — the end marker a producer
    /// can drag.
    ///
    /// ⚠ A project written before this field existed carries a zero, and gets
    /// the default length rather than a timeline of nothing. See the field.
    #[must_use]
    pub fn length_ticks(&self) -> u64 {
        if self.length_ticks == 0 {
            length::default_ticks(self.ppq, &self.tempo_map)
        } else {
            self.length_ticks
        }
    }

    /// ⛔ **The two-hour ceiling, in ticks, for this project's tempo map.**
    #[must_use]
    pub fn max_length_ticks(&self) -> u64 {
        length::max_ticks(self.ppq, &self.tempo_map)
    }

    /// How far the arrangement draws: the length, or the content if it runs
    /// past it, and never past the ceiling.
    #[must_use]
    pub fn timeline_end_tick(&self) -> u64 {
        self.length_ticks()
            .max(self.content_end_tick())
            .min(self.max_length_ticks())
    }

    /// Where a tick falls, in seconds. ⚠ Derived — see [`crate::timeline`].
    #[must_use]
    pub fn seconds_at(&self, tick: u64) -> f64 {
        crate::timeline::seconds_at(tick, self.ppq, &self.tempo_map)
    }

    /// ⛔ **Rebuilds the derived clip index.**
    ///
    /// ⚠ `pub(crate)`, deliberately: it changes no project content — every
    /// clip, track and note is exactly where it was — but it is not something a
    /// caller outside this crate should be able to reach, and the mutation gate
    /// only inspects `pub`. The two doors that need it are the manifest reader
    /// and the journal's snapshot record, which are the only two places a
    /// `Project` is deserialised.
    ///
    /// ⛔ **Forgetting it is a loud failure, not a quiet one**, because the
    /// index takes part in `PartialEq` — see the field.
    pub(crate) fn reindex(&mut self) {
        let mut index = ClipIndex::default();
        for clip in self.clips.values() {
            index.insert(clip);
        }
        self.index = index;
    }

    /// How many clips there are, on every track.
    #[must_use]
    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }

    /// One pattern.
    #[must_use]
    pub fn midi_source(&self, id: MidiSourceId) -> Option<&MidiSource> {
        self.midi_sources.get(&id)
    }

    /// Every pattern.
    pub fn midi_sources(&self) -> impl Iterator<Item = &MidiSource> {
        self.midi_sources.values()
    }

    /// ⛔ **One saved automation shape** — TASK-062, FR-023.
    ///
    /// ⚠ A stamp holds only the id, so this is what turns a reference into a
    /// shape — the one lookup that makes editing a Kata reach every stamp.
    #[must_use]
    pub fn kata(&self, id: crate::id::KataId) -> Option<&crate::kata::Kata> {
        self.katas.iter().find(|kata| kata.id == id)
    }

    /// Every saved shape, in the order they were named.
    #[must_use]
    pub fn katas(&self) -> &[crate::kata::Kata] {
        &self.katas
    }

    /// ⛔ **Every pattern, in the order they were made** — OWNER-B3.
    #[must_use]
    pub fn patterns(&self) -> &[crate::pattern::Pattern] {
        &self.patterns
    }

    /// One pattern, by id.
    #[must_use]
    pub fn pattern(&self, id: crate::id::PatternId) -> Option<&crate::pattern::Pattern> {
        self.patterns.iter().find(|found| found.id == id)
    }

    /// ⛔ **How many stamps refer to one Kata** — § F-12's delete guard.
    ///
    /// ⚠ *"Never delete a Kata that stamps reference without offering Detach
    /// all."* The count is what the surface needs to offer the choice.
    #[must_use]
    pub fn stamps_of(&self, id: crate::id::KataId) -> usize {
        self.tracks
            .values()
            .flat_map(|track| track.automation.iter())
            .flat_map(|lane| lane.stamps.iter())
            .filter(|stamp| stamp.kata == id)
            .count()
    }

    /// ⛔ **One lyric sheet** — TASK-118, FR-025.
    ///
    /// ⚠ A take's snapshot holds only the id, so this is what turns a reference
    /// into words — the one lookup that lets a comp draw the right verse.
    #[must_use]
    pub fn lyric_track(&self, id: crate::id::LyricTrackId) -> Option<&crate::lyrics::LyricTrack> {
        self.lyrics.iter().find(|found| found.id == id)
    }

    /// Every lyric sheet, in the order they were made.
    #[must_use]
    pub fn lyrics(&self) -> &[crate::lyrics::LyricTrack] {
        &self.lyrics
    }

    /// ⛔ **The sheet a track is being sung from now**, if there is one.
    ///
    /// ⛔⛔ **THE LAST ONE LINKED TO THE TRACK, NOT THE FIRST.** A track
    /// accumulates sheets over a session, and that is not an accident — § F-14:
    /// *"Never lose the lyric a take was cut against."* Rewriting a verse that
    /// takes already point at **forks** a new sheet rather than overwriting the
    /// old one (see `wavelyne_app::lyrics::gesture`), so the older sheets survive
    /// for exactly as long as the takes that refer to them do.
    ///
    /// ⚠ So *"the current words"* is the newest, and the lane draws that.
    /// Answering the FIRST would draw the verse the producer rewrote an hour
    /// ago, for ever, and every edit would appear to do nothing.
    #[must_use]
    pub fn lyrics_for(&self, track: TrackId) -> Option<&crate::lyrics::LyricTrack> {
        self.lyrics
            .iter()
            .rev()
            .find(|found| found.linked_track_id == track)
    }

    /// ⛔ **How many takes were cut against one sheet** — § F-14's delete guard.
    ///
    /// ⚠ *"Never lose the lyric a take was cut against."* The count is what lets
    /// the surface warn before deleting a sheet a take still points at, exactly
    /// as [`Self::stamps_of`] does for a Kata.
    #[must_use]
    pub fn snapshots_of(&self, id: crate::id::LyricTrackId) -> usize {
        self.clips
            .values()
            .filter(|clip| clip.lyric_snapshot == Some(id))
            .count()
    }

    /// ⛔ **Every branch of this session**, oldest first — TASK-063.
    #[must_use]
    pub fn branches(&self) -> &[crate::rewind::Branch] {
        &self.branches
    }

    /// One set of samples.
    #[must_use]
    pub fn audio_source(&self, id: AudioSourceId) -> Option<&AudioSource> {
        self.audio_sources.get(&id)
    }

    /// Every set of samples.
    pub fn audio_sources(&self) -> impl Iterator<Item = &AudioSource> {
        self.audio_sources.values()
    }

    /// The master chain.
    #[must_use]
    pub const fn master_chain(&self) -> &DeviceChain {
        &self.master_chain
    }

    /// The master fader, in decibels.
    #[must_use]
    pub const fn master_gain_db(&self) -> f32 {
        self.master_gain_db
    }

    /// The master's pan.
    #[must_use]
    pub const fn master_pan(&self) -> f32 {
        self.master_pan
    }

    /// The clip-launcher scenes. ⚠ Empty until TASK-177.
    #[must_use]
    pub fn scenes(&self) -> &[Scene] {
        &self.scenes
    }

    /// The project's own settings.
    #[must_use]
    pub const fn settings(&self) -> &ProjectSettings {
        &self.settings
    }

    /// ⛔ **Whose session this is** — TASK-063, FR-024.
    ///
    /// ⚠ The log's own author, not a second copy: a rewind rebuilds a shadow
    /// project and it has to start life belonging to the same person, or every
    /// replayed operation would be somebody else's undo.
    #[must_use]
    pub const fn author(&self) -> AuthorId {
        self.log.author()
    }

    /// The operation log.
    #[must_use]
    pub const fn log(&self) -> &OperationLog {
        &self.log
    }

    /// ⛔ **How many clips point at this pattern.**
    ///
    /// What *Make unique* is for, and what the piano roll shows so a producer
    /// knows an edit is about to change thirty-two placements rather than one.
    #[must_use]
    pub fn placements_of(&self, source: MidiSourceId) -> usize {
        // ⛔ From the index. See `ClipIndex::by_source` for the 57-second frame
        // this replaced.
        self.index.by_source.get(&source).copied().unwrap_or(0) as usize
    }

    // ── Writing ─────────────────────────────────────────────────────────────

    /// ⛔ **The only function in this crate that changes project state.**
    ///
    /// It applies each [`Edit`]'s `after` in order, and hands back the operation
    /// with every `before` **reconciled to what was actually displaced**.
    ///
    /// ⚠ **That reconciliation is what makes undo correct by construction.** A
    /// builder in [`crate::ops`] fills `before` by reading the project it was
    /// given; if the operation is then applied to a project that has moved on —
    /// a peer's edit landed first, a recovery replayed in a different order —
    /// the guessed `before` would be wrong and the undo would restore a value
    /// that was never there. Reading it here, at the moment of the change,
    /// cannot be wrong.
    ///
    /// ⛔ **It validates before it writes, and it writes nothing on failure.**
    /// A project file and a peer's message are both untrusted. Every edit is
    /// checked first, so a hostile operation with one good edit and one bad one
    /// leaves the project exactly as it was rather than half-changed.
    ///
    /// This does **not** append to the log — see [`crate::log::OperationLog::append`]
    /// for why the two are separate.
    pub fn apply(&mut self, operation: &Operation) -> Result<Operation, ApplyError> {
        // ⛔ All-or-nothing, and ⚠ **checked against a view that carries the
        // earlier edits of this same operation.** An operation is one gesture,
        // so an edit inside it may legitimately depend on the one before it:
        // *Make unique* adds the forked pattern and then points the clip at it,
        // and checking both against the pre-operation project refuses the second
        // as a dangling reference. `Staged` holds only the ids and values this
        // operation touches, so a refusal still costs no copy of the model.
        let mut staged = Staged::new(self);
        for edit in &operation.edits {
            staged.check(edit)?;
            staged.absorb(edit);
        }

        let mut applied = operation.clone();
        for (edit, slot) in operation.edits.iter().zip(&mut applied.edits) {
            slot.before = self.write(edit);
        }
        self.modified_at = operation.timestamp;
        Ok(applied)
    }

    /// ⛔ **Stamps a gesture, applies it, and records it — the one way in.**
    ///
    /// Everything a producer does arrives here: [`crate::ops`] builds the edits,
    /// this mints the Lamport stamp, [`Self::apply`] writes them and reconciles
    /// every `before`, and the log keeps the result.
    ///
    /// ⚠ **A gesture that changes nothing is not recorded**, and that is not an
    /// optimisation — a drag that ended where it started must not cost an undo
    /// press. `Ok(None)` says so.
    ///
    /// ⚠ **The timestamp is passed in rather than read from a clock here.** A
    /// wall clock inside a mutation makes every test that touches the model
    /// non-deterministic, and at Phase Gate 2 a wall clock reached for inside a
    /// write path cost a take-corruption race. The seam supplies it.
    pub fn commit(
        &mut self,
        gesture: (OpKind, Vec<Edit>),
        timestamp: i64,
    ) -> Result<Option<Operation>, ApplyError> {
        let author = self.log.author();
        self.commit_as(author, gesture, timestamp)
    }

    /// ⛔ **Commits a gesture on behalf of somebody other than the person at
    /// this machine.**
    ///
    /// ⚠ **The one caller today is [`crate::template`], and the author it passes
    /// is [`crate::id::AuthorId::nil`]** — nobody. A template's tracks are how
    /// the session *started*, not something the producer did, and undo is per
    /// author, so nil-authored operations sit in the log (Session Rewind and the
    /// journal both need them) and in nobody's undo stack.
    ///
    /// ⚠ It exists so that the template does not have to hand-build an
    /// `Operation` and call `accept` — which is a second way to construct one in
    /// the crate whose whole premise is that there is exactly one, and which
    /// silently discarded every `ApplyError` at three call sites.
    pub fn commit_as(
        &mut self,
        author: AuthorId,
        gesture: (OpKind, Vec<Edit>),
        timestamp: i64,
    ) -> Result<Option<Operation>, ApplyError> {
        let (kind, edits) = gesture;
        if edits.is_empty() {
            return Ok(None);
        }

        let lamport = self.log.next_stamp();
        let operation = Operation::new(author, lamport, kind, edits, timestamp);

        let applied = self.apply(&operation)?;
        // ⚠ Emptiness is judged **after** apply, because a builder leaves
        // `before` absent and only the reconciliation knows whether the value
        // actually moved.
        if applied.is_empty() {
            return Ok(None);
        }
        self.log.append_coalescing(applied.clone());
        Ok(Some(applied))
    }

    /// Applies and records an operation that came from somewhere else — a peer,
    /// a journal replay, or an undo.
    ///
    /// ⚠ Unlike [`Self::commit`] this does **not** mint a stamp: the operation
    /// already has one, and re-stamping it would break the total order two peers
    /// agreed on.
    pub fn accept(&mut self, operation: &Operation) -> Result<Operation, ApplyError> {
        let applied = self.apply(operation)?;
        self.log.append(applied.clone());
        Ok(applied)
    }

    /// ⛔⛔ **TAKES ACCOUNT OF A STAMP SEEN FROM A PEER** — TASK-106.
    ///
    /// ⚠ **Not project content**, which is why it is on the allowlist in
    /// `tests/every_mutation_is_an_op.rs` beside [`Self::record`]: it moves the
    /// clock and changes no track, clip or note.
    ///
    /// ▶ **An APPLIED peer operation does not need this** — [`Self::accept`]
    /// appends it and `OperationLog::append` observes its stamp. This exists for
    /// the *superseded* one: an operation dropped by last-writer-wins is still
    /// evidence of how far the room has got, and a clock that ignored it would
    /// mint a local stamp at a value a peer has already spent.
    pub fn observe(&mut self, lamport: u64) {
        self.log.observe(lamport);
    }

    /// ⛔⛔ **SAYS WHO IS AT THIS MACHINE NOW.**
    ///
    /// ⚠ **Not project content** — allowlisted beside [`Self::record`] and
    /// [`Self::observe`]: it changes no track, clip or note.
    ///
    /// ⛔ **It re-authors the LOG, never the operations in it.** The log's author
    /// is *"the person at this machine"* and decides who the next operation is
    /// attributed to; every operation already in the log keeps the author who
    /// performed it, which is what per-author undo reads and what keeps a
    /// collaborator's edits theirs.
    ///
    /// ▶ Its reason for existing is that a project opened from a file carries
    /// the id of whoever saved it — see `Session::adopt`.
    pub fn reauthor(&mut self, author: AuthorId) {
        self.log.reauthor(author);
    }

    /// ⛔⛔ **THIS PROJECT AS IT IS ALLOWED TO LEAVE THE MACHINE.**
    ///
    /// ⛔⛔ **Wavelyne is not a way to move sample packs between machines** —
    /// owner's rule, 2026-09-07. What a room sends is this, and the difference
    /// between it and the saved project is the whole licence boundary:
    ///
    /// - **No audio.** The manifest never held samples — they live in chunks of
    ///   the container, and a room sends the manifest alone. Every source is
    ///   marked so it cannot claim otherwise; see [`AudioSource::shared`].
    /// - **No paths.** An absolute path names a user and the shape of their
    ///   disk. It is replaced by the two names a human needs to go and find the
    ///   pack themselves.
    ///
    /// ▶ **A guest who owns the same pack hears the song**, because
    /// `AudioSource::sha256` matches their own copy wherever it sits. A guest
    /// who does not gets a clip that draws as missing **and says what it is**,
    /// and they go and get it the way they would have anyway. ⚠ There is no
    /// third case, and specifically there is no case where this program hands
    /// somebody audio they did not already have a licence for.
    #[must_use]
    pub fn shared(&self) -> Self {
        let mut copy = self.clone();
        for source in copy.audio_sources.values_mut() {
            *source = source.shared();
        }
        // ⛔⛔ **AND EVERY TRACK'S DEVICE CHAIN.** ▶ Found by review: a hosted
        // plugin's opaque state is *"routinely megabytes"* written by somebody
        // else's code, and a sampler's routinely carries absolute paths to
        // samples — sometimes the samples. See `Device::shared`.
        for track in copy.tracks.values_mut() {
            *track = track.shared();
        }
        // ⚠ **And the master chain**, which is a chain that is not on a track and
        // was therefore missed by the loop above on the first pass.
        copy.master_chain = copy.master_chain.shared();
        // ⛔⛔ **AND THE LOG**, which holds a second copy of every source in
        // the `add_audio_source` operation that put it there. ▶ The gate caught
        // this on its first run with the map already stripped — see
        // `OperationLog::shared`.
        copy.log = copy.log.shared();
        copy
    }

    /// ⛔ **What this project needs and has not got**, in the order a producer
    /// would read them.
    ///
    /// ⚠ A source counts as missing when there is nowhere on **this** machine to
    /// read it from — no path and not embedded. It is the same condition the
    /// arrangement already draws a clip as missing for; this names it, so the
    /// producer can go and buy the pack rather than wonder what broke.
    #[must_use]
    pub fn missing_audio(&self) -> Vec<&AudioSource> {
        let mut wanted: Vec<&AudioSource> = self
            .audio_sources
            .values()
            .filter(|source| source.path.is_none() && !source.embedded)
            .collect();
        wanted.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
        wanted
    }

    /// ⛔ Points one audio source at a file on **this** machine.
    ///
    /// ⚠ On the allowlist in `tests/every_mutation_is_an_op.rs`: where a machine
    /// reads a sample from is that machine's own business and is not project
    /// content. Two producers in one room resolve the same source to two
    /// different paths, and neither is an edit the other should ever see.
    pub fn relink_audio(&mut self, id: AudioSourceId, path: String) -> bool {
        let Some(source) = self.audio_sources.get_mut(&id) else {
            return false;
        };
        source.path = Some(path);
        true
    }

    /// Records an operation in the log without applying it.
    ///
    /// ⚠ **Not project content**, which is why it is on the allowlist in
    /// `tests/every_mutation_is_an_op.rs`: the log is the record of what
    /// happened, and appending to it changes no track, clip or note.
    pub fn record(&mut self, operation: Operation) {
        self.log.append(operation);
    }

    /// The next Lamport stamp. ⚠ Not project content — see [`Self::record`].
    pub fn next_stamp(&mut self) -> u64 {
        self.log.next_stamp()
    }

    /// Applies one edit and hands back what was displaced.
    ///
    /// ⛔ Only ever called after [`Self::check`] has passed for every edit in
    /// the operation, which is why the arms here can be total.
    #[allow(clippy::too_many_lines)]
    fn write(&mut self, edit: &Edit) -> Value {
        match &edit.target {
            Target::ProjectField { field } => self.write_project_field(*field, &edit.after),

            Target::Track { id } => match &edit.after {
                Value::Absent => {
                    let displaced = self
                        .tracks
                        .remove(id)
                        .map_or(Value::Absent, |track| Value::Track(Box::new(track)));
                    self.track_order.retain(|other| other != id);
                    // ⛔ A track's clips go with it. Leaving them behind would
                    // put orphans in the map that nothing draws and nothing can
                    // reach — and the undo would then restore a track with no
                    // clips on it.
                    //
                    // ⛔ **And each one leaves through `ClipIndex::remove`.**
                    // This used to drop `by_track` wholesale — one removal
                    // rather than one per clip, which is cheaper and wrong:
                    // `by_source` and `ends` are keyed by pattern and by end
                    // tick, not by track, so they kept counting clips that no
                    // longer existed. A pattern would have read as still placed
                    // after the only track holding it was deleted, and the ruler
                    // would have run to the end of a clip nobody could see. ⚠ It
                    // is masked today because `ops::remove_track` emits a
                    // per-clip removal first — but the arm has to be right on
                    // its own, or the masking is the only thing holding it up.
                    //
                    // ⚠ The index is taken out and put back because `retain`
                    // holds `self.clips` for the length of the walk.
                    let mut index = core::mem::take(&mut self.index);
                    self.clips.retain(|_, clip| {
                        if clip.track_id == *id {
                            index.remove(clip);
                            false
                        } else {
                            true
                        }
                    });
                    self.index = index;
                    displaced
                }
                Value::Track(track) => {
                    let displaced = self
                        .tracks
                        .insert(*id, (**track).clone())
                        .map_or(Value::Absent, |old| Value::Track(Box::new(old)));
                    if !self.track_order.contains(id) {
                        self.track_order.push(*id);
                    }
                    displaced
                }
                _ => Value::Absent,
            },

            Target::TrackField { id, field } => {
                self.tracks.get_mut(id).map_or(Value::Absent, |track| {
                    write_track_field(track, *field, &edit.after)
                })
            }

            // ⛔⛔ **ONE CONTROL OF ONE DEVICE** — see [`Target::DeviceParam`]
            // for why a knob may not write a whole track.
            //
            // ⚠ **The list is grown to fit**, which is `chain::with_param`'s own
            // rule and its reason: a device whose parameters were never written
            // has an empty `params`, and moving control 5 has to work rather
            // than being ignored.
            //
            // ⚠ **`Value::Absent` is not a removal here.** A control cannot stop
            // existing — the device declares how many it has — so anything that
            // is not a real number leaves it alone and reports `Absent`, which
            // makes the operation empty and `commit` discard it.
            Target::DeviceParam {
                track,
                device,
                index,
            } => {
                let Value::Real(value) = edit.after else {
                    return Value::Absent;
                };
                let at = *index as usize;
                if at >= crate::chain::MAX_DEVICE_PARAMS {
                    return Value::Absent;
                }
                self.tracks.get_mut(track).map_or(Value::Absent, |track| {
                    track
                        .chain
                        .devices
                        .iter_mut()
                        .find(|held| held.id == *device)
                        .map_or(Value::Absent, |held| {
                            if held.params.len() <= at {
                                held.params.resize(at + 1, 0.0);
                            }
                            // ⚠ The value that was there is what undo puts back.
                            let before = held.params[at];
                            held.params[at] = value;
                            Value::Real(before)
                        })
                })
            }

            // ⚠ Both arms keep [`Self::index`] in step. It is the only
            // derived state in the project, and this is the only function that
            // writes any state at all — so there is exactly one place it can
            // fall out of step, which is this one.
            Target::Clip { id } => match &edit.after {
                Value::Absent => self.clips.remove(id).map_or(Value::Absent, |clip| {
                    self.index.remove(&clip);
                    Value::Clip(Box::new(clip))
                }),
                Value::Clip(clip) => {
                    let displaced = self.clips.insert(*id, (**clip).clone());
                    if let Some(old) = &displaced {
                        // ⛔ Removed under its OLD key. A whole-clip replace is
                        // how a clip moves between tracks, so the track it is
                        // filed under may be about to change.
                        self.index.remove(old);
                    }
                    self.index.insert(clip);
                    displaced.map_or(Value::Absent, |old| Value::Clip(Box::new(old)))
                }
                _ => Value::Absent,
            },

            Target::ClipField { id, field } => {
                // ⚠ The clip is taken out of the index under the key it had,
                // changed, and put back under the key it has. `start_tick` and
                // `length_ticks` are both part of that key, and both are
                // dragged constantly.
                let Some(before) = self.clips.get(id).cloned() else {
                    return Value::Absent;
                };
                self.index.remove(&before);
                let displaced = self.clips.get_mut(id).map_or(Value::Absent, |clip| {
                    write_clip_field(clip, *field, &edit.after)
                });
                if let Some(after) = self.clips.get(id) {
                    self.index.insert(after);
                }
                displaced
            }

            Target::MidiSource { id } => match &edit.after {
                Value::Absent => self
                    .midi_sources
                    .remove(id)
                    .map_or(Value::Absent, |source| Value::MidiSource(Box::new(source))),
                Value::MidiSource(source) => self
                    .midi_sources
                    .insert(*id, (**source).clone())
                    .map_or(Value::Absent, |old| Value::MidiSource(Box::new(old))),
                _ => Value::Absent,
            },

            Target::MidiSourceField { id, field } => {
                self.midi_sources
                    .get_mut(id)
                    .map_or(Value::Absent, |source| match field {
                        MidiSourceField::Name => {
                            let previous = std::mem::take(&mut source.name);
                            if let Some(text) = edit.after.as_text() {
                                source.name = text.to_owned();
                            }
                            Value::Text(previous)
                        }
                        MidiSourceField::LengthTicks => {
                            let previous = source.length_ticks;
                            if let Some(ticks) = edit.after.as_ticks() {
                                source.length_ticks = ticks;
                            }
                            Value::Ticks(previous)
                        }
                    })
            }

            Target::AudioSource { id } => match &edit.after {
                Value::Absent => self
                    .audio_sources
                    .remove(id)
                    .map_or(Value::Absent, |source| Value::AudioSource(Box::new(source))),
                Value::AudioSource(source) => self
                    .audio_sources
                    .insert(*id, (**source).clone())
                    .map_or(Value::Absent, |old| Value::AudioSource(Box::new(old))),
                _ => Value::Absent,
            },

            Target::Note { source, id } => {
                self.midi_sources
                    .get_mut(source)
                    .map_or(Value::Absent, |pattern| match &edit.after {
                        Value::Absent => pattern
                            .notes
                            .remove(id)
                            .map_or(Value::Absent, |note| Value::Note(Box::new(note))),
                        Value::Note(note) => pattern
                            .notes
                            .insert(*id, (**note).clone())
                            .map_or(Value::Absent, |old| Value::Note(Box::new(old))),
                        _ => Value::Absent,
                    })
            }

            Target::NoteField { source, id, field } => self
                .midi_sources
                .get_mut(source)
                .and_then(|pattern| pattern.notes.get_mut(id))
                .map_or(Value::Absent, |note| {
                    write_note_field(note, *field, &edit.after)
                }),

            // ⛔ **A whole lane, written or removed.** The inverse is the lane
            // that was there — or `Absent` if there was none, which is what
            // makes undo of a first curve take it away again.
            Target::Branch { id } => {
                let at = self.branches.iter().position(|branch| branch.id == *id);
                let previous = at.map(|index| self.branches[index].clone());

                match &edit.after {
                    Value::Branch(branch) => {
                        let fresh = (**branch).clone();
                        match at {
                            Some(index) => self.branches[index] = fresh,
                            // ⚠ Appended: a branch picker shows forks in the
                            // order they were made, which is the order a producer
                            // remembers making them in.
                            None => self.branches.push(fresh),
                        }
                    }
                    _ => {
                        if let Some(index) = at {
                            self.branches.remove(index);
                        }
                    }
                }

                previous.map_or(Value::Absent, |branch| Value::Branch(Box::new(branch)))
            }

            // ⛔⛔ **A PATTERN — a whole-object write, like a Kata** — OWNER-B3.
            //
            // ▶ `Value::Pattern` writes or replaces it; anything else removes
            // it. ⚠ The `before` is reconciled from what was actually displaced,
            // exactly as every other target here, so an undo lands on the rack
            // that was really there rather than on one a builder guessed.
            Target::Pattern { id } => {
                let at = self.patterns.iter().position(|found| found.id == *id);
                let previous = at.map(|index| self.patterns[index].clone());

                match &edit.after {
                    Value::Pattern(pattern) => {
                        let fresh = (**pattern).clone();
                        match at {
                            Some(index) => self.patterns[index] = fresh,
                            // ⚠ Appended rather than sorted: a producer's
                            // patterns are listed in the order they made them,
                            // which is the order they remember.
                            None => self.patterns.push(fresh),
                        }
                    }
                    _ => {
                        if let Some(index) = at {
                            self.patterns.remove(index);
                        }
                    }
                }

                previous.map_or(Value::Absent, |was| Value::Pattern(Box::new(was)))
            }
            Target::Kata { id } => {
                let at = self.katas.iter().position(|kata| kata.id == *id);
                let previous = at.map(|index| self.katas[index].clone());

                match &edit.after {
                    Value::Kata(kata) => {
                        let fresh = (**kata).clone();
                        match at {
                            Some(index) => self.katas[index] = fresh,
                            // ⚠ Appended rather than sorted: a Kata browser
                            // shows shapes in the order they were named, which is
                            // the order a producer remembers making them in.
                            None => self.katas.push(fresh),
                        }
                    }
                    _ => {
                        if let Some(index) = at {
                            self.katas.remove(index);
                        }
                    }
                }

                previous.map_or(Value::Absent, |kata| Value::Kata(Box::new(kata)))
            }

            Target::Lyrics { id } => {
                let at = self.lyrics.iter().position(|found| found.id == *id);
                let previous = at.map(|index| self.lyrics[index].clone());

                match &edit.after {
                    Value::Lyrics(lyrics) => {
                        let fresh = (**lyrics).clone();
                        match at {
                            Some(index) => self.lyrics[index] = fresh,
                            // ⚠ Appended rather than sorted, for the reason a
                            // Kata is: a producer remembers their sheets in the
                            // order they wrote them.
                            None => self.lyrics.push(fresh),
                        }
                    }
                    _ => {
                        if let Some(index) = at {
                            // ⚠ **The takes that pointed at it are left alone**,
                            // and that is deliberate. Clearing every snapshot
                            // here would make deleting a sheet un-undoable in
                            // one press — the removal is one edit, and the
                            // clip edits it silently made would not be in it.
                            // The surface warns first; see `snapshots_of`.
                            self.lyrics.remove(index);
                        }
                    }
                }

                previous.map_or(Value::Absent, |lyrics| Value::Lyrics(Box::new(lyrics)))
            }

            Target::Automation { track, target } => {
                let Some(found) = self.tracks.get_mut(track) else {
                    return Value::Absent;
                };
                let at = found
                    .automation
                    .iter()
                    .position(|lane| lane.target == *target);
                let previous = at.map(|index| found.automation[index].clone());

                match &edit.after {
                    Value::Automation(lane) => {
                        let fresh = (**lane).clone();
                        match at {
                            Some(index) => found.automation[index] = fresh,
                            None => {
                                found.automation.push(fresh);
                                // ⚠ Kept in target order, so two peers who draw
                                // two curves in either order end up with the
                                // same file.
                                found.automation.sort_by_key(|lane| lane.target);
                            }
                        }
                    }
                    _ => {
                        if let Some(index) = at {
                            found.automation.remove(index);
                        }
                    }
                }

                previous.map_or(Value::Absent, |lane| Value::Automation(Box::new(lane)))
            }

            Target::DrumLane { track, pitch } => {
                let Some(found) = self.tracks.get_mut(track) else {
                    return Value::Absent;
                };
                let at = found
                    .drum_lanes
                    .iter()
                    .position(|lane| lane.pitch == *pitch);
                let previous = at.map(|index| found.drum_lanes[index].clone());

                match &edit.after {
                    Value::DrumLane(lane) => {
                        let fresh = (**lane).clone();
                        match at {
                            Some(index) => found.drum_lanes[index] = fresh,
                            None => {
                                found.drum_lanes.push(fresh);
                                // ⚠ Kept in pitch order, so two peers who name
                                // two voices in either order end up with the
                                // same file.
                                found.drum_lanes.sort_by_key(|lane| lane.pitch);
                            }
                        }
                    }
                    _ => {
                        if let Some(index) = at {
                            found.drum_lanes.remove(index);
                        }
                    }
                }

                previous.map_or(Value::Absent, |lane| Value::DrumLane(Box::new(lane)))
            }

            Target::CcLane { source, controller } => {
                let Some(pattern) = self.midi_sources.get_mut(source) else {
                    return Value::Absent;
                };
                let at = pattern
                    .cc_lanes
                    .iter()
                    .position(|lane| lane.controller == *controller);
                let previous = at.map(|index| pattern.cc_lanes[index].clone());

                match &edit.after {
                    Value::CcLane(lane) => {
                        let fresh = (**lane).clone();
                        match at {
                            Some(index) => pattern.cc_lanes[index] = fresh,
                            None => {
                                pattern.cc_lanes.push(fresh);
                                // ⚠ Kept in controller order, so two peers who
                                // add two lanes in either order end up with the
                                // same file.
                                pattern.cc_lanes.sort_by_key(|lane| lane.controller);
                            }
                        }
                    }
                    _ => {
                        if let Some(index) = at {
                            pattern.cc_lanes.remove(index);
                        }
                    }
                }

                previous.map_or(Value::Absent, |lane| Value::CcLane(Box::new(lane)))
            }
        }
    }

    fn write_project_field(&mut self, field: ProjectField, after: &Value) -> Value {
        match field {
            ProjectField::Name => {
                let previous = std::mem::take(&mut self.name);
                if let Some(text) = after.as_text() {
                    self.name = text.to_owned();
                }
                Value::Text(previous)
            }
            ProjectField::Tempo => {
                let previous = self.tempo();
                if let Some(bpm) = after.as_real() {
                    if let Some(mark) = self.tempo_map.first_mut() {
                        mark.bpm = bpm;
                    } else {
                        self.tempo_map.push(TempoMark {
                            tick: 0,
                            bpm,
                            curve: TempoCurve::Instant,
                        });
                    }
                }
                Value::Real(previous)
            }
            ProjectField::LoopStart => {
                let previous = self.loop_span.start;
                if let Some(ticks) = after.as_ticks() {
                    self.loop_span.start = ticks;
                }
                Value::Ticks(previous)
            }
            ProjectField::LoopEnd => {
                let previous = self.loop_span.end;
                if let Some(ticks) = after.as_ticks() {
                    self.loop_span.end = ticks;
                }
                Value::Ticks(previous)
            }
            ProjectField::LoopEnabled => {
                let previous = self.loop_span.enabled;
                if let Some(flag) = after.as_bool() {
                    self.loop_span.enabled = flag;
                }
                Value::Bool(previous)
            }
            ProjectField::MasterGainDb => {
                let previous = self.master_gain_db;
                if let Some(gain) = after.as_real() {
                    self.master_gain_db = gain as f32;
                }
                Value::Real(f64::from(previous))
            }
            ProjectField::MasterPan => {
                let previous = self.master_pan;
                if let Some(pan) = after.as_real() {
                    self.master_pan = pan as f32;
                }
                Value::Real(f64::from(previous))
            }
            ProjectField::Length => {
                // ⚠ `length_ticks()` rather than the field, so an undo of the
                // first ever length drag restores the default the project was
                // drawn with rather than the zero a pre-TASK-045A file carried.
                let previous = self.length_ticks();
                if let Some(ticks) = after.as_ticks() {
                    self.length_ticks = ticks;
                }
                Value::Ticks(previous)
            }

            // ── The compound fields ─────────────────────────────────────
            //
            // ⚠ Each swaps the whole value and hands the old one back, which is
            // what makes undo generic here as everywhere else.
            ProjectField::TempoMap => {
                let previous = std::mem::take(&mut self.tempo_map);
                if let Value::TempoMap(map) = after {
                    self.tempo_map.clone_from(map);
                }
                Value::TempoMap(previous)
            }
            ProjectField::TimeSigMap => {
                let previous = std::mem::take(&mut self.time_sig_map);
                if let Value::TimeSigMap(map) = after {
                    self.time_sig_map.clone_from(map);
                }
                Value::TimeSigMap(previous)
            }
            ProjectField::Markers => {
                let previous = std::mem::take(&mut self.markers);
                if let Value::Markers(markers) = after {
                    self.markers.clone_from(markers);
                }
                Value::Markers(previous)
            }
            ProjectField::Settings => {
                let previous = std::mem::take(&mut self.settings);
                if let Value::Settings(settings) = after {
                    self.settings = (**settings).clone();
                }
                Value::Settings(Box::new(previous))
            }
            ProjectField::MasterChain => {
                let previous = std::mem::take(&mut self.master_chain);
                if let Value::Chain(chain) = after {
                    self.master_chain = (**chain).clone();
                }
                Value::Chain(Box::new(previous))
            }
            ProjectField::TrackOrder => {
                let previous = std::mem::take(&mut self.track_order);
                if let Value::TrackOrder(order) = after {
                    self.track_order.clone_from(order);
                }
                Value::TrackOrder(previous)
            }
        }
    }
}

// ── Validation ──────────────────────────────────────────────────────────────

/// Whether an id is present, counting what this operation has already staged.
///
/// ⚠ The staged answer wins when there is one — an entity this operation added
/// exists for the edits after it, and one it removed does not.
fn staged_exists<K: Ord, V>(staged: &BTreeMap<K, bool>, real: &BTreeMap<K, V>, id: &K) -> bool {
    staged
        .get(id)
        .copied()
        .unwrap_or_else(|| real.contains_key(id))
}

/// ⛔ **An entity must carry the id it is filed under.**
///
/// ⚠ Nothing in Wavelyne's own code can produce a mismatch — every builder derives
/// the target from the value. A **file** can: the log inside a `.wavelyne` is
/// untrusted, and a value keyed under an id it does not carry leaves an entity
/// that draws and plays and that no later operation can address, because every
/// operation addresses by the id the entity carries.
fn check_identity<I: PartialEq + std::fmt::Display>(
    target: I,
    carried: I,
    what: &str,
) -> Result<(), ApplyError> {
    if target == carried {
        Ok(())
    } else {
        Err(ApplyError::WrongValue {
            target: format!("{what} {target}"),
            value: format!("a {what} that calls itself {carried}"),
        })
    }
}

/// Turns "is it there" into the error that names what was missing.
fn require<I: std::fmt::Display>(present: bool, what: &str, id: I) -> Result<(), ApplyError> {
    if present {
        Ok(())
    } else {
        Err(ApplyError::NoSuchTarget(format!("{what} {id}")))
    }
}

/// The project as it will look **part-way through one operation**.
///
/// ⛔ **This exists because an operation is one gesture, not a list of
/// independent changes.** *Make unique* adds a forked pattern and then points a
/// clip at it; a paste adds a pattern and then the notes in it. Checking every
/// edit against the project as it stood before the operation started refuses the
/// second half of each of those as a dangling reference — a bug that appears
/// only once two edits in one operation depend on each other, and therefore
/// never in a unit test of either half. ⚠ It was found by
/// `tests/patterns_are_references.rs`, which asks what a producer would see
/// rather than what a function returns.
///
/// ⚠ **It does not weaken all-or-nothing.** Nothing here writes to the project:
/// it records what the earlier edits *would* have done, in maps holding only the
/// ids this one operation touches. If a later edit fails, the project has still
/// not been written to at all.
struct Staged<'a> {
    project: &'a Project,
    /// Tracks this operation adds (`true`) or removes (`false`).
    tracks: BTreeMap<TrackId, bool>,
    /// Clips this operation adds, by value, or removes (`None`).
    ///
    /// ⚠ By value rather than by presence, because a clip field check reads the
    /// clip — trimming one this same operation just added has to measure against
    /// the length it was added with.
    clips: BTreeMap<ClipId, Option<Box<Clip>>>,
    /// Note material this operation adds (`true`) or removes (`false`).
    midi_sources: BTreeMap<MidiSourceId, bool>,
    /// Sample sets this operation adds (`true`) or removes (`false`).
    audio_sources: BTreeMap<AudioSourceId, bool>,
    /// Notes this operation adds, by value, or removes (`None`).
    notes: BTreeMap<(MidiSourceId, NoteId), Option<Box<Note>>>,
}

impl<'a> Staged<'a> {
    fn new(project: &'a Project) -> Self {
        Self {
            project,
            tracks: BTreeMap::new(),
            clips: BTreeMap::new(),
            midi_sources: BTreeMap::new(),
            audio_sources: BTreeMap::new(),
            notes: BTreeMap::new(),
        }
    }

    /// Whether this track would still hold a clip once this operation lands.
    ///
    /// ⚠ Read through the staged view, not the project: the clips
    /// `ops::remove_track` takes off first are already recorded as gone by the
    /// time the track's own edit is checked.
    fn track_still_has_clips(&self, track: TrackId) -> bool {
        // A clip this same operation puts on the track.
        if self
            .clips
            .values()
            .flatten()
            .any(|clip| clip.track_id == track)
        {
            return true;
        }
        // ⚠ `Some(None)` is "staged as removed"; anything else means the clip
        // that is in the project is still there when this edit lands.
        self.project
            .clips_on(track)
            .iter()
            .any(|clip| !matches!(self.clips.get(&clip.id), Some(None)))
    }

    /// Records what an edit that has already passed [`Self::check`] will do.
    fn absorb(&mut self, edit: &Edit) {
        match (&edit.target, &edit.after) {
            (Target::Track { id }, after) => {
                self.tracks.insert(*id, !after.is_absent());
            }
            (Target::Clip { id }, Value::Clip(clip)) => {
                self.clips.insert(*id, Some(clip.clone()));
            }
            (Target::Clip { id }, Value::Absent) => {
                self.clips.insert(*id, None);
            }
            (Target::MidiSource { id }, after) => {
                self.midi_sources.insert(*id, !after.is_absent());
            }
            (Target::AudioSource { id }, after) => {
                self.audio_sources.insert(*id, !after.is_absent());
            }
            (Target::Note { source, id }, Value::Note(note)) => {
                self.notes.insert((*source, *id), Some(note.clone()));
            }
            (Target::Note { source, id }, Value::Absent) => {
                self.notes.insert((*source, *id), None);
            }
            // ⛔ **A clip's field edits stage the clip they leave behind.**
            //
            // ⛔ They used to stage nothing, on the grounds that a field edit
            // changes no *identity* — true, and not the whole story. `check`
            // reads the **whole clip** to work out where it would end, and
            // `ops::trim_clip` emits three field edits in one operation. Each
            // was measured against the clip as it stood *before* the operation,
            // so a trim could push a clip past the two-hour ceiling through the
            // ordinary front-end path, and the mirror case refused a legal trim
            // of a clip that already ended on it. Found by the Phase Gate
            // review. ⚠ Exactly the shape of trap 18, one target along: an
            // operation is ONE gesture, so an edit inside it may depend on the
            // one before it.
            //
            // ⚠ **Only the two fields `check` actually reads, and it matters on
            // the path a producer waits on.** Journal replay runs `absorb` over
            // every edit in a session's whole history at open and at crash
            // recovery, and staging a clip means heap-allocating a `Box` and deep
            // cloning its name and content. `check_clip_field` consults a staged
            // clip for `StartTick` and `LengthTicks` and nothing else — mutes,
            // gains, names, colours and transposes are the bulk of a real journal
            // and gain nothing from being carried.
            (
                Target::ClipField {
                    id,
                    field: field @ (ClipField::StartTick | ClipField::LengthTicks),
                },
                after,
            ) => {
                // ⚠ **Mutated in place once it is staged.** `ops::trim_clip`
                // emits three edits for one clip, so cloning per edit is three
                // deep copies where one is needed; a marquee move of forty clips
                // is forty.
                match self.clips.entry(*id) {
                    // Already staged: written straight into, no second clone.
                    Entry::Occupied(mut held) => {
                        if let Some(clip) = held.get_mut() {
                            let _ = write_clip_field(clip, *field, after);
                        }
                    }
                    // ⚠ Never staged: cloned from the project, once. A clip
                    // staged as `None` has been REMOVED by an earlier edit in this
                    // gesture, and `Entry::Occupied` with a `None` inside is that
                    // case — it must stay removed.
                    Entry::Vacant(slot) => {
                        if let Some(mut clip) = self.project.clips.get(id).cloned().map(Box::new) {
                            let _ = write_clip_field(&mut clip, *field, after);
                            slot.insert(Some(clip));
                        }
                    }
                }
            }
            // ⚠ Everything else changes no identity and is read whole from the
            // project, so there is nothing to carry between edits.
            _ => {}
        }
    }

    fn track_exists(&self, id: TrackId) -> bool {
        staged_exists(&self.tracks, &self.project.tracks, &id)
    }

    fn midi_source_exists(&self, id: MidiSourceId) -> bool {
        staged_exists(&self.midi_sources, &self.project.midi_sources, &id)
    }

    fn audio_source_exists(&self, id: AudioSourceId) -> bool {
        staged_exists(&self.audio_sources, &self.project.audio_sources, &id)
    }

    fn require_track(&self, id: TrackId) -> Result<(), ApplyError> {
        require(self.track_exists(id), "track", id)
    }

    fn require_clip(&self, id: ClipId) -> Result<&Clip, ApplyError> {
        match self.clips.get(&id) {
            Some(Some(clip)) => Ok(clip),
            Some(None) => Err(ApplyError::NoSuchTarget(format!("clip {id}"))),
            None => self
                .project
                .clips
                .get(&id)
                .ok_or_else(|| ApplyError::NoSuchTarget(format!("clip {id}"))),
        }
    }

    fn require_midi_source(&self, id: MidiSourceId) -> Result<(), ApplyError> {
        require(self.midi_source_exists(id), "pattern", id)
    }

    fn require_note(&self, source: MidiSourceId, id: NoteId) -> Result<&Note, ApplyError> {
        match self.notes.get(&(source, id)) {
            Some(Some(note)) => Ok(note),
            Some(None) => Err(ApplyError::NoSuchTarget(format!("note {id}"))),
            None => self
                .project
                .midi_sources
                .get(&source)
                .and_then(|pattern| pattern.notes.get(&id))
                .ok_or_else(|| ApplyError::NoSuchTarget(format!("note {id}"))),
        }
    }

    /// ⛔ A clip may not point at a source that is not in the project.
    ///
    /// ⚠ This is the invariant § 2.4b rests on. A dangling reference draws as
    /// nothing, plays as nothing, and survives a save — so it becomes a
    /// permanent hole in somebody's arrangement that no error ever mentioned.
    fn require_clip_source(&self, clip: &Clip) -> Result<(), ApplyError> {
        let present = match &clip.content {
            ClipContent::Audio { source_id, .. } => self.audio_source_exists(*source_id),
            ClipContent::Midi { source_id, .. } => self.midi_source_exists(*source_id),
            // ⛔ **A blank clip points at nothing, and that is not dangling.**
            // This check exists so a reference to a source the project does not
            // have cannot survive a save; a clip that deliberately holds no
            // reference has nothing to dangle. ⚠ The two states are told apart
            // by the variant rather than by a `None`, which is exactly why
            // `Blank` is a variant.
            ClipContent::Blank => true,
        };
        if present {
            Ok(())
        } else {
            Err(ApplyError::DanglingSource { clip: clip.id })
        }
    }

    /// ⛔ **The two-hour ceiling, enforced in one place.**
    ///
    /// TASK-045A: *said out loud, enforced in one place, and reported when it
    /// is reached rather than silently refusing a drop.* Every tick that can
    /// extend the timeline — a clip's end, the loop brace, a marker, the
    /// length marker itself — comes through here, and the message names the
    /// limit in minutes and where the producer actually was.
    ///
    /// ⚠ It is also the bound that stops a hostile file: the peak cache, the
    /// undo log and the arrangement's virtualised window are all sized from the
    /// timeline, so an unbounded tick in a manifest is an allocation until the
    /// process dies (HANDOFF trap 3).
    fn check_inside_timeline(&self, tick: u64) -> Result<(), ApplyError> {
        let ppq = self.project.ppq;
        let map = &self.project.tempo_map;
        if length::fits(tick, ppq, map) {
            Ok(())
        } else {
            Err(ApplyError::OutOfRange {
                what: "the timeline".to_owned(),
                detail: length::too_long(tick, ppq, map),
            })
        }
    }

    /// Whether this edit may be applied. ⛔ Never writes to the project.
    fn check(&self, edit: &Edit) -> Result<(), ApplyError> {
        match (&edit.target, &edit.after) {
            // ⛔ **A track's clips have to leave in the same gesture it does.**
            //
            // ⚠ `apply` records exactly one `before` per edit, and this edit's
            // is the track. The clips `write` drops out of `self.clips` are
            // captured nowhere — so undoing a bare track removal restores the
            // track and **loses every clip that was on it, permanently, with no
            // inverse anywhere in the log**.
            //
            // ⚠ `ops::remove_track` already emits a removal per clip before the
            // track's own edit, and `Staged` carries the earlier edits of the
            // same operation — so the gesture a producer makes passes here, and
            // only a hand-built edit, a hostile file or a future peer message
            // that skipped the ops layer is refused. Found by the Phase Gate 4
            // code review.
            (Target::Track { id }, Value::Absent) => {
                if self.track_still_has_clips(*id) {
                    return Err(ApplyError::TrackNotEmpty(*id));
                }
                Ok(())
            }

            // Any other removal is allowed; the target simply may not be there.
            (_, Value::Absent) => Ok(()),

            // ⚠ The track order is the one project field whose value has to be
            // checked against the project rather than against itself: an order
            // naming a track that is not there would leave `tracks()` short.
            (
                Target::ProjectField {
                    field: ProjectField::TrackOrder,
                },
                Value::TrackOrder(order),
            ) => {
                for id in order {
                    self.require_track(*id)?;
                }
                Ok(())
            }
            (
                Target::ProjectField {
                    field: ProjectField::Length,
                },
                Value::Ticks(ticks),
            ) => {
                if *ticks < length::MIN_LENGTH_TICKS {
                    return Err(ApplyError::OutOfRange {
                        what: "the timeline".to_owned(),
                        detail: format!("{ticks} ticks, and a project is at least one bar long"),
                    });
                }
                self.check_inside_timeline(*ticks)
            }
            (
                Target::ProjectField {
                    field: ProjectField::LoopEnd,
                },
                Value::Ticks(ticks),
            ) => self.check_inside_timeline(*ticks),
            (
                Target::ProjectField {
                    field: ProjectField::Markers,
                },
                Value::Markers(markers),
            ) => {
                for marker in markers {
                    check_name(&marker.name)?;
                    self.check_inside_timeline(marker.tick)?;
                }
                Ok(())
            }
            (Target::ProjectField { field }, value) => check_project_field(*field, value),

            (Target::Track { id }, Value::Track(track)) => {
                // ⛔ **The value's own id must match the target it lands at.**
                // Otherwise a hostile file leaves `tracks[k].id != k`, and every
                // later operation addressing that track by its own id finds
                // nothing — a track that draws, plays, and cannot be edited.
                check_identity(*id, track.id, "track")?;
                check_name(&track.name)?;
                check_gain(track.gain_db)?;
                check_pan(track.pan)?;
                if !track.chain.is_valid() {
                    return Err(ApplyError::InvalidChain(track.id));
                }
                check_drum_lanes(&track.drum_lanes)?;
                Ok(())
            }
            (Target::TrackField { id, field }, value) => {
                self.require_track(*id)?;
                check_track_field(*field, value)
            }

            // ⛔⛔ **ONE CONTROL OF ONE DEVICE** — see [`Target::DeviceParam`].
            //
            // ⚠ **A finite real, and the device has to be in that track's
            // chain.** A `.wavelyne` file is untrusted: a NaN here would reach the
            // DSP as a coefficient, and a device id that is not in the chain
            // would be an edit that lands nowhere and reports success.
            //
            // ⚠ **The index is bounded by the same constant `chain::with_param`
            // uses**, which is a guard against a file claiming four billion
            // controls rather than a product limit.
            (
                Target::DeviceParam {
                    track,
                    device,
                    index,
                },
                Value::Real(value),
            ) => {
                if !value.is_finite() {
                    return Err(ApplyError::WrongValue {
                        target: format!("{:?}", edit.target),
                        value: "a finite real".to_owned(),
                    });
                }
                if *index as usize >= crate::chain::MAX_DEVICE_PARAMS {
                    return Err(ApplyError::WrongValue {
                        target: format!("{:?}", edit.target),
                        value: "a control index inside the bound".to_owned(),
                    });
                }
                // ⚠ **The track's existence is all this layer can check.** The
                // validator holds `BTreeMap<TrackId, bool>` — whether a track is
                // there, not what is in its chain — which is deliberate and not
                // a gap to widen here.
                //
                // ⛔ **Chain membership is checked twice where it CAN be**:
                // `chain::set_param` refuses a device that is not in the chain,
                // and [`Self::write`]'s arm answers `Value::Absent` for one that
                // has gone since — which makes the operation empty and
                // `commit` discard it rather than record an edit that landed
                // nowhere.
                let _ = device;
                self.require_track(*track)?;
                Ok(())
            }
            (Target::Clip { id }, Value::Clip(clip)) => {
                check_identity(*id, clip.id, "clip")?;
                check_name(&clip.name)?;
                check_span(clip.start_tick, clip.length_ticks, "clip")?;
                // ⛔ **The gain, like the track arm's.** It was missing, and a
                // whole-clip value from a hostile file could carry a
                // non-finite one straight past validation. ⚠ Nothing reads it
                // yet — the mixer is not fed from the project model until Phase
                // 4 — which is exactly why it is closed now rather than after
                // the arrangement view wires the two together.
                check_gain(clip.gain_db)?;
                // ⛔ A clip cannot be placed past the end of representable
                // time, and "the end of time" is two hours — see
                // `check_inside_timeline`.
                self.check_inside_timeline(clip.end_tick())?;
                self.require_clip_source(clip)?;
                // ⛔ **And the track it says it is on has to exist.** The arm
                // validated identity, name, span, gain, the ceiling and the
                // source, and never this — so a clip could be written onto a
                // track that is not in the project. It is counted, indexed and
                // **saved**, and nothing draws it or plays it: a permanent hole
                // in somebody's arrangement that no error ever mentioned, which
                // is the same failure `require_clip_source` exists to prevent
                // one field along. ⚠ Reachable through the seam —
                // `arrangement::edit` parses a track id from the front end
                // without an existence check, so a stale drop target made
                // dragged clips vanish. Found by the Phase Gate review.
                self.require_track(clip.track_id)?;
                // ⛔ **And the gain envelope, for the reason the gain itself is
                // checked** — TASK-055A. A whole-clip value from a hostile file
                // can carry a non-finite gain, a million points, or an envelope
                // out of tick order that the renderer walks wrongly.
                check_gain_points(&clip.gain_points)?;
                // ⛔ A `.wavelyne` is untrusted input, and this number is
                // SUBTRACTED from every sample on the audio thread. A `NaN`
                // there silences the track for the rest of the session, and one
                // past full scale is a clip nobody can hear.
                if !clip.dc_offset.is_finite() || clip.dc_offset.abs() > 1.0 {
                    return Err(ApplyError::OutOfRange {
                        what: "the DC offset".to_owned(),
                        detail: format!("{}, and a sample runs -1.0 to 1.0", clip.dc_offset),
                    });
                }
                Ok(())
            }
            (Target::ClipField { id, field }, value) => {
                let clip = self.require_clip(*id)?;
                check_clip_field(clip, *field, value)?;
                // ⚠ The end the clip WOULD have. Checking `clip.end_tick()`
                // here would measure the edge that is being moved away from,
                // which is the shape of bug that lets a drag land past the
                // ceiling and only fail on the next unrelated edit.
                let end = match (field, value) {
                    (ClipField::StartTick, Value::Ticks(start)) => {
                        start.saturating_add(clip.length_ticks)
                    }
                    (ClipField::LengthTicks, Value::Ticks(len)) => {
                        clip.start_tick.saturating_add(*len)
                    }
                    _ => clip.end_tick(),
                };
                self.check_inside_timeline(end)
            }

            (Target::MidiSource { id }, Value::MidiSource(source)) => {
                check_identity(*id, source.id, "pattern")?;
                check_name(&source.name)?;
                for (key, note) in &source.notes {
                    // ⚠ Same rule one level down: a note keyed under an id it
                    // does not carry is unaddressable.
                    check_identity(*key, note.id, "note")?;
                    check_note(note)?;
                }
                Ok(())
            }
            (Target::MidiSourceField { id, field }, value) => {
                self.require_midi_source(*id)?;
                check_midi_source_field(*field, value)
            }
            (Target::AudioSource { id }, Value::AudioSource(source)) => {
                check_identity(*id, source.id, "set of samples")?;
                check_name(&source.name)
            }

            (Target::Note { source, id }, Value::Note(note)) => {
                check_identity(*id, note.id, "note")?;
                self.require_midi_source(*source)?;
                check_note(note)
            }
            (Target::NoteField { source, id, field }, value) => {
                let note = self.require_note(*source, *id)?;
                check_note_field(note, *field, value)
            }

            (Target::CcLane { source, controller }, Value::CcLane(lane)) => {
                self.require_midi_source(*source)?;
                check_cc_lane(*controller, lane)
            }

            (Target::Branch { id }, Value::Branch(branch)) => {
                check_identity(*id, branch.id, "branch")?;
                check_name(&branch.name)?;
                // ⛔ A `.wavelyne` is untrusted input, and a branch picker with four
                // billion rows is not a picker.
                if self.project.branches.len() >= crate::rewind::MAX_BRANCHES
                    && !self.project.branches.iter().any(|held| held.id == *id)
                {
                    return Err(ApplyError::OutOfRange {
                        what: "the branches".to_owned(),
                        detail: format!("a session holds at most {}", crate::rewind::MAX_BRANCHES),
                    });
                }
                Ok(())
            }

            // ⛔⛔ **AND THIS ARM IS NOT COMPILE-ENFORCED EITHER** — see the
            // `Target::Lyrics` note below, which is the same warning and was
            // written after it had already happened once. ▶ Without this arm the
            // outer match falls through to `WrongValue` and **every pattern edit
            // is refused at runtime** with the model, the commands and the panel
            // all correct and all building. ⚠ `pattern_rack.rs` commits through
            // `Project::commit` for exactly that reason.
            (Target::Pattern { id }, Value::Pattern(pattern)) => {
                // ⛔ **The rack's own id must match where it lands**, for the
                // reason a Kata's must: otherwise a hostile file leaves a pattern
                // nothing can address, and a producer sees a rack no gesture
                // reaches.
                check_identity(*id, pattern.id, "pattern")?;
                check_name(&pattern.name)?;
                if !crate::pattern::is_valid(pattern) {
                    return Err(ApplyError::OutOfRange {
                        what: "a pattern".to_owned(),
                        detail: "it has too many rows, or two rows for one track".to_owned(),
                    });
                }
                // ⛔⛔ **EVERY ROW MUST NAME A TRACK THIS PROJECT HAS.** ▶ A
                // dangling row is a rack that draws a device chain belonging to
                // nothing, and the clip it points at would play into silence. ⚠
                // Checked against `Staged`, so a pattern committed in the same
                // gesture as the track it names is legal — the rule `Staged`
                // exists for, and the bug it was added to fix.
                for row in &pattern.rows {
                    self.require_track(row.track)?;
                    if let Some(clip) = row.clip {
                        self.require_clip(clip)?;
                    }
                }
                Ok(())
            }

            (Target::Kata { id }, Value::Kata(kata)) => {
                // ⛔ **The shape's own id must match where it lands**, for the
                // reason a track's must: otherwise a hostile file leaves a Kata
                // nothing can address, and every stamp of it renders a shape no
                // control can edit.
                check_identity(*id, kata.id, "kata")?;
                check_name(&kata.name)?;
                if !crate::kata::is_valid(kata) {
                    return Err(ApplyError::OutOfRange {
                        what: "an automation shape".to_owned(),
                        detail: "its points are out of order, out of range, or too many".to_owned(),
                    });
                }
                Ok(())
            }

            (Target::Lyrics { id }, Value::Lyrics(lyrics)) => {
                // ⛔⛔ **NOTHING ABOVE MAKES THIS ARM COMPILE-ENFORCED.** The
                // outer match ends in `(target, value) => Err(WrongValue)`, so a
                // missing arm here is not a build failure — it is every lyric
                // edit refused at runtime, in the shipped product, with the
                // model, the command and the lane all correct. ▶ That is why
                // `lyrics_take_snapshot.rs` commits through `Project::commit`,
                // which is the only thing that runs this line.
                check_identity(*id, lyrics.id, "lyric track")?;
                check_name(&lyrics.name)?;
                // ⛔ **A `.wavelyne` is untrusted input**, and a rewrite that takes
                // point at forks a sheet rather than overwriting one — so this
                // list grows with the session and needs a ceiling, exactly as
                // the branch list does.
                if self.project.lyrics.len() >= crate::lyrics::MAX_LYRIC_TRACKS
                    && !self.project.lyrics.iter().any(|held| held.id == *id)
                {
                    return Err(ApplyError::OutOfRange {
                        what: "the lyric tracks".to_owned(),
                        detail: format!(
                            "a session holds at most {}",
                            crate::lyrics::MAX_LYRIC_TRACKS
                        ),
                    });
                }
                // ⛔ **The sheet's own track must exist**, or a `.wavelyne` leaves
                // words linked to nothing and the lane under every track draws
                // somebody else's verse.
                self.require_track(lyrics.linked_track_id)?;
                if !crate::lyrics::is_valid(lyrics) {
                    return Err(ApplyError::OutOfRange {
                        what: "a lyric track".to_owned(),
                        detail: format!(
                            "its lines are out of order, overlapping, or past the {} it may hold",
                            crate::lyrics::MAX_LINES
                        ),
                    });
                }
                Ok(())
            }

            (Target::Automation { track, target }, Value::Automation(lane)) => {
                self.require_track(*track)?;
                // ⛔ **The lane's own target must match where it lands**, for the
                // reason a drum lane's pitch must: otherwise a hostile file
                // leaves a curve nothing can address, moving a fader no control
                // can take back.
                if lane.target != *target {
                    return Err(ApplyError::OutOfRange {
                        what: "an automation lane".to_owned(),
                        detail: "its target is not the one it is landing on".to_owned(),
                    });
                }
                check_automation(&lane.points)?;
                // ⛔ A `.wavelyne` is untrusted input, and a stamp is rendered per
                // planning pass. An unbounded list is a session that will not
                // play; a `NaN` amount is a fader nobody can move again.
                if lane.stamps.len() > crate::kata::MAX_STAMPS {
                    return Err(ApplyError::OutOfRange {
                        what: "a lane's stamps".to_owned(),
                        detail: format!(
                            "{}, and a lane holds at most {}",
                            lane.stamps.len(),
                            crate::kata::MAX_STAMPS
                        ),
                    });
                }
                if let Some(bad) = lane.stamps.iter().find(|stamp| {
                    !stamp.amount.is_finite()
                        || !stamp.offset.is_finite()
                        || !stamp.variance.is_finite()
                        || !(0.0..=1.0).contains(&stamp.amount)
                        || !(0.0..=1.0).contains(&stamp.offset)
                        || !(0.0..=1.0).contains(&stamp.variance)
                }) {
                    return Err(ApplyError::OutOfRange {
                        what: "a Kata stamp".to_owned(),
                        detail: format!(
                            "amount {}, offset {}, variance {} — each runs 0.0 to 1.0",
                            bad.amount, bad.offset, bad.variance
                        ),
                    });
                }
                Ok(())
            }

            (Target::DrumLane { track, pitch }, Value::DrumLane(lane)) => {
                self.require_track(*track)?;
                // ⛔ **The lane's own pitch must match the target it lands at**,
                // for the reason a track's id must — otherwise a hostile file
                // leaves a lane nothing can address, muting a voice no control
                // can unmute.
                if lane.pitch != *pitch {
                    return Err(ApplyError::OutOfRange {
                        what: "a drum lane".to_owned(),
                        detail: format!(
                            "it says pitch {} and it is landing at pitch {pitch}",
                            lane.pitch
                        ),
                    });
                }
                if lane.name.chars().count() > MAX_LANE_NAME {
                    return Err(ApplyError::OutOfRange {
                        what: "a lane's name".to_owned(),
                        detail: format!(
                            "{} characters, and a lane name holds at most {MAX_LANE_NAME}",
                            lane.name.chars().count()
                        ),
                    });
                }
                Ok(())
            }
            // ⚠ **Removal needs no arm of its own**, and adding one was an
            // unreachable pattern: `(_, Value::Absent)` above already accepts
            // every removal, which is the rule that lets two peers delete the
            // same thing without one of them failing.
            (target, value) => Err(ApplyError::WrongValue {
                target: format!("{target:?}"),
                value: value_name(value).to_owned(),
            }),
        }
    }
}

/// ⛔ **The most points one clip's gain envelope may carry.**
///
/// ⚠ The same reasoning as `MAX_CC_POINTS`, and the same number: a `.wavelyne`
/// is untrusted input, and a bound has to be a number rather than a hope.
pub const MAX_GAIN_POINTS: usize = 16_384;

/// ⛔ **Is this gain envelope one the model will accept?**
/// ⛔ **An automation lane is bounded, in tick order, and inside 0.0 to 1.0.**
///
/// ⛔ Every one of these is read on the AUDIO THREAD. An unsorted lane makes
/// the binary search in `value_at` answer wrongly; a `NaN` value multiplies a
/// whole track into silence for the rest of the session; an unbounded count is a
/// file that makes the editor unusable.
fn check_automation(points: &[crate::automation::AutomationPoint]) -> Result<(), ApplyError> {
    if points.len() > crate::automation::MAX_AUTOMATION_POINTS {
        return Err(ApplyError::OutOfRange {
            what: "an automation lane".to_owned(),
            detail: format!(
                "{} points, and a lane holds at most {}",
                points.len(),
                crate::automation::MAX_AUTOMATION_POINTS
            ),
        });
    }
    if points.windows(2).any(|pair| pair[0].tick > pair[1].tick) {
        return Err(ApplyError::OutOfRange {
            what: "an automation lane".to_owned(),
            detail: "its points are not in tick order".to_owned(),
        });
    }
    if let Some(bad) = points
        .iter()
        .find(|point| !point.value.is_finite() || point.value < 0.0 || point.value > 1.0)
    {
        return Err(ApplyError::OutOfRange {
            what: "an automation point".to_owned(),
            detail: format!("{}, and a lane runs 0.0 to 1.0", bad.value),
        });
    }
    if let Some(bad) = points
        .iter()
        .find(|point| !point.curve.is_finite() || point.curve.abs() > crate::automation::MAX_CURVE)
    {
        return Err(ApplyError::OutOfRange {
            what: "a curve handle".to_owned(),
            detail: format!(
                "{}, and a handle bends at most {}",
                bad.curve,
                crate::automation::MAX_CURVE
            ),
        });
    }
    Ok(())
}

/// ⛔ **A comp is sorted, non-overlapping and never empty-spanned.**
///
/// ⛔ Two regions covering one tick are two answers to what a producer hears
/// there, and `takes::comp_at` binary-searches this list — an unsorted comp
/// makes it answer wrongly for the rest of the session.
fn check_comp(regions: &[crate::takes::CompRegion]) -> Result<(), ApplyError> {
    if regions.len() > crate::takes::MAX_COMP_REGIONS {
        return Err(ApplyError::OutOfRange {
            what: "a comp".to_owned(),
            detail: format!(
                "{} regions, and a comp holds at most {}",
                regions.len(),
                crate::takes::MAX_COMP_REGIONS
            ),
        });
    }
    if let Some(bad) = regions
        .iter()
        .find(|region| region.to_tick <= region.from_tick)
    {
        return Err(ApplyError::OutOfRange {
            what: "a comp region".to_owned(),
            detail: format!(
                "it runs from {} to {}, which is nothing",
                bad.from_tick, bad.to_tick
            ),
        });
    }
    if let Some(bad) = regions
        .iter()
        .find(|region| region.lane >= crate::takes::MAX_TAKE_LANES)
    {
        return Err(ApplyError::OutOfRange {
            what: "a comp region".to_owned(),
            detail: format!(
                "lane {}, and a track has {} of them",
                bad.lane,
                crate::takes::MAX_TAKE_LANES
            ),
        });
    }
    if regions
        .windows(2)
        .any(|pair| pair[1].from_tick < pair[0].to_tick)
    {
        return Err(ApplyError::OutOfRange {
            what: "a comp".to_owned(),
            detail: "its regions are out of order or overlap".to_owned(),
        });
    }
    Ok(())
}

/// ⛔ **A kit's lanes are one per pitch, in pitch order.**
///
/// ⛔ **Two entries for one pitch is a lane with two answers** to "is this
/// muted" — and whichever a reader happened to find first would be the one that
/// won. Sorted for the same reason a controller lane is: two peers who add two
/// lanes in either order must end up with the same file.
fn check_drum_lanes(lanes: &[crate::track::DrumLane]) -> Result<(), ApplyError> {
    if lanes.len() > MAX_DRUM_LANES {
        return Err(ApplyError::OutOfRange {
            what: "the kit's lanes".to_owned(),
            detail: format!(
                "{} lanes, and a kit holds at most {MAX_DRUM_LANES}",
                lanes.len()
            ),
        });
    }
    if lanes.windows(2).any(|pair| pair[0].pitch >= pair[1].pitch) {
        return Err(ApplyError::OutOfRange {
            what: "the kit's lanes".to_owned(),
            detail: "they are not in pitch order, or two of them are the same pitch".to_owned(),
        });
    }
    if let Some(bad) = lanes
        .iter()
        .find(|lane| lane.name.chars().count() > MAX_LANE_NAME)
    {
        return Err(ApplyError::OutOfRange {
            what: "a lane's name".to_owned(),
            detail: format!(
                "{} characters, and a lane name holds at most {MAX_LANE_NAME}",
                bad.name.chars().count()
            ),
        });
    }
    Ok(())
}

/// ⛔ **The most lanes one kit may carry.**
///
/// ⚠ 128, because a lane is a MIDI pitch and there are 128 of them. It is a
/// guard against a hostile file rather than a product limit: a `.wavelyne`
/// declaring a million lanes is a drum grid nobody can draw.
pub const MAX_DRUM_LANES: usize = 128;

/// The most characters a lane's name may hold.
///
/// ⚠ A drum grid draws the name in a row header a few centimetres wide, and
/// a `.wavelyne` is untrusted input — see `check_name`.
pub const MAX_LANE_NAME: usize = 64;

fn check_gain_points(points: &[crate::clip::GainPoint]) -> Result<(), ApplyError> {
    if points.len() > MAX_GAIN_POINTS {
        return Err(ApplyError::OutOfRange {
            what: "the gain envelope".to_owned(),
            detail: format!(
                "{} points, and an envelope holds at most {MAX_GAIN_POINTS}",
                points.len()
            ),
        });
    }
    // ⛔ **In tick order**, for the reason a controller lane is: the renderer
    // walks it forwards and would otherwise read the wrong value and stop early.
    if points.windows(2).any(|pair| pair[0].tick > pair[1].tick) {
        return Err(ApplyError::OutOfRange {
            what: "the gain envelope".to_owned(),
            detail: "its points are not in tick order".to_owned(),
        });
    }
    if let Some(bad) = points
        .iter()
        .find(|point| !point.gain.is_finite() || point.gain < 0.0 || point.gain > 1.0)
    {
        return Err(ApplyError::OutOfRange {
            what: "a gain point".to_owned(),
            detail: format!("{}, and an envelope runs 0.0 to 1.0", bad.gain),
        });
    }
    Ok(())
}

/// ⛔ **The most points one controller lane may carry.**
///
/// ⚠ A `.wavelyne` is untrusted input. A lane of ten million points is a file
/// that makes the editor unusable and the scheduler slow, and the bound has to
/// be a number rather than a hope. ⚠ Sixteen thousand is about one point per
/// tick over four bars at 960 PPQ — far past any curve a hand can draw.
pub const MAX_CC_POINTS: usize = 16_384;

/// ⛔ **Is this controller lane one the model will accept?**
fn check_cc_lane(controller: u8, lane: &crate::source::CcLane) -> Result<(), ApplyError> {
    check_identity(
        u64::from(controller),
        u64::from(lane.controller),
        "controller lane",
    )?;
    if controller > 127 {
        return Err(ApplyError::OutOfRange {
            what: "the controller number".to_owned(),
            detail: format!("{controller}, and MIDI controllers run 0 to 127"),
        });
    }
    if lane.points.len() > MAX_CC_POINTS {
        return Err(ApplyError::OutOfRange {
            what: "the controller lane".to_owned(),
            detail: format!(
                "{} points, and a lane holds at most {MAX_CC_POINTS}",
                lane.points.len()
            ),
        });
    }
    // ⛔ **In tick order, and that is not tidiness.** The scheduler walks a
    // lane forwards and stops at the first point past the playhead; an
    // unsorted lane would make it emit the wrong value and then stop early.
    if lane
        .points
        .windows(2)
        .any(|pair| pair[0].tick > pair[1].tick)
    {
        return Err(ApplyError::OutOfRange {
            what: "the controller lane".to_owned(),
            detail: "its points are not in tick order".to_owned(),
        });
    }
    if let Some(bad) = lane.points.iter().find(|point| point.value > 127) {
        return Err(ApplyError::OutOfRange {
            what: "a controller value".to_owned(),
            detail: format!("{}, and a controller runs 0 to 127", bad.value),
        });
    }
    Ok(())
}

// ── Field-level validation and writing ──────────────────────────────────────

fn value_name(value: &Value) -> &'static str {
    match value {
        Value::Absent => "nothing",
        Value::Bool(_) => "a flag",
        Value::Int(_) => "a whole number",
        Value::Real(_) => "a real",
        Value::Text(_) => "text",
        Value::Ticks(_) => "a tick position",
        Value::Track(_) => "a track",
        Value::Pattern(_) => "a pattern",
        Value::Clip(_) => "a clip",
        Value::Note(_) => "a note",
        Value::CcLane(_) => "a controller lane",
        Value::DrumLane(_) => "a drum lane",
        Value::Automation(_) => "an automation lane",
        Value::Comp(_) => "a comp",
        Value::Kata(_) => "an automation shape",
        Value::Lyrics(_) => "a lyric track",
        Value::Branch(_) => "a branch",
        Value::MidiSource(_) => "a pattern",
        Value::AudioSource(_) => "a set of samples",
        Value::TrackOrder(_) => "a track order",
        Value::TempoMap(_) => "a tempo map",
        Value::TimeSigMap(_) => "a time-signature map",
        Value::Markers(_) => "a set of markers",
        Value::Settings(_) => "a settings block",
        Value::Chain(_) => "a device chain",
    }
}

fn wrong(target: &str, value: &Value) -> ApplyError {
    ApplyError::WrongValue {
        target: target.to_owned(),
        value: value_name(value).to_owned(),
    }
}

/// ⛔ Untrusted input. See [`MAX_NAME_LEN`].
fn check_name(name: &str) -> Result<(), ApplyError> {
    if name.len() > MAX_NAME_LEN {
        return Err(ApplyError::OutOfRange {
            what: "a name".to_owned(),
            detail: format!("{} bytes, and the limit is {MAX_NAME_LEN}", name.len()),
        });
    }
    Ok(())
}

/// ⛔ Non-finite reals are refused everywhere.
///
/// ⚠ A `NaN` gain is not merely wrong, it is *unequal to itself* — so an undo
/// comparing `before` to `after` would never see them as the same value, and a
/// mixer multiplying by it silences the whole master for the rest of the
/// session with nothing in any log.
fn check_finite(what: &str, value: f64) -> Result<(), ApplyError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(ApplyError::OutOfRange {
            what: what.to_owned(),
            detail: "not a finite number".to_owned(),
        })
    }
}

fn check_gain(gain_db: f32) -> Result<(), ApplyError> {
    check_finite("a gain", f64::from(gain_db))?;
    if (MIN_GAIN_DB..=MAX_GAIN_DB).contains(&gain_db) {
        Ok(())
    } else {
        Err(ApplyError::OutOfRange {
            what: "a gain".to_owned(),
            detail: format!("{gain_db} dB, and the range is {MIN_GAIN_DB}..={MAX_GAIN_DB}"),
        })
    }
}

fn check_pan(pan: f32) -> Result<(), ApplyError> {
    check_finite("a pan", f64::from(pan))?;
    if (-1.0..=1.0).contains(&pan) {
        Ok(())
    } else {
        Err(ApplyError::OutOfRange {
            what: "a pan".to_owned(),
            detail: format!("{pan}, and the range is -1.0..=1.0"),
        })
    }
}

/// ⛔ A span whose end overflows is refused rather than saturated.
///
/// ⚠ Saturating here would silently move the end of somebody's clip to the end
/// of representable time. The Phase Gate 2 lesson was that a saturating fix
/// which misses one increment is worse than the panic it replaced; refusing the
/// value at the boundary is what stops the question arising downstream.
fn check_span(start: u64, length: u64, what: &str) -> Result<(), ApplyError> {
    if length == 0 {
        return Err(ApplyError::OutOfRange {
            what: what.to_owned(),
            detail: "zero length".to_owned(),
        });
    }
    if start.checked_add(length).is_none() {
        return Err(ApplyError::OutOfRange {
            what: what.to_owned(),
            detail: "the end of it would overflow".to_owned(),
        });
    }
    Ok(())
}

fn check_note(note: &Note) -> Result<(), ApplyError> {
    check_span(note.start_tick, note.length_ticks, "note")?;
    if note.pitch > 127 {
        return Err(ApplyError::OutOfRange {
            what: "a pitch".to_owned(),
            detail: format!("{}, and MIDI stops at 127", note.pitch),
        });
    }
    if note.velocity == 0 || note.velocity > 127 {
        return Err(ApplyError::OutOfRange {
            what: "a velocity".to_owned(),
            detail: format!("{}, and the range is 1..=127", note.velocity),
        });
    }
    if note.release_velocity > 127 {
        return Err(ApplyError::OutOfRange {
            what: "a release velocity".to_owned(),
            detail: format!("{}, and MIDI stops at 127", note.release_velocity),
        });
    }
    if note.channel > 15 {
        return Err(ApplyError::OutOfRange {
            what: "a MIDI channel".to_owned(),
            detail: format!("{}, and there are sixteen", note.channel),
        });
    }
    // ⛔⛔ **B5-2's ARM, AND `project.rs` ALREADY WARNS WHY THIS MATTERS.** ▶ A
    // missing validation arm is not a build failure — it compiles cleanly and
    // refuses every edit at runtime, which was proved this phase by deleting
    // the pattern arm and watching it happen. ⚠ A chance above 100 is a
    // percentage that is not one, and it would arrive from a peer or a file.
    if note.chance > crate::source::FULL_CHANCE {
        return Err(ApplyError::OutOfRange {
            what: "a chance".to_owned(),
            detail: format!("{}, and a percentage stops at 100", note.chance),
        });
    }
    // ⛔ **B5-3's arm.** ⚠ 127 rather than 126: the deviation is applied and
    // then CLAMPED into 1..=127, so the widest honest window is the whole
    // range. A tighter bound here would refuse a file that means "anything".
    if note.velocity_deviation > 127 {
        return Err(ApplyError::OutOfRange {
            what: "a velocity deviation".to_owned(),
            detail: format!("{}, and the range is 0..=127", note.velocity_deviation),
        });
    }
    Ok(())
}

fn check_project_field(field: ProjectField, value: &Value) -> Result<(), ApplyError> {
    match (field, value) {
        (ProjectField::Name, Value::Text(name)) => check_name(name),
        // ⚠ The same range the tracks get, and through the same two functions —
        // a master that could hold a `NaN` gain silences the whole session for
        // the rest of it with nothing in any log. See `check_finite`.
        (ProjectField::MasterGainDb, Value::Real(gain)) => check_gain(*gain as f32),
        (ProjectField::MasterPan, Value::Real(pan)) => check_pan(*pan as f32),
        (ProjectField::Tempo, Value::Real(bpm)) => {
            check_finite("a tempo", *bpm)?;
            if (MIN_TEMPO..=MAX_TEMPO).contains(bpm) {
                Ok(())
            } else {
                Err(ApplyError::OutOfRange {
                    what: "a tempo".to_owned(),
                    detail: format!("{bpm} BPM, and the range is {MIN_TEMPO}..={MAX_TEMPO}"),
                })
            }
        }
        (ProjectField::LoopStart | ProjectField::LoopEnd, Value::Ticks(_))
        | (ProjectField::LoopEnabled, Value::Bool(_))
        | (ProjectField::TimeSigMap, Value::TimeSigMap(_))
        | (ProjectField::Settings, Value::Settings(_))
        | (ProjectField::TrackOrder, Value::TrackOrder(_)) => Ok(()),
        (ProjectField::TempoMap, Value::TempoMap(map)) => {
            // ⛔ Every mark, not just the first. A tempo map is untrusted input
            // like anything else that arrives in a file.
            for mark in map {
                check_finite("a tempo", mark.bpm)?;
                if !(MIN_TEMPO..=MAX_TEMPO).contains(&mark.bpm) {
                    return Err(ApplyError::OutOfRange {
                        what: "a tempo".to_owned(),
                        detail: format!(
                            "{} BPM, and the range is {MIN_TEMPO}..={MAX_TEMPO}",
                            mark.bpm
                        ),
                    });
                }
            }
            Ok(())
        }
        (ProjectField::Markers, Value::Markers(markers)) => {
            for marker in markers {
                check_name(&marker.name)?;
            }
            Ok(())
        }
        (ProjectField::MasterChain, Value::Chain(chain)) => {
            if chain.is_valid() {
                Ok(())
            } else {
                Err(ApplyError::InvalidChain(TrackId::nil()))
            }
        }
        (field, value) => Err(wrong(&format!("{field:?}"), value)),
    }
}

fn check_track_field(field: TrackField, value: &Value) -> Result<(), ApplyError> {
    match (field, value) {
        (TrackField::Name, Value::Text(name)) => check_name(name),
        // ⛔ **The mode's own wire name, and only one of them.** A `.wavelyne` is
        // untrusted input: an unknown mode would be dropped silently by the
        // writer, leaving the track in whatever mode it was in while the file
        // says otherwise — a setting that reads one way and behaves another.
        (TrackField::AutomationMode, Value::Text(mode)) => {
            if serde_json::from_value::<crate::automation::AutomationMode>(
                serde_json::Value::String(mode.clone()),
            )
            .is_ok()
            {
                Ok(())
            } else {
                Err(ApplyError::OutOfRange {
                    what: "an automation mode".to_owned(),
                    detail: format!("{mode} is not one of them"),
                })
            }
        }
        // ⚠ No `check_finite` here: `check_gain` and `check_pan` open with it,
        // and a non-finite `f64` casts to a non-finite `f32`.
        (TrackField::GainDb, Value::Real(gain)) => check_gain(*gain as f32),
        (TrackField::Pan, Value::Real(pan)) => check_pan(*pan as f32),
        (TrackField::Color | TrackField::Height, Value::Int(_))
        | (
            TrackField::Muted
            | TrackField::Soloed
            | TrackField::Armed
            | TrackField::Monitor
            | TrackField::Frozen
            | TrackField::DrumKit,
            Value::Bool(_),
        ) => Ok(()),
        (TrackField::Comp, Value::Comp(regions)) => check_comp(regions),
        // ⛔ Bounded, because it reaches past the seam it sits on: a crossfade
        // longer than the region it joins would duck a neighbour a producer
        // never touched.
        (TrackField::CompCrossfade, Value::Ticks(ticks)) => {
            if *ticks > crate::takes::MAX_COMP_CROSSFADE {
                return Err(ApplyError::OutOfRange {
                    what: "a comp crossfade".to_owned(),
                    detail: format!(
                        "{ticks} ticks, and a seam takes at most {}",
                        crate::takes::MAX_COMP_CROSSFADE
                    ),
                });
            }
            Ok(())
        }
        (field, value) => Err(wrong(&format!("{field:?}"), value)),
    }
}

fn check_clip_field(clip: &Clip, field: ClipField, value: &Value) -> Result<(), ApplyError> {
    match (field, value) {
        (ClipField::Name, Value::Text(name)) => check_name(name),
        (ClipField::StartTick, Value::Ticks(start)) => {
            check_span(*start, clip.length_ticks, "clip")
        }
        (ClipField::LengthTicks, Value::Ticks(length)) => {
            check_span(clip.start_tick, *length, "clip")
        }
        (ClipField::ContentOffsetTicks, Value::Ticks(_)) => Ok(()),
        (ClipField::GainDb, Value::Real(gain)) => check_gain(*gain as f32),
        (ClipField::TransposeSemis, Value::Int(semis)) => {
            if (-127..=127).contains(semis) {
                Ok(())
            } else {
                Err(ApplyError::OutOfRange {
                    what: "a transposition".to_owned(),
                    detail: format!("{semis} semitones, and the range is -127..=127"),
                })
            }
        }
        (ClipField::Muted | ClipField::LoopEnabled, Value::Bool(_)) => Ok(()),
        // ⛔ A `.wavelyne` is untrusted input, and a lane is a ROW a producer has
        // to be able to reach. One past the bound is a take nothing can draw and
        // nothing can comp away from.
        (ClipField::TakeLane, Value::Int(lane)) => {
            if *lane < 0 || *lane >= i64::from(crate::takes::MAX_TAKE_LANES) {
                return Err(ApplyError::OutOfRange {
                    what: "a take lane".to_owned(),
                    detail: format!(
                        "{lane}, and a track has {} of them",
                        crate::takes::MAX_TAKE_LANES
                    ),
                });
            }
            Ok(())
        }
        (field, value) => Err(wrong(&format!("{field:?}"), value)),
    }
}

fn check_midi_source_field(field: MidiSourceField, value: &Value) -> Result<(), ApplyError> {
    match (field, value) {
        (MidiSourceField::Name, Value::Text(name)) => check_name(name),
        (MidiSourceField::LengthTicks, Value::Ticks(length)) => {
            if *length == 0 {
                Err(ApplyError::OutOfRange {
                    what: "a pattern length".to_owned(),
                    detail: "zero".to_owned(),
                })
            } else {
                Ok(())
            }
        }
        (field, value) => Err(wrong(&format!("{field:?}"), value)),
    }
}

fn check_note_field(note: &Note, field: NoteField, value: &Value) -> Result<(), ApplyError> {
    let mut candidate = note.clone();
    match (field, value) {
        (NoteField::StartTick, Value::Ticks(start)) => candidate.start_tick = *start,
        (NoteField::LengthTicks, Value::Ticks(length)) => candidate.length_ticks = *length,
        (NoteField::Pitch, Value::Int(pitch)) => {
            candidate.pitch = u8::try_from(*pitch).map_err(|_| ApplyError::OutOfRange {
                what: "a pitch".to_owned(),
                detail: format!("{pitch}, and MIDI stops at 127"),
            })?;
        }
        (NoteField::Velocity, Value::Int(velocity)) => {
            candidate.velocity = u8::try_from(*velocity).map_err(|_| ApplyError::OutOfRange {
                what: "a velocity".to_owned(),
                detail: format!("{velocity}, and the range is 1..=127"),
            })?;
        }
        (NoteField::Channel, Value::Int(channel)) => {
            candidate.channel = u8::try_from(*channel).map_err(|_| ApplyError::OutOfRange {
                what: "a MIDI channel".to_owned(),
                detail: format!("{channel}, and there are sixteen"),
            })?;
        }
        (NoteField::Chance, Value::Int(chance)) => {
            candidate.chance = u8::try_from(*chance).map_err(|_| ApplyError::OutOfRange {
                what: "a chance".to_owned(),
                detail: format!("{chance}, and a percentage stops at 100"),
            })?;
        }
        (NoteField::VelocityDeviation, Value::Int(spread)) => {
            candidate.velocity_deviation =
                u8::try_from(*spread).map_err(|_| ApplyError::OutOfRange {
                    what: "a velocity deviation".to_owned(),
                    detail: format!("{spread}, and the range is 0..=127"),
                })?;
        }
        (field, value) => return Err(wrong(&format!("{field:?}"), value)),
    }
    // ⚠ Checked as a whole note rather than field by field, so a length change
    // that would overflow against the existing start is caught here rather than
    // by the scheduler.
    check_note(&candidate)
}

fn write_track_field(track: &mut Track, field: TrackField, after: &Value) -> Value {
    match field {
        TrackField::Name => {
            let previous = std::mem::take(&mut track.name);
            if let Some(text) = after.as_text() {
                track.name = text.to_owned();
            }
            Value::Text(previous)
        }
        TrackField::Color => {
            let previous = track.color;
            if let Some(color) = after.as_int() {
                track.color = color as u32;
            }
            Value::Int(i64::from(previous))
        }
        TrackField::Height => {
            let previous = track.height;
            if let Some(height) = after.as_int() {
                track.height = height as u32;
            }
            Value::Int(i64::from(previous))
        }
        TrackField::GainDb => {
            let previous = track.gain_db;
            if let Some(gain) = after.as_real() {
                track.gain_db = gain as f32;
            }
            Value::Real(f64::from(previous))
        }
        TrackField::Pan => {
            let previous = track.pan;
            if let Some(pan) = after.as_real() {
                track.pan = pan as f32;
            }
            Value::Real(f64::from(previous))
        }
        TrackField::Muted => flag(&mut track.muted, after),
        TrackField::Soloed => flag(&mut track.soloed, after),
        TrackField::Armed => flag(&mut track.armed, after),
        TrackField::Monitor => flag(&mut track.monitor, after),
        TrackField::Frozen => flag(&mut track.frozen, after),
        TrackField::DrumKit => flag(&mut track.drum_kit, after),
        TrackField::Comp => {
            let previous = std::mem::take(&mut track.comp);
            if let Value::Comp(regions) = after {
                track.comp.clone_from(regions);
            }
            Value::Comp(previous)
        }
        TrackField::CompCrossfade => {
            let previous = track.comp_crossfade_ticks;
            // ⚠ `as_ticks`, not `as_int`: this arrives as a `Value::Ticks` and
            // `as_int` answers `None` for one. It wrote nothing, silently, and
            // the test caught it.
            if let Some(ticks) = after.as_ticks() {
                track.comp_crossfade_ticks = ticks;
            }
            Value::Ticks(previous)
        }
        TrackField::AutomationMode => {
            let previous = track.automation_mode;
            // ⚠ Through the wire name rather than an index, so a mode added
            // later cannot silently become a different one.
            if let Some(text) = after.as_text() {
                if let Ok(mode) = serde_json::from_value::<crate::automation::AutomationMode>(
                    serde_json::Value::String(text.to_owned()),
                ) {
                    track.automation_mode = mode;
                }
            }
            Value::Text(
                serde_json::to_value(previous)
                    .ok()
                    .and_then(|value| value.as_str().map(str::to_owned))
                    .unwrap_or_default(),
            )
        }
    }
}

fn write_clip_field(clip: &mut Clip, field: ClipField, after: &Value) -> Value {
    match field {
        ClipField::Name => {
            let previous = std::mem::take(&mut clip.name);
            if let Some(text) = after.as_text() {
                clip.name = text.to_owned();
            }
            Value::Text(previous)
        }
        ClipField::StartTick => ticks(&mut clip.start_tick, after),
        ClipField::LengthTicks => ticks(&mut clip.length_ticks, after),
        ClipField::ContentOffsetTicks => ticks(&mut clip.content_offset_ticks, after),
        ClipField::GainDb => {
            let previous = clip.gain_db;
            if let Some(gain) = after.as_real() {
                clip.gain_db = gain as f32;
            }
            Value::Real(f64::from(previous))
        }
        ClipField::Muted => flag(&mut clip.muted, after),
        ClipField::LoopEnabled => flag(&mut clip.loop_enabled, after),
        ClipField::TakeLane => {
            let previous = clip.take_lane;
            if let Some(lane) = after.as_int() {
                clip.take_lane = u32::try_from(lane).unwrap_or(0);
            }
            Value::Int(i64::from(previous))
        }
        ClipField::TransposeSemis => {
            let previous = clip.content.transpose_semis();
            if let Some(semis) = after.as_int() {
                let semis = semis as i8;
                match &mut clip.content {
                    ClipContent::Audio {
                        transpose_semis, ..
                    }
                    | ClipContent::Midi {
                        transpose_semis, ..
                    } => *transpose_semis = semis,
                    // ⚠ Nothing to transpose yet. Ignored rather than refused,
                    // for the same reason `set_param` ignores an index it does
                    // not have: it can arrive from a file another version wrote.
                    ClipContent::Blank => {}
                }
            }
            Value::Int(i64::from(previous))
        }
    }
}

fn write_note_field(note: &mut Note, field: NoteField, after: &Value) -> Value {
    match field {
        NoteField::StartTick => ticks(&mut note.start_tick, after),
        NoteField::LengthTicks => ticks(&mut note.length_ticks, after),
        NoteField::Pitch => byte(&mut note.pitch, after),
        NoteField::Velocity => byte(&mut note.velocity, after),
        NoteField::Channel => byte(&mut note.channel, after),
        NoteField::Chance => byte(&mut note.chance, after),
        NoteField::VelocityDeviation => byte(&mut note.velocity_deviation, after),
    }
}

fn flag(slot: &mut bool, after: &Value) -> Value {
    let previous = *slot;
    if let Some(value) = after.as_bool() {
        *slot = value;
    }
    Value::Bool(previous)
}

fn ticks(slot: &mut u64, after: &Value) -> Value {
    let previous = *slot;
    if let Some(value) = after.as_ticks() {
        *slot = value;
    }
    Value::Ticks(previous)
}

fn byte(slot: &mut u8, after: &Value) -> Value {
    let previous = *slot;
    if let Some(value) = after.as_int() {
        if let Ok(value) = u8::try_from(value) {
            *slot = value;
        }
    }
    Value::Int(i64::from(previous))
}

/// ⛔ **How Takeover resolves a clip to its track** — TASK-112.
///
/// ⚠ A trait implementation rather than a method the validator calls directly,
/// so `Sync` keeps knowing nothing about the project model — and so a gate can
/// hand the check a two-line map instead of building an arrangement.
impl crate::takeover::TrackLookup for Project {
    fn track_of_clip(&self, clip: crate::id::ClipId) -> Option<crate::id::TrackId> {
        self.clip(clip).map(|clip| clip.track_id)
    }
}

/// ⛔ **Where a clip sits, for TASK-114's turn windows.**
///
/// ⚠ Beside `TrackLookup` and for the same reason. ▶ `clips` is one flat map, so
/// this is a lookup rather than a walk of the arrangement.
impl crate::kumite::ClipSpans for Project {
    fn span_of_clip(&self, clip: crate::id::ClipId) -> Option<(u64, u64)> {
        // ⚠ `end_tick()` rather than the sum: it saturates, and a stored clip's
        // bounds are checked by `Project::check` — but this is read from the
        // permission path, and a permission that can panic is not one.
        self.clip(clip)
            .map(|clip| (clip.start_tick, clip.end_tick()))
    }
}

#[cfg(test)]
mod identity_tests {
    use super::*;
    use crate::id::AuthorId;
    use crate::op::{Edit, OpKind, Operation};
    use crate::track::{Track, TrackKind};

    /// ⛔ **An entity keyed under an id it does not carry is unaddressable.**
    ///
    /// Nothing in Wavelyne's own code can produce one — every builder derives the
    /// target from the value — but the operation log inside a `.wavelyne` is
    /// untrusted, and a hostile file could. The result would be a track that
    /// draws, plays, and that no later operation can touch, because every
    /// operation addresses by the id the entity carries.
    #[test]
    fn a_track_filed_under_an_id_it_does_not_carry_is_refused() {
        let author = AuthorId::new();
        let mut project = Project::new(author, "Hostile", 0);

        let track = Track::new(TrackKind::Audio, "Impostor");
        let elsewhere = TrackId::new();
        assert_ne!(track.id, elsewhere);

        let operation = Operation::new(
            author,
            1,
            OpKind::AddTrack,
            vec![Edit::new(
                Target::Track { id: elsewhere },
                Value::Absent,
                Value::Track(Box::new(track)),
            )],
            0,
        );

        assert!(project.apply(&operation).is_err());
        assert_eq!(project.track_count(), 0, "and nothing was written");
    }

    #[test]
    fn a_clip_gain_that_is_not_a_number_is_refused() {
        // ⚠ The whole-clip arm did not check the gain, while the whole-track arm
        // did. Nothing reads `Clip::gain_db` until Phase 4 wires clips to the
        // mixer — which is exactly why it is closed now.
        let author = AuthorId::new();
        let mut project = Project::new(author, "Hostile", 0);

        let source = crate::source::MidiSource::empty("Verse", 3840);
        let source_id = source.id;
        project
            .commit(crate::ops::add_midi_source(source), 1)
            .unwrap();
        let track = Track::new(TrackKind::Midi, "Drums");
        let track_id = track.id;
        project.commit(crate::ops::add_track(track), 2).unwrap();

        let clip = Clip {
            id: ClipId::new(),
            track_id,
            start_tick: 0,
            length_ticks: 3840,
            content_offset_ticks: 0,
            loop_enabled: false,
            fade_in: crate::clip::Fade::default(),
            fade_out: crate::clip::Fade::default(),
            gain_db: f32::NAN,
            color: None,
            name: "Nasty".to_owned(),
            muted: false,
            gain_points: Vec::new(),
            dc_offset: 0.0,
            take_lane: 0,
            lyric_snapshot: None,
            content: ClipContent::Midi {
                source_id,
                transpose_semis: 0,
            },
        };

        let operation = Operation::new(
            author,
            3,
            OpKind::AddClip,
            vec![Edit::new(
                Target::Clip { id: clip.id },
                Value::Absent,
                Value::Clip(Box::new(clip)),
            )],
            0,
        );

        assert!(project.apply(&operation).is_err());
        assert_eq!(project.clip_count(), 0);
    }
}
