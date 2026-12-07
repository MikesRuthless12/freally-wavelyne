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
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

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
use crate::takeover::Mend;
use crate::track::{DeviceChain, Track};

// ⛔ CRPA14/IPA5 — a project that arrives WHOLE is checked like an operation.
mod whole;
pub(crate) use whole::sort_marks;

// ⛔⛔ 2026-11-14 — an old project's lanes on a widened control, read across once.
mod lane_ranges;
pub use lane_ranges::LanesRead;

// ⛔⛔ TASK-437S — the arrangements and the launcher's scenes, inside `apply`.
mod timelines;
pub use timelines::MAX_SCENES;

// ⛔ S-1 — what a peer's removal of samples costs, counted.
#[cfg(test)]
mod removal_cost;

// ⛔ S-3 — what a peer's whole writes cost the one-device-one-place check.
#[cfg(test)]
mod whole_write_cost;

/// Ticks per quarter note. ⛔ Fixed for the life of the format.
pub const PPQ: u32 = 960;

/// The schema this build reads and writes.
///
/// ⛔ **A project written by a newer Wavelyne refuses to open, names both
/// versions, and never silently drops fields it does not understand** — FR-010
/// and `prd.md` § 12.
pub const SCHEMA_VERSION: u32 = 1;

/// ⛔⛔ **THE VERSION OF THE WIDENED-CONTROLS TABLE THIS BUILD WRITES LANES AT** — the owner's
/// answer of 2026-11-14 (TASK-620's second table): *"Widen, migrate the lanes"*.
///
/// ▶ A lane on a stock device's control is a fraction of that control's travel
/// ([`crate::automation`]), so a control whose range grew plays an old lane somewhere else.
/// `wavelyne_dsp::widened` is every such control and how its lanes read across;
/// [`Project::lane_ranges`] is the version a project's lanes were written at, and
/// [`Project::migrate_lanes`] brings them to this one, once. ⚠ The same number as
/// `wavelyne_dsp::widened::VERSION` — this crate depends on nothing internal, so
/// `wavelyne-app`'s `the_project_s_lane_version_is_the_table_s` holds the two together.
pub const LANE_RANGES: u32 = 2;

/// The slowest tempo a project may hold.
pub const MIN_TEMPO: f64 = 5.0;
/// The fastest tempo a project may hold.
pub const MAX_TEMPO: f64 = 999.0;

/// ⛔ **The most marks one tempo map may hold** — IPA5, RC review of
/// 2026-09-24.
///
/// ▶ The map had no bound at all, and the transport walks it on the audio
/// thread: a hostile file or peer carrying a million marks was a walk of a
/// million per block. ⚠ Sixteen thousand is a tempo change every quarter note
/// for an hour at 256 BPM — far past anything a hand draws — and it is a number
/// rather than a hope, the rule `MAX_CC_POINTS` follows.
pub const MAX_TEMPO_MARKS: usize = 16_384;

/// ⛔ **The most marks one time-signature map may hold**, for the tempo map's
/// reason: every bar-counting routine downstream walks it.
pub const MAX_TIME_SIG_MARKS: usize = 16_384;

/// ⛔ **The most sends one track may carry** — CRPA14.
///
/// ⚠ A bound against untrusted input, not a product limit: every send is a
/// node edge in the render plan, and a whole-track value from a file or a peer
/// is the one place a list of them arrives in one piece.
pub const MAX_SENDS: usize = 256;

/// ⛔ **The longest track order a write may carry** — CRPA2.
///
/// ⚠ The write arm now drops ids that are not tracks rather than refusing the
/// order (see `Project::write_project_field`), so the list's length is no
/// longer bounded by the track count — and anything arriving whole from a peer
/// needs a number on it.
pub const MAX_TRACK_ORDER: usize = 65_536;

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
    /// ⛔ **What the transport does when it gets here** — TASK-437S.
    ///
    /// ⚠ Not written when it is [`MarkerAction::None`], and `serde(default)`,
    /// so a `.wavelyne` written before it — and every marker that is only a
    /// label — is the same bytes it always was. Optional on the page's side, so
    /// a marker built as `{ tick, name, color }` still type-checks.
    #[serde(default, skip_serializing_if = "MarkerAction::is_none")]
    #[ts(as = "Option<MarkerAction>", optional)]
    pub action: MarkerAction,
}

/// ⛔⛔ **WHAT A TIME MARKER DOES TO THE PLAYHEAD** — TASK-437S.
///
/// ▶ The transport reads these through `wavelyne_app::timing::timing_of`; a
/// take never acts on one, and the loop brace wins while the playhead is
/// inside it (see `wavelyne_audio::transport::MarkerMap`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum MarkerAction {
    /// A label, and nothing else. ⚠ The default.
    #[default]
    None,
    /// Play pressed at the song's start begins here instead. The earliest one
    /// wins.
    Start,
    /// Reaching the next marker — or the song's end, after the last — goes
    /// back to this one, seamlessly, as the loop brace does.
    Loop,
    /// Reaching this marker goes on to the next one. Nothing after it, no jump.
    Skip,
    /// Reaching this marker stops the transport on it — unless a loop goes
    /// back from the same tick, which wins.
    Pause,
}

impl MarkerAction {
    /// Is this marker only a label?
    #[must_use]
    pub const fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }
}

/// ⛔⛔ **CLIPS THAT MOVE, MUTE AND DELETE AS ONE** — TASK-437S (FL Studio's playlist *group*,
/// by function). A press on any of them selects them all; the page does the rest with the
/// selection it already moves, mutes and deletes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ClipGroup {
    /// The clips in it. ⚠ A clip deleted since is simply no longer found.
    pub clips: Vec<ClipId>,
}

/// ⚠ The most clip groups a project may carry, and the most clips one may hold — a bound
/// against a hostile file, not a product rule.
pub const MAX_CLIP_GROUPS: usize = 4_096;
/// See [`MAX_CLIP_GROUPS`].
pub const MAX_GROUP_CLIPS: usize = 4_096;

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
    /// ⛔ **What the launcher does once this scene has played
    /// [`Self::follow_bars`] bars** — TASK-437S's follow actions. ⚠
    /// `serde(default)`: a scene saved before them follows nothing.
    #[serde(default)]
    pub follow: FollowAction,
    /// After how many bars, [`MIN_FOLLOW_BARS`]–[`MAX_FOLLOW_BARS`]. ⚠ One for a
    /// scene saved before them.
    #[serde(default = "one_follow_bar")]
    pub follow_bars: u32,
}

/// ⛔ **What a launched scene does after its bars** — TASK-437S (FL Studio's
/// performance mode and a session view's follow actions, by function).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum FollowAction {
    /// It plays on.
    #[default]
    None,
    /// The scene below it launches (after the last, the first).
    Next,
    /// The scene above it launches (before the first, the last).
    Previous,
    /// The first scene launches.
    First,
    /// Another scene, chosen at random, launches.
    Any,
    /// Every track stops.
    Stop,
}

/// The fewest bars a follow action waits.
pub const MIN_FOLLOW_BARS: u32 = 1;
/// The most bars a follow action waits.
pub const MAX_FOLLOW_BARS: u32 = 64;

/// [`Scene::follow_bars`]' default — a named function, as `serde(default = …)`
/// takes a path.
const fn one_follow_bar() -> u32 {
    MIN_FOLLOW_BARS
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
    /// `Wavelyne Arpeggiator`, `Wavelyne Velocity`, `Wavelyne Randomizer`, `Wavelyne Humanizer`, `Wavelyne Phrase Mutate`, `Wavelyne Fill Builder` — call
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
    /// ⛔⛔ **WHICH VIEW THE MIXER SHOWS: FULL OR SIMPLE** — TASK-866 (the owner,
    /// 2026-11-14: *"complex & simple view of mixer - everything (knobs and view
    /// meter), or just faders and regular meters"*).
    ///
    /// ⚠ **The project's, not the machine's**: a mix in progress is opened on
    /// its full strips and a sketch on its faders, whichever the producer left
    /// each on. Written like the snap mode beside it — one settings write, one
    /// undo press — and for the snap mode's reasons a **token**: one of
    /// [`MIXER_VIEWS`]. ⚠ `serde(default)`: a `.wavelyne` written before this
    /// opens with the empty string, which is no view, and the reader
    /// (`src/state/mixerView.ts`) shows anything it does not know as the full
    /// view — every strip as it was drawn before there was a choice.
    #[serde(default)]
    pub mixer_view: String,
    /// ⛔⛔ **EVERY EFFECT ON THE MASTER, HELD OFF AT ONCE** — TASK-869 (the
    /// owner, 2026-11-14: *"all effects on off for master"*).
    ///
    /// ▶ While this is set the master plays without its chain and with its
    /// Granular at rest: the mix as it reaches the master, and nothing after.
    ///
    /// ⛔ **It never touches a device's own switch, nor the Granular knob.** Both
    /// are READ beside this flag where the mixer is projected
    /// (`wavelyne_app::mixer`), so switching the effects back on returns
    /// exactly what was on, the device the producer had bypassed on purpose
    /// still bypassed — the rule a device group's one switch keeps
    /// ([`crate::track::DeviceGroup::enabled`]).
    ///
    /// ⚠ **Named for the unusual state**, so the default is `false` and a
    /// `.wavelyne` written before there was a key opens with every effect
    /// playing, as it was saved. ⚠ It IS the mix: a bounce hears the master as
    /// this leaves it, which is why the strip says so in words while it holds.
    #[serde(default)]
    pub master_effects_off: bool,
}

/// ⛔ **The mixer's views, as their tokens** (TASK-866): every control of every
/// strip, or faders, pan, mute, solo, arm and plain meters on narrower strips.
pub const MIXER_VIEWS: [&str; 2] = ["full", "simple"];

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
    /// ⛔ **A source would be removed while a clip still plays it** — CRPA12.
    ///
    /// ⚠ The clip would point at nothing — silent, and unrelinkable, because
    /// the name and hash a relink finds it by went with the source. ⛔ R3-5:
    /// and so would a pad or a sampler's slot that plays it.
    #[error("{0} is still played, so removing it would strand what plays it")]
    InUse(String),
    /// ⛔ **A battle names the producer who opens it as its host** — CRB5.
    ///
    /// ⚠ Otherwise a peer could open one "as" somebody else. ▶ S1, review of
    /// 2026-09-25: it no longer guards CLOSING — anybody may close a battle,
    /// because closing only removes a restriction and a host who has left
    /// could otherwise never be overruled.
    #[error("a battle must name the producer who opens it as its host")]
    NotTheHost,
    /// ⛔⛔ **A locked track's notes and clips stay as they are** — TASK-393A.
    ///
    /// ▶ Owner, 2026-11-02: a locked track's notes can't be edited anywhere
    /// until it is unlocked — and each refusal is said, never silent.
    ///
    /// ⛔⛔ **SAID AS A CATALOG KEY AND THE TRACK'S NAME, NEVER AN ENGLISH
    /// SENTENCE** — R6, the M4 code review (398.2, 2026-11-02). ▶ Every
    /// refusal reaches the page as this text (`error.to_string()` at the
    /// seam), and the English sentence was shown untranslated in seventeen
    /// languages. ⚠ So the text IS the score bridge's `{ key, args }`:
    /// `{"key":"trackLock.refused","args":{"name":"<the track>"}}`, which the
    /// page says from its catalogs — *"{{name}} is locked — unlock it to
    /// change its notes or clips"*. See [`ApplyError::LOCKED_KEY`].
    #[error("{}", lock_refused(name))]
    Locked {
        /// Which track.
        track: TrackId,
        /// What the producer calls it, for the sentence.
        name: String,
    },
}

impl ApplyError {
    /// ⛔ **The catalog key a lock's refusal is said by** — R6. See
    /// [`Self::Locked`]; its one placeholder is `name`.
    pub const LOCKED_KEY: &'static str = "trackLock.refused";

    /// ⛔ **The one refusal a locked track's notes and clips meet** — TASK-393A.
    ///
    /// ▶ The model's own check (`Staged::check_lock`) and its two fail-fast
    /// previews — a file dropped on the track, record pressed with it armed —
    /// all build it here (`Track::lock_refusal` for a whole track), so the
    /// sentence a producer reads cannot drift between them.
    #[must_use]
    pub fn locked(track: TrackId, name: &str) -> Self {
        Self::Locked {
            track,
            name: name.to_owned(),
        }
    }
}

/// ⛔ **What a lock's refusal says: its key and the track's name** — R6. See
/// [`ApplyError::Locked`].
///
/// ⚠ A struct rather than `json!`, so the key comes first whatever map the
/// workspace's `serde_json` keeps; the name is escaped as any JSON string is.
fn lock_refused(name: &str) -> String {
    #[derive(Serialize)]
    struct Said<'a> {
        key: &'static str,
        args: Args<'a>,
    }
    #[derive(Serialize)]
    struct Args<'a> {
        name: &'a str,
    }
    serde_json::to_string(&Said {
        key: ApplyError::LOCKED_KEY,
        args: Args { name },
    })
    // ⚠ Strings into a string cannot fail; English rather than nothing if
    // they ever did.
    .unwrap_or_else(|_| format!("{name} is locked — unlock it to change its notes or clips"))
}

/// ⛔⛔ **WHETHER AN OPERATION IS ASKED A TRACK'S LOCK** — R1 and R2, the M4
/// code review (398.2, 2026-11-02).
///
/// ▶ TASK-393A asked every operation, a peer's included, against THIS
/// machine's locks. ⚠ So a peer's note edit made before it heard of the lock
/// landed there and was refused here — not overwritten, refused, so no
/// last-writer-wins could ever mend it: the room split for good, the
/// divergence CRB5/S1 removed for battles. ⛔ **The lock is enforced where an
/// edit STARTS** — this machine's own gestures and its own undo and redo of
/// them — and an operation that started somewhere else is admitted, so every
/// machine converges; each peer's own UI refuses its producer once the lock
/// reaches it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LockRule {
    /// ⛔ This machine's own gesture, undo or redo: a locked track's notes and
    /// clips are refused, as [`ApplyError::Locked`].
    Enforced,
    /// ⛔⛔ **A take this machine recorded onto this track, which was unlocked
    /// when Record was pressed** — R2. ▶ Locking it mid-take (its header, its
    /// strip, the tray chip, or a peer) refused the whole take at Stop: a
    /// performance lost to a lock. ✅ It lands on this track; every other
    /// track's lock is still asked.
    TakeOn(TrackId),
    /// ⛔ An operation that started somewhere else — a peer's, admitted by
    /// `Sync::admit` — or one this project already took and now replays (a
    /// journal recovery, Session Rewind): never asked, so a replay lands
    /// exactly what was admitted.
    Admitted,
}

/// ⛔⛔ **WHAT ONE COMMIT RECORDED, AND WHAT THE ROOM IS TOLD** — F1, final
/// review of 2026-09-25. See [`Project::commit_sending`].
///
/// ▶ For a gesture that did not merge the two are one operation. For a later
/// frame of a drag they are not: the log holds the whole drag merged — the
/// drag's id, its first `before`, this frame's `after`, this frame's stamp —
/// and that is what `History` and the journal need. ⚠ But the room must hear
/// only what THIS frame changed. The merged operation also carries edits this
/// frame never touched — the list a knob's first frame completed
/// ([`crate::chain::set_param_completing`]) — and sending them again at this
/// frame's newer stamp told every peer that list had been rewritten just now:
/// a collaborator's knob on the same device, turned after they had seen the
/// completion, was covered by it and snapped back. ⚠ And a drag that came back
/// to where it started merged into an operation whose every `before` equalled
/// its `after`, which a peer refuses as [`crate::sync::SyncError::Empty`] — a
/// strike — while keeping the previous frame's value for good.
#[derive(Debug, Clone, PartialEq)]
pub struct Committed {
    /// What the log holds now.
    recorded: Operation,
    /// ⚠ This frame alone, under the recorded id and stamp. `None` when it IS
    /// the recorded operation — nothing merged — so nothing is copied twice.
    frame: Option<Operation>,
}

impl Committed {
    /// ⛔ **What the log holds** — what `History::observe` and the journal take.
    #[must_use]
    pub const fn recorded(&self) -> &Operation {
        &self.recorded
    }

    /// ⛔⛔ **What this frame changed** — what `Sync::wrote` records and
    /// `Sync::publish` sends. ⚠ Its id is the recorded one, so a peer's log
    /// merges it into the drag it already holds (`OperationLog::append`).
    #[must_use]
    pub fn sent(&self) -> &Operation {
        self.frame.as_ref().unwrap_or(&self.recorded)
    }

    /// The recorded operation, keeping nothing else.
    #[must_use]
    pub fn into_recorded(self) -> Operation {
        self.recorded
    }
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
    /// ⛔ **Which clips move, mute and delete as one** — TASK-437S. ⚠ `serde(default)` so a
    /// `.wavelyne` written before it opens.
    #[serde(default)]
    clip_groups: Vec<ClipGroup>,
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
    /// ⛔⛔ **THE ROOM'S BATTLE, IF ONE IS OPEN** — CRB5, RC review of
    /// 2026-09-24.
    ///
    /// ▶ A battle used to live on the one machine that pressed Start. It is
    /// project state now, written by `Target::Battle`, so every peer, the
    /// journal and a joiner's snapshot hold the same turn order — see
    /// `crate::kumite`.
    ///
    /// ⚠ `serde(default)`, so every `.wavelyne` written before it opens with no
    /// battle. ⛔ **Always written, never skipped when empty**: the manifest
    /// reader derives "a key this build owns" from what `Project::new`
    /// serialises, and a key skipped there would be read back as an UNKNOWN key
    /// — carried verbatim through the next save and resurrected after the
    /// battle had been closed.
    #[serde(default)]
    battle: Option<crate::kumite::Arena>,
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
    /// ⛔ **The master's Granular** — TASK-423, see
    /// [`crate::op::ProjectField::MasterGranular`]. ⚠ `serde(default)`, so a
    /// `.wavelyne` written before it opens at zero, which is not there — what
    /// it sounded like. ⛔ Always written, never skipped: see [`Self::battle`].
    #[serde(default)]
    master_granular: f32,
    /// ⛔⛔ **THE AUDIO ↔ MIDI BALANCE** — TASK-393B, see
    /// [`crate::op::ProjectField::AudioMidiBalance`]. −1 only the audio
    /// tracks, 0 both at full, +1 only the MIDI tracks.
    ///
    /// ⚠ `serde(default)`, so a `.wavelyne` written before it opens with both
    /// at full — which is what it sounded like — and no schema bump (FR-010).
    /// ⛔ Always written, never skipped: see [`Self::battle`] for why a key this
    /// build owns must be in what `Project::new` serialises.
    #[serde(default)]
    audio_midi_balance: f32,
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
    /// ⛔⛔ **THE ARRANGEMENTS** — TASK-437S, see [`crate::arrangements`]. The
    /// current one's clips and markers are this project's own; every other
    /// one's are parked in its entry.
    ///
    /// ⚠ `serde(default)`: a `.wavelyne` written before it opens as ONE
    /// arrangement, exactly as it was — no schema bump (FR-010). ⛔ Always
    /// written, never skipped when empty: see [`Self::battle`].
    #[serde(default)]
    arrangements: Vec<crate::arrangements::Arrangement>,
    /// ⛔⛔ **WHICH TABLE OF WIDENED CONTROLS ITS LANES WERE WRITTEN AT** — see [`LANE_RANGES`].
    ///
    /// ⚠ `serde(default)`: a `.wavelyne` written before it reads `0` — lanes drawn against the
    /// ranges v0.17.0 shipped — and [`Self::migrate_lanes`] brings them across once, then
    /// writes the version here so the next open moves nothing. A new project starts at
    /// [`LANE_RANGES`]: its lanes are drawn on this build's ranges. No schema bump (FR-010), as
    /// for every additive field. ⛔ Always written, never skipped: see [`Self::battle`].
    #[serde(default)]
    lane_ranges: u32,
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
    /// ⛔ **How many clips play each set of samples** — CRPA12.
    ///
    /// ▶ `ops::delete_take` removes a take's audio when nothing else plays it,
    /// and it counted the other users on the take's own track only, because a
    /// walk of every clip in the session measured 119 ms. ⚠ `duplicate_clips`
    /// and `move_clips_to` both put a source on another track, so a copy lost
    /// its audio. The same count `by_source` keeps for patterns answers it in
    /// `log n`, and `Staged::check` reads it to refuse stranding a clip at all.
    by_audio: BTreeMap<AudioSourceId, u32>,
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
        self.count_sources(clip);
    }

    /// ⛔ **What a clip plays, counted per source** — a clip on the timeline,
    /// or one parked in an arrangement (TASK-437S, `timelines`): so a pattern
    /// or a set of samples either plays is never removed from under it.
    fn count_sources(&mut self, clip: &Clip) {
        if let Some(source) = clip.content.midi_source() {
            *self.by_source.entry(source).or_insert(0) += 1;
        }
        if let Some(source) = clip.content.audio_source() {
            *self.by_audio.entry(source).or_insert(0) += 1;
        }
    }

    /// [`Self::count_sources`] taken back.
    fn release_sources(&mut self, clip: &Clip) {
        if let Some(source) = clip.content.midi_source() {
            Self::release(&mut self.by_source, source);
        }
        if let Some(source) = clip.content.audio_source() {
            Self::release(&mut self.by_audio, source);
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
        self.release_sources(clip);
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
            clip_groups: Vec::new(),
            katas: Vec::new(),
            patterns: Vec::new(),
            lyrics: Vec::new(),
            branches: Vec::new(),
            battle: None,
            settings: ProjectSettings::default(),
            master_gain_db: 0.0,
            master_pan: 0.0,
            master_granular: 0.0,
            // ⚠ TASK-393B: both kinds at full.
            audio_midi_balance: 0.0,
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
            // ⚠ TASK-437S: one arrangement, with no list until a second.
            arrangements: Vec::new(),
            // ⛔ Its lanes are drawn on this build's ranges.
            lane_ranges: LANE_RANGES,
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

    /// ⛔ **The widened-controls table version its lanes are at** — see [`LANE_RANGES`].
    #[must_use]
    pub const fn lane_ranges(&self) -> u32 {
        self.lane_ranges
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

    /// ⛔⛔ **HOW MANY TICKS `frames` OF AUDIO AT `sample_rate` COVER FROM
    /// `start_tick`** — on this project's grid, through its tempo map: the
    /// seconds the audio lasts, laid from where it starts, turned back into
    /// ticks. So a file dropped into a 174 BPM project covers the bars it
    /// actually covers.
    ///
    /// ⛔ **One sum, and two things stand on it** (TASK-900): the clip a
    /// finished take becomes, and the shape of that take drawn while it is
    /// still being written — which is why the finished clip lands exactly where
    /// the growing one stood.
    ///
    /// ⚠ Never zero: a clip of no length is refused by `apply`, and audio
    /// shorter than one tick is a click, not an error. A rate of zero is no
    /// audio at all, and covers the one tick.
    #[must_use]
    pub fn ticks_covered(&self, start_tick: u64, frames: u64, sample_rate: u32) -> u64 {
        #[allow(clippy::cast_precision_loss)]
        let seconds = if sample_rate == 0 {
            0.0
        } else {
            frames as f64 / f64::from(sample_rate)
        };
        crate::timeline::tick_at(
            self.seconds_at(start_tick) + seconds,
            self.ppq,
            &self.tempo_map,
        )
        .saturating_sub(start_tick)
        .max(1)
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
        // ⛔ TASK-437S: and what every parked arrangement's clips play.
        self.index_parked(&mut index);
        self.index = index;
    }

    /// ⛔⛔ **A COPY TO LISTEN TO: THESE CLIPS AND NO OTHERS, LOOPING FROM THE
    /// TOP** — TASK-387C, pattern mode (FL Studio's PAT/SONG switch).
    ///
    /// ▶ Owner, 2026-10-31: in *Pattern* mode Play loops the open pattern —
    /// *"every row's part on its own track's instrument and chain"* — and *"the
    /// arrangement isn't touched … pattern mode is a way of listening, not an
    /// edit"*. ⛔ **So this is never written into anything**: it has no log, no
    /// undo, nothing a room sends and nothing a save reads, and it is dropped
    /// whole when the mode goes back to *Song*. It is a `Project` only so the
    /// playback worker, the transport's loop and the lookahead read the pattern
    /// through the one API they read the song through — which is what makes
    /// *"what you hear is what Place pattern will play"* true by construction,
    /// rather than by a second scheduler beside the first.
    ///
    /// - **The tracks are the song's** ([`Track::to_listen`]): every one, so
    ///   each stream keeps its slot and a track not in the pattern is simply
    ///   silent (FL's rule); their kits and drum maps — but not their
    ///   automation lanes, their comps (R5B-4) or any device's own data
    ///   (R5A-5): the master chain's devices go without theirs too.
    /// - **The clips are `clips`** — kept only when their track is here and the
    ///   material they play is in this project (the S1 rule: a reference to what
    ///   is gone plays nothing) — and **only the material they play is carried**,
    ///   so a 400 000-clip song costs what the pattern costs.
    /// - **The loop brace is on over `[0, loop_end)`** (at least a tick), and
    ///   the tempo and metre maps, the PPQ and the settings are the song's: the
    ///   pattern plays *"at the project's tempo"*.
    /// - No markers, scenes, Katas, patterns, lyrics, branches or battle: none of
    ///   them is a sound.
    #[must_use]
    pub fn listening_copy(&self, clips: Vec<Clip>, loop_end: u64) -> Self {
        let mut copy = Self {
            schema_version: self.schema_version,
            id: self.id,
            name: self.name.clone(),
            created_at: self.created_at,
            modified_at: self.modified_at,
            wavelyne_version: self.wavelyne_version.clone(),
            tempo_map: self.tempo_map.clone(),
            time_sig_map: self.time_sig_map.clone(),
            sample_rate: self.sample_rate,
            ppq: self.ppq,
            loop_span: LoopSpan {
                start: 0,
                end: loop_end.max(1),
                enabled: true,
            },
            markers: Vec::new(),
            tracks: self
                .tracks
                .iter()
                .map(|(id, track)| (*id, track.to_listen()))
                .collect(),
            track_order: self.track_order.clone(),
            clips: BTreeMap::new(),
            midi_sources: BTreeMap::new(),
            audio_sources: BTreeMap::new(),
            master_chain: self.master_chain.to_listen(),
            scenes: Vec::new(),
            clip_groups: Vec::new(),
            katas: Vec::new(),
            patterns: Vec::new(),
            lyrics: Vec::new(),
            branches: Vec::new(),
            battle: None,
            settings: self.settings.clone(),
            master_gain_db: self.master_gain_db,
            master_pan: self.master_pan,
            master_granular: self.master_granular,
            // ⚠ Read by nothing that plays the copy — the engine takes the
            // session's — and carried so the copy says what the song says.
            audio_midi_balance: self.audio_midi_balance,
            length_ticks: self.length_ticks,
            // ⚠ TASK-437S: a copy plays what it is given, never another timeline.
            arrangements: Vec::new(),
            // ⚠ Its tracks' lanes are the session's, so their version is too.
            lane_ranges: self.lane_ranges,
            // ⚠ Nobody's log: nothing is ever committed to this copy.
            log: OperationLog::new(AuthorId::nil()),
            index: ClipIndex::default(),
        };
        for clip in clips {
            if !copy.tracks.contains_key(&clip.track_id) {
                continue;
            }
            let carried = match clip.content {
                ClipContent::Midi { source_id, .. } => {
                    self.midi_sources.get(&source_id).is_some_and(|source| {
                        copy.midi_sources
                            .entry(source_id)
                            .or_insert_with(|| source.clone());
                        true
                    })
                }
                ClipContent::Audio { source_id, .. } => {
                    self.audio_sources.get(&source_id).is_some_and(|source| {
                        copy.audio_sources
                            .entry(source_id)
                            .or_insert_with(|| source.clone());
                        true
                    })
                }
                // ⚠ A blank span plays nothing either way.
                ClipContent::Blank => false,
            };
            if carried {
                copy.clips.insert(clip.id, clip);
            }
        }
        copy.reindex();
        copy
    }

    /// ⛔⛔ **THIS PROJECT WITH NONE OF ITS HISTORY** — a copy to work on and
    /// throw away; the 425.2 review (G-R5).
    ///
    /// ▶ *Suggest* (`wavelyne_app::suggest::listen::isolate`) and *Mix it for
    /// me* cut a copy of the project for every render — and `clone` copied the
    /// operation log with it: every operation the producer ever made, each with
    /// both halves of its edits, for a copy nothing ever undoes or saves. ⛔
    /// Every field but the log, which starts empty and the same author's, so
    /// what is committed to the copy is attributed as it would be on the
    /// original, and the copy renders what the project does.
    ///
    /// ⚠ Every field named rather than `..self.clone()`, so the log is never
    /// cloned to be dropped, and a field added to `Project` is a decision here.
    #[must_use]
    pub fn without_history(&self) -> Self {
        Self {
            schema_version: self.schema_version,
            id: self.id,
            name: self.name.clone(),
            created_at: self.created_at,
            modified_at: self.modified_at,
            wavelyne_version: self.wavelyne_version.clone(),
            tempo_map: self.tempo_map.clone(),
            time_sig_map: self.time_sig_map.clone(),
            sample_rate: self.sample_rate,
            ppq: self.ppq,
            loop_span: self.loop_span,
            markers: self.markers.clone(),
            tracks: self.tracks.clone(),
            track_order: self.track_order.clone(),
            clips: self.clips.clone(),
            midi_sources: self.midi_sources.clone(),
            audio_sources: self.audio_sources.clone(),
            master_chain: self.master_chain.clone(),
            scenes: self.scenes.clone(),
            clip_groups: self.clip_groups.clone(),
            katas: self.katas.clone(),
            patterns: self.patterns.clone(),
            lyrics: self.lyrics.clone(),
            branches: self.branches.clone(),
            battle: self.battle.clone(),
            settings: self.settings.clone(),
            master_gain_db: self.master_gain_db,
            master_pan: self.master_pan,
            master_granular: self.master_granular,
            audio_midi_balance: self.audio_midi_balance,
            length_ticks: self.length_ticks,
            arrangements: self.arrangements.clone(),
            lane_ranges: self.lane_ranges,
            // ⛔ The one field left behind.
            log: OperationLog::new(self.log.author()),
            index: self.index.clone(),
        }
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

    /// ⛔ **The master's Granular**, 0 to 1 — TASK-423.
    #[must_use]
    pub const fn master_granular(&self) -> f32 {
        self.master_granular
    }

    /// ⛔ **The Audio ↔ MIDI balance** — TASK-393B: −1 only the audio tracks,
    /// 0 both at full, +1 only the MIDI tracks. See
    /// [`crate::op::ProjectField::AudioMidiBalance`].
    #[must_use]
    pub const fn audio_midi_balance(&self) -> f32 {
        self.audio_midi_balance
    }

    /// The clip-launcher scenes. ⚠ Empty until TASK-177.
    #[must_use]
    pub fn scenes(&self) -> &[Scene] {
        &self.scenes
    }

    /// ⛔ The clip groups — TASK-437S.
    #[must_use]
    pub fn clip_groups(&self) -> &[ClipGroup] {
        &self.clip_groups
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

    /// ⛔ **How many clips play this set of samples**, on every track — CRPA12.
    ///
    /// ⚠ From the index, like [`Self::placements_of`] — see
    /// `ClipIndex::by_audio` for the take that lost its audio without it.
    #[must_use]
    pub fn audio_placements_of(&self, source: AudioSourceId) -> usize {
        self.index.by_audio.get(&source).copied().unwrap_or(0) as usize
    }

    /// ⛔⛔ **THIS PROJECT WITHOUT ITS BATTLE** — S1, review of 2026-09-25
    /// (item 3).
    ///
    /// ▶ A battle belongs to a room, and a room does not survive in a file: a
    /// project saved mid-battle reopened INTO it, and every later room on that
    /// project refused the other producers' clips in those bars. ⚠ By value,
    /// like `repaired`: this is the last step of constructing a project from a
    /// file or a crash journal, never an edit to one a session holds. A
    /// joiner's snapshot does NOT pass through here — somebody joining
    /// mid-battle must hold the battle the room holds.
    #[must_use]
    pub(crate) fn without_battle(mut self) -> Self {
        self.battle = None;
        self
    }

    /// ⛔⛔ **The room's battle, if one is open** — CRB5. See
    /// [`crate::kumite::Arena`].
    #[must_use]
    pub const fn battle(&self) -> Option<&crate::kumite::Arena> {
        self.battle.as_ref()
    }

    // ── Writing ─────────────────────────────────────────────────────────────

    /// ⛔ **The only door in this crate through which project state changes** —
    /// with [`Self::apply_owned`], its twin for an operation the caller is done
    /// with, which makes the same checks and the same writes.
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
    ///
    /// ⛔⛔ **A TRACK'S LOCK IS NOT ASKED HERE** — R1 ([`LockRule::Admitted`]).
    /// Everything that comes through this door started somewhere else — a
    /// peer's operation, a journal replay, Session Rewind — and was asked the
    /// lock where it started; this machine's own gestures, undo and redo are
    /// asked it in [`Self::commit`] and `History`.
    pub fn apply(&mut self, operation: &Operation) -> Result<Operation, ApplyError> {
        self.check_operation(operation, LockRule::Admitted)?;
        // ⚠ **Copied WITHOUT its `before`s.** Every one is about to be replaced
        // by what was really displaced, and a whole clone would first copy the
        // builder's guess at each — for a whole-track edit, a whole track — only
        // to drop it.
        let unreconciled = operation.with_edits(
            operation
                .edits
                .iter()
                .map(|edit| Edit::new(edit.target, Value::Absent, edit.after.clone()))
                .collect(),
        );
        Ok(self.write_all(unreconciled))
    }

    /// ⛔ **[`Self::apply`], for an operation the caller owns and is done
    /// with** — the same checks and the same writes, with nothing copied.
    ///
    /// ⚠ `pub(crate)`: [`Self::commit_as`] and `History`'s undo build their
    /// operation, apply it and never look at it again, so there is nothing to
    /// keep a copy for. A caller outside the crate hands over a reference and
    /// keeps its own.
    ///
    /// ⛔ R1: both callers are this machine's own — a gesture and an undo or
    /// redo — so they say how a track's lock is asked ([`LockRule`]).
    pub(crate) fn apply_owned(
        &mut self,
        operation: Operation,
        rule: LockRule,
    ) -> Result<Operation, ApplyError> {
        self.check_operation(&operation, rule)?;
        Ok(self.write_all(operation))
    }

    /// ⛔ All-or-nothing, and ⚠ **checked against a view that carries the
    /// earlier edits of this same operation.** An operation is one gesture, so
    /// an edit inside it may legitimately depend on the one before it: *Make
    /// unique* adds the forked pattern and then points the clip at it, and
    /// checking both against the pre-operation project refuses the second as a
    /// dangling reference. `Staged` holds only the ids and values this
    /// operation touches, so a refusal still costs no copy of the model.
    ///
    /// ⚠ **Named `check_operation`, not `validate`**: [`Self::validate`] is the
    /// whole-state check a file and a snapshot go through — CRPA14.
    fn check_operation(&self, operation: &Operation, rule: LockRule) -> Result<(), ApplyError> {
        Self::check_through(
            Staged::new(self).removing(&operation.edits),
            operation,
            rule,
        )
    }

    /// ⛔⛔ **A PEER'S REMOVAL, ASKED BEFORE THE MEND WALKS THE PROJECT FOR IT**
    /// — R6A-1, the M3 closeout's sixth review round (387.2, 2026-10-31).
    ///
    /// ▶ Every rule [`Self::check_operation`] holds but R3-5 — a slot still
    /// playing a sample the operation removes — which is the one the walk
    /// mends (`Project::mend_slots`); R3-6 and F3-4 are mended before this is
    /// asked, walking nothing. ⚠ So a removal the project refuses for anything
    /// else costs one check and no walk, and the mend's own writes change no
    /// other answer: they empty slots of a device where it already stands.
    fn check_before_the_walk(&self, operation: &Operation) -> Result<(), ApplyError> {
        let mut staged = Staged::new(self);
        staged.mending = true;
        // ⚠ A peer's, so no lock is asked of it (R1).
        Self::check_through(staged, operation, LockRule::Admitted)
    }

    /// Every edit of `operation` checked against `staged`, each then absorbed
    /// — [`Self::check_operation`]'s walk.
    fn check_through(
        mut staged: Staged<'_>,
        operation: &Operation,
        rule: LockRule,
    ) -> Result<(), ApplyError> {
        // ⛔⛔ R1: a track's lock is asked where an edit starts — never of an
        // operation that started somewhere else (`LockRule`).
        let locks = match rule {
            LockRule::Admitted => false,
            LockRule::Enforced => true,
            LockRule::TakeOn(track) => {
                staged.passing = Some(track);
                true
            }
        };
        // ⛔ TASK-393A: which tracks a lock could guard — see `Staged::check_lock`.
        if locks {
            staged.locking(&operation.edits);
            // ⛔ TASK-437S: a switch parks clips, it does not change them.
            staged.parking = Staged::switches(&operation.edits);
        }
        for edit in &operation.edits {
            // ⛔⛔ **A BATTLE NAMES ITS OWN WRITER AS HOST** — CRB5.
            //
            // ⚠ Here rather than in `Staged::check`, because this is the one
            // place that can see who wrote the operation: a peer cannot open a
            // battle "as" somebody else.
            //
            // ⛔⛔ **AND NOTHING ELSE IS REFUSED HERE ANY MORE** — S1, review of
            // 2026-09-25 (items 3 and 4). ▶ While one ran, nobody but its host
            // could replace or close it. ⚠ So a host who quit or crashed left
            // every later room on that project refusing everybody else's clips
            // in those bars, with nobody able to end it; and two producers who
            // pressed Start at once each refused the other's, so each machine
            // enforced a different battle for good. ✅ Closing only removes a
            // restriction: anybody may. Two opens are two writes to ONE target,
            // and last-writer-wins decides them in `Sync::admit` like any other.
            if edit.target == Target::Battle {
                if let Value::Battle(arena) = &edit.after {
                    if arena.host != operation.author {
                        return Err(ApplyError::NotTheHost);
                    }
                }
            }
            // ⛔⛔ TASK-393A: a locked track's notes and clips, refused and
            // named, before anything else is asked of the edit.
            if locks {
                staged.check_lock(edit)?;
            }
            staged.check(edit)?;
            staged.absorb(edit);
        }
        Ok(())
    }

    /// ⛔ **Writes every edit of an operation [`Self::check_operation`] has
    /// passed**, reconciling each `before` to what the write displaced — the
    /// one place both doors change project state.
    fn write_all(&mut self, mut operation: Operation) -> Operation {
        for edit in &mut operation.edits {
            // ⚠ `write` reads only the target and `after`, never the `before`
            // it is about to replace.
            let displaced = self.write(edit);
            edit.before = displaced;
            // ⛔ **A track order records the order it LEFT, not the one it was
            // handed** — CRPA2. The write arm dedupes, drops ids that are not
            // tracks and appends the tracks the list omitted; recording the
            // incoming list instead would make the log claim an order the
            // project never held, and `is_empty` would record a no-op write as
            // a change.
            if edit.target
                == (Target::ProjectField {
                    field: ProjectField::TrackOrder,
                })
            {
                edit.after = Value::TrackOrder(self.track_order.clone());
            }
        }
        self.modified_at = operation.timestamp;
        operation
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
        Ok(self
            .commit_sending(gesture, timestamp)?
            .map(Committed::into_recorded))
    }

    /// ⛔⛔ **[`Self::commit`], answering what the room must be told as well
    /// as what the log recorded** — F1, final review of 2026-09-25. See
    /// [`Committed`].
    ///
    /// ▶ The one door a session that shares its edits commits through
    /// (`Session::commit`): the history and the journal take
    /// [`Committed::recorded`], the last-writer-wins table and the wire take
    /// [`Committed::sent`]. ⚠ Every edit is stamped ONCE, at the frame that
    /// made it — a knob drag's completed list at its first frame, each value at
    /// its own — so a peer's edit made after seeing one is never covered by a
    /// later frame that did not touch it.
    pub fn commit_sending(
        &mut self,
        gesture: (OpKind, Vec<Edit>),
        timestamp: i64,
    ) -> Result<Option<Committed>, ApplyError> {
        let author = self.log.author();
        self.stamp_and_record(author, gesture, timestamp, LockRule::Enforced)
    }

    /// ⛔⛔ **[`Self::commit_sending`], FOR A TAKE THAT STARTED WHILE `track`
    /// WAS UNLOCKED** — R2, the M4 code review (398.2, 2026-11-02).
    ///
    /// ▶ Record is refused at the press on a locked track
    /// (`wavelyne_app::mixer::record_refusal`), but a lock that arrived
    /// mid-take — from the track's header, its strip, the tray chip, or a
    /// peer — refused the whole take when it landed at Stop: a performance
    /// lost to a lock. ✅ The take lands on `track` ([`LockRule::TakeOn`]);
    /// ⚠ every other track's lock is still asked, so its landing can reach
    /// nothing else that is locked. Its caller says which track Record was
    /// pressed on (`Session::commit_take`).
    pub fn commit_take(
        &mut self,
        gesture: (OpKind, Vec<Edit>),
        timestamp: i64,
        track: TrackId,
    ) -> Result<Option<Committed>, ApplyError> {
        let author = self.log.author();
        self.stamp_and_record(author, gesture, timestamp, LockRule::TakeOn(track))
    }

    /// ⛔⛔ **WHETHER [`Self::commit`] WOULD RECORD NOTHING OF THESE EDITS** —
    /// R7-3, the M3 closeout's seventh review round (387.2, 2026-10-31).
    ///
    /// ▶ `stamp_and_record` answers `Ok(None)` when what `apply` hands back
    /// [`Operation::is_empty`]: no edits, or every edit's `before` — what it
    /// displaced — its `after`. ⚠ This asks the same, before anything is
    /// stamped or applied: each `before` as [`Self::value_at`] reads it, which
    /// is exactly what `apply` displaces, in a project no earlier edit of the
    /// gesture has moved — none of them moves anything — and a track order's
    /// `after` as `write_all` records it, the order its write leaves
    /// (`normalised_order`).
    ///
    /// ⚠ `Session::commit` asks it of a step too big for a room, which it
    /// refuses unless this says nothing would be recorded or sent. It reads
    /// every value the edits name, so it is asked only there.
    #[must_use]
    pub fn would_change_nothing(&self, edits: &[Edit]) -> bool {
        let order = Target::ProjectField {
            field: ProjectField::TrackOrder,
        };
        edits.iter().all(|edit| {
            let displaced = self.value_at(&edit.target);
            match &edit.after {
                Value::TrackOrder(incoming) if edit.target == order => {
                    displaced
                        == Value::TrackOrder(normalised_order(
                            incoming,
                            &self.track_order,
                            &self.tracks,
                        ))
                }
                after => displaced == *after,
            }
        })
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
        Ok(self
            .stamp_and_record(author, gesture, timestamp, LockRule::Enforced)?
            .map(Committed::into_recorded))
    }

    /// The body of every commit: stamp, apply, record. See [`Self::commit`].
    /// ⛔ `rule` says how a track's lock is asked — R1/R2, see [`LockRule`].
    fn stamp_and_record(
        &mut self,
        author: AuthorId,
        gesture: (OpKind, Vec<Edit>),
        timestamp: i64,
        rule: LockRule,
    ) -> Result<Option<Committed>, ApplyError> {
        let (kind, edits) = gesture;
        if edits.is_empty() {
            return Ok(None);
        }

        let lamport = self.log.next_stamp();
        let operation = Operation::new(author, lamport, kind, edits, timestamp);

        let applied = self.apply_owned(operation, rule)?;
        // ⚠ Emptiness is judged **after** apply, because a builder leaves
        // `before` absent and only the reconciliation knows whether the value
        // actually moved.
        if applied.is_empty() {
            return Ok(None);
        }
        // ⛔⛔ **THE OPERATION THE LOG HOLDS, NOT THE ONE THAT WAS BUILT** — IPA2,
        // RC review of 2026-09-24.
        //
        // ▶ When this frame coalesces, the log merges it into the FIRST frame's
        // operation — that id, the drag's first `before`, this frame's `after` —
        // and the per-frame operation built above no longer exists anywhere.
        // ⚠ It used to be returned anyway: `History::observe` pushed one undo
        // step per frame (one after a reopen, rebuilt from the log), the undo it
        // built named an id the log did not hold, and the journal and the room
        // were handed an operation nobody else would ever see again. ▶ So the
        // caller gets what was recorded, and every frame of one drag announces
        // itself as the same operation.
        //
        // ⛔⛔ **BUT THE ROOM IS SENT THIS FRAME ALONE** — F1, final review of
        // 2026-09-25. See [`Committed`]: under the drag's id, with only the
        // edits this frame made and the `before`s it really displaced.
        if self.log.append_coalescing(applied.clone()) {
            if let Some(recorded) = self.log.last().cloned() {
                let mut frame = applied;
                frame.id = recorded.id;
                return Ok(Some(Committed {
                    recorded,
                    frame: Some(frame),
                }));
            }
        }
        Ok(Some(Committed {
            recorded: applied,
            frame: None,
        }))
    }

    /// Applies and records an operation that came from somewhere else — a peer,
    /// a journal replay, or an undo.
    ///
    /// ⚠ Unlike [`Self::commit`] this does **not** mint a stamp: the operation
    /// already has one, and re-stamping it would break the total order two peers
    /// agreed on.
    ///
    /// ⛔ **Returns what the log holds** — IPA2. A later frame of a peer's drag
    /// arrives with the id the log already has for it and is merged into that
    /// entry (see `OperationLog::append`), so the caller's history and journal
    /// see the one operation the sender's log holds.
    pub fn accept(&mut self, operation: &Operation) -> Result<Operation, ApplyError> {
        let applied = self.apply(operation)?;
        self.log.append(applied);
        self.log
            .last()
            .cloned()
            .ok_or_else(|| ApplyError::NoSuchTarget("the operation just recorded".to_owned()))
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
        self.clone().into_shared()
    }

    /// ⛔⛔ **[`Self::shared`], for a project the caller already owns** — the
    /// same values, stripped in place.
    ///
    /// ⚠ `shared` has to copy the whole project, log included, before it can
    /// strip anything. A caller holding a copy it made for the purpose hands it
    /// over here instead and pays for the stripping alone.
    #[must_use]
    pub fn into_shared(mut self) -> Self {
        for source in self.audio_sources.values_mut() {
            *source = source.shared();
        }
        // ⛔⛔ **AND EVERY TRACK'S DEVICE CHAIN.** ▶ Found by review: a hosted
        // plugin's opaque state is *"routinely megabytes"* written by somebody
        // else's code, and a sampler's routinely carries absolute paths to
        // samples — sometimes the samples. See `Device::shared`.
        for track in self.tracks.values_mut() {
            *track = track.shared();
        }
        // ⚠ **And the master chain**, which is a chain that is not on a track and
        // was therefore missed by the loop above on the first pass.
        self.master_chain = self.master_chain.shared();
        // ⛔⛔ **AND THE LOG**, which holds a second copy of every source in
        // the `add_audio_source` operation that put it there. ▶ The gate caught
        // this on its first run with the map already stripped — see
        // `OperationLog::shared`.
        self.log = self.log.shared();
        self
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

    /// ⛔⛔ **WHAT STANDS AT A TARGET RIGHT NOW** — CRPA8.
    ///
    /// ▶ Exactly the value [`Self::apply`] would hand back as the `before` of an
    /// edit to this target — `Value::Absent` for something that is not there —
    /// so a caller reading a field and an undo restoring one see the same shape.
    /// ⚠ `Sync::admit` reads it to rebase an older whole-entity write onto the
    /// fields a newer write has already decided.
    #[must_use]
    pub fn value_at(&self, target: &Target) -> Value {
        fn boxed<T: Clone>(found: Option<&T>, wrap: impl Fn(Box<T>) -> Value) -> Value {
            found.map_or(Value::Absent, |held| wrap(Box::new(held.clone())))
        }
        match target {
            Target::ProjectField { field } => self.read_project_field(*field),
            Target::Track { id } => boxed(self.tracks.get(id), Value::Track),
            Target::TrackField { id, field } => self
                .tracks
                .get(id)
                .map_or(Value::Absent, |track| read_track_field(track, *field)),
            Target::DeviceParam {
                track,
                device,
                index,
            } => self
                .device(*track, *device)
                // ⚠ A control past the list is not there — CRAPP5: nothing
                // pads it any more.
                .and_then(|found| found.params.get(*index as usize).copied())
                .map_or(Value::Absent, Value::Real),
            // ⛔ R3 — one device's whole list, for `Sync`'s rebase and undo.
            Target::DeviceParams { track, device } => self
                .device(*track, *device)
                .map_or(Value::Absent, |found| Value::Params(found.params.clone())),
            // ⛔ TASK-380D — the files one device plays, for rebase and undo.
            Target::DeviceSamples { track, device } => self
                .device(*track, *device)
                .map_or(Value::Absent, |found| Value::Samples(found.samples.clone())),
            // ⛔ TASK-378 — one device's own data, for `Sync`'s rebase and undo.
            // ⛔⛔ F2-1: a STOCK device's. A hosted plugin's blob is not what
            // stands there — no edit writes it (R3-1) — and answering it put
            // this machine's blob into an older whole track's stock device
            // when the rebase patched that field.
            Target::DeviceState { track, device } => self
                .device(*track, *device)
                .filter(|found| found.kind.is_stock())
                .map_or(Value::Absent, |found| Value::State(found.state.clone())),
            Target::Clip { id } => boxed(self.clips.get(id), Value::Clip),
            Target::ClipField { id, field } => self
                .clips
                .get(id)
                .map_or(Value::Absent, |clip| read_clip_field(clip, *field)),
            Target::MidiSource { id } => boxed(self.midi_sources.get(id), Value::MidiSource),
            Target::MidiSourceField { id, field } => {
                self.midi_sources
                    .get(id)
                    .map_or(Value::Absent, |source| match field {
                        MidiSourceField::Name => Value::Text(source.name.clone()),
                        MidiSourceField::LengthTicks => Value::Ticks(source.length_ticks),
                        MidiSourceField::Swing => Value::Int(i64::from(source.swing)),
                    })
            }
            Target::AudioSource { id } => boxed(self.audio_sources.get(id), Value::AudioSource),
            Target::CcLane { source, controller } => boxed(
                self.midi_sources.get(source).and_then(|pattern| {
                    pattern
                        .cc_lanes
                        .iter()
                        .find(|lane| lane.controller == *controller)
                }),
                Value::CcLane,
            ),
            Target::DrumLane { track, pitch } => boxed(
                self.tracks
                    .get(track)
                    .and_then(|held| held.drum_lanes.iter().find(|lane| lane.pitch == *pitch)),
                Value::DrumLane,
            ),
            Target::Automation { track, target } => boxed(
                self.tracks
                    .get(track)
                    .and_then(|held| held.automation.iter().find(|lane| lane.target == *target)),
                Value::Automation,
            ),
            Target::Branch { id } => boxed(
                self.branches.iter().find(|found| found.id == *id),
                Value::Branch,
            ),
            Target::Kata { id } => boxed(self.kata(*id), Value::Kata),
            Target::Pattern { id } => boxed(self.pattern(*id), Value::Pattern),
            Target::Lyrics { id } => boxed(self.lyric_track(*id), Value::Lyrics),
            Target::Note { source, id } => boxed(
                self.midi_sources
                    .get(source)
                    .and_then(|pattern| pattern.notes.get(id)),
                Value::Note,
            ),
            Target::NoteField { source, id, field } => self
                .midi_sources
                .get(source)
                .and_then(|pattern| pattern.notes.get(id))
                .map_or(Value::Absent, |note| read_note_field(note, *field)),
            Target::Battle => boxed(self.battle.as_ref(), Value::Battle),
            // ⛔ TASK-437S — see `timelines`.
            Target::Arrangement { id } => self.read_arrangement(*id),
            Target::ArrangementName { id } => self.read_arrangement_name(*id),
        }
    }

    /// ⛔⛔ **WHETHER SOMETHING STANDS AT A TARGET RIGHT NOW** — R5A-4, the M3
    /// closeout's fifth review round (387.2, 2026-10-31).
    ///
    /// ▶ Exactly `!self.value_at(target).is_absent()`, without the copy:
    /// `Sync::lands` asks it of every entity an edit sits inside, and through
    /// `value_at` each note edit copied its whole part and each knob edit its
    /// whole track — plugin blobs and all. ⚠ Every entity a target can sit
    /// inside, and every one that comes and goes, is answered by a lookup;
    /// a field answers as `value_at` does, which copies that field alone.
    pub(crate) fn stands_at(&self, target: &Target) -> bool {
        match target {
            // ⚠ The header is always there — `read_project_field` never
            // answers `Absent`.
            Target::ProjectField { .. } => true,
            Target::Track { id } => self.tracks.contains_key(id),
            Target::Clip { id } => self.clips.contains_key(id),
            Target::MidiSource { id } => self.midi_sources.contains_key(id),
            Target::AudioSource { id } => self.audio_sources.contains_key(id),
            Target::Pattern { id } => self.pattern(*id).is_some(),
            Target::Note { source, id } => self
                .midi_sources
                .get(source)
                .is_some_and(|pattern| pattern.notes.contains_key(id)),
            Target::DeviceParams { track, device } | Target::DeviceSamples { track, device } => {
                self.device(*track, *device).is_some()
            }
            Target::DeviceState { track, device } => self
                .device(*track, *device)
                .is_some_and(|found| found.kind.is_stock()),
            Target::Branch { id } => self.branches.iter().any(|found| found.id == *id),
            Target::Kata { id } => self.kata(*id).is_some(),
            Target::Lyrics { id } => self.lyric_track(*id).is_some(),
            Target::Battle => self.battle.is_some(),
            Target::Arrangement { id } => self.arrangements.iter().any(|each| each.id == *id),
            Target::ArrangementName { .. }
            | Target::TrackField { .. }
            | Target::DeviceParam { .. }
            | Target::ClipField { .. }
            | Target::MidiSourceField { .. }
            | Target::CcLane { .. }
            | Target::DrumLane { .. }
            | Target::Automation { .. }
            | Target::NoteField { .. } => !self.value_at(target).is_absent(),
        }
    }

    /// The header field a target names, as [`Self::write_project_field`] hands
    /// back what it displaced.
    fn read_project_field(&self, field: ProjectField) -> Value {
        match field {
            ProjectField::Name => Value::Text(self.name.clone()),
            ProjectField::Tempo => Value::Real(self.tempo()),
            ProjectField::LoopStart => Value::Ticks(self.loop_span.start),
            ProjectField::LoopEnd => Value::Ticks(self.loop_span.end),
            ProjectField::LoopEnabled => Value::Bool(self.loop_span.enabled),
            ProjectField::MasterGainDb => Value::Real(f64::from(self.master_gain_db)),
            ProjectField::MasterPan => Value::Real(f64::from(self.master_pan)),
            ProjectField::MasterGranular => Value::Real(f64::from(self.master_granular)),
            ProjectField::AudioMidiBalance => Value::Real(f64::from(self.audio_midi_balance)),
            ProjectField::Length => Value::Ticks(self.length_ticks()),
            ProjectField::TempoMap => Value::TempoMap(self.tempo_map.clone()),
            ProjectField::TimeSigMap => Value::TimeSigMap(self.time_sig_map.clone()),
            ProjectField::Markers => Value::Markers(self.markers.clone()),
            ProjectField::Settings => Value::Settings(Box::new(self.settings.clone())),
            ProjectField::MasterChain => Value::Chain(Box::new(self.master_chain.clone())),
            ProjectField::TrackOrder => Value::TrackOrder(self.track_order.clone()),
            ProjectField::Scenes => Value::Scenes(self.scenes.clone()),
            ProjectField::ClipGroups => Value::ClipGroups(self.clip_groups.clone()),
        }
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

    /// ⛔⛔ **KEEPS WHAT A LOADED PLUGIN REPORTED AS ITS STATE — IN THE PROJECT
    /// AND NOWHERE ELSE** — H1, review item 3 (2026-09-25).
    ///
    /// ▶ The state used to be committed as an operation: a WHOLE-TRACK copy,
    /// before and after, every device's state in both, written to the log for
    /// good, held twice in RAM and journalled under the session lock — three
    /// 5 MB plugins cost about 320 MB per save, and the file grew until it could
    /// not be opened again.
    ///
    /// ⛔ **On the allowlist in `tests/every_mutation_is_an_op.rs`, beside
    /// [`Self::relink_audio`] and for the same reason:** a hosted plugin's state
    /// belongs to THIS machine's instance of it. It is never sent to a room
    /// (`Device::shared`), it is nobody's undo step, and it is a report FROM the
    /// plugin rather than an edit TO the project — so it lives in the saved
    /// snapshot alone, where one save costs one copy of it.
    ///
    /// Answers whether anything changed: `Ok(false)` for a device that is not on
    /// that track or already holds exactly this.
    ///
    /// ⛔⛔ **And `Ok(false)` for a stock device** — F2-1, the M3 review's
    /// second round (2026-10-31). ▶ A capture is made of the plugin a device
    /// WAS when it was loaded, and a peer may have turned that device into a
    /// stock one since: the vendor blob was written in as the stock device's
    /// own data, which a room is sent and which, past 64 KiB, failed this
    /// project's own checks. A plugin's report lands on a plugin.
    ///
    /// ⛔⛔ **And on THAT plugin** — F3-3, the M3 review's third round
    /// (2026-10-31). ▶ The device id was all this asked, so a peer who sent my
    /// plugin one back as plugin TWO, same id, got plugin one's capture — the
    /// sandbox still running under that id — written in as plugin two's state,
    /// and handed to plugin two at its next load. ⚠ `from` is the kind the
    /// state was captured from (what the sandbox was loaded as); it lands only
    /// on a device that reads it (`DeviceKind::reads_the_state_of`).
    ///
    /// # Errors
    /// [`ApplyError::OutOfRange`] for a state past [`crate::track::MAX_STATE_BYTES`]
    /// — the bound every door into `Device::state` keeps.
    pub fn keep_device_state(
        &mut self,
        track: TrackId,
        device: crate::id::DeviceId,
        from: &crate::track::DeviceKind,
        state: Vec<u8>,
    ) -> Result<bool, ApplyError> {
        if state.len() > crate::track::MAX_STATE_BYTES {
            return Err(ApplyError::OutOfRange {
                what: "a plugin's state".to_owned(),
                detail: format!(
                    "{} bytes, and the limit is {}",
                    state.len(),
                    crate::track::MAX_STATE_BYTES
                ),
            });
        }
        let Some(held) = self.device_mut(track, device) else {
            return Ok(false);
        };
        if held.kind.is_stock() || !held.kind.reads_the_state_of(from) || held.state == state {
            return Ok(false);
        }
        held.state = state;
        Ok(true)
    }

    /// ⛔⛔ **KEEPS THE DELAY A LOADED PLUGIN REPORTED — IN THE PROJECT AND
    /// NOWHERE ELSE** — H1, review item 5.
    ///
    /// ▶ The write-back was a producer-owned, BROADCAST, whole-track commit on
    /// every load: a project was dirty the moment it opened, the producer had an
    /// undo step they never made, and in a room the whole-track op — states
    /// stripped — wiped everybody else's stored states on that track and
    /// overwrote their edits to it. ⚠ And on a read-only project or a handed-over
    /// track the commit was REFUSED, and the refusal cut short the load's answer,
    /// so the plugin never reached the plan at all.
    ///
    /// ⛔ **On the allowlist beside [`Self::keep_device_state`], for the same
    /// reason**: the figure is what THIS machine's copy of the plugin reports.
    /// It is saved with the project — so a machine without the plugin still
    /// compensates for the delay it had — and it is nobody's edit.
    ///
    /// Answers whether anything changed.
    pub fn keep_device_latency(
        &mut self,
        track: TrackId,
        device: crate::id::DeviceId,
        samples: u32,
    ) -> bool {
        let Some(held) = self.device_mut(track, device) else {
            return false;
        };
        if held.latency_samples == samples {
            return false;
        }
        held.latency_samples = samples;
        true
    }

    /// One device on one track, to read — every device-grained target's
    /// [`Self::value_at`].
    fn device(&self, track: TrackId, device: crate::id::DeviceId) -> Option<&crate::track::Device> {
        self.tracks
            .get(&track)?
            .chain
            .devices
            .iter()
            .find(|held| held.id == device)
    }

    /// One device on one track, to write — the two `keep_*` doors above and
    /// every device-grained target's write.
    fn device_mut(
        &mut self,
        track: TrackId,
        device: crate::id::DeviceId,
    ) -> Option<&mut crate::track::Device> {
        device_in(self.tracks.get_mut(&track)?, device)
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
    /// ⛔ Only ever called by [`Self::write_all`], after [`Self::check_operation`] has
    /// passed every edit in the operation, which is why the arms here can be
    /// total.
    #[allow(clippy::too_many_lines)]
    fn write(&mut self, edit: &Edit) -> Value {
        match &edit.target {
            Target::ProjectField { field } => self.write_project_field(*field, &edit.after),

            // ⛔⛔ **THE ROOM'S BATTLE** — CRB5. `Value::Battle` opens or
            // replaces it; anything else closes it. The displaced arena is what
            // an undo puts back.
            Target::Battle => {
                let displaced = match &edit.after {
                    Value::Battle(arena) => self.battle.replace((**arena).clone()),
                    _ => self.battle.take(),
                };
                displaced.map_or(Value::Absent, |arena| Value::Battle(Box::new(arena)))
            }

            // ⛔⛔ TASK-437S — an arrangement whole, or its name; see `timelines`.
            Target::Arrangement { id } => self.write_arrangement(*id, &edit.after),
            Target::ArrangementName { id } => self.write_arrangement_name(*id, &edit.after),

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
                    let mut incoming = (**track).clone();
                    // ⛔ H1, review item 14 — see `keep_local_states`.
                    if let Some(held) = self.tracks.get(id) {
                        keep_local_states(&mut incoming.chain, &held.chain);
                    }
                    let displaced = self
                        .tracks
                        .insert(*id, incoming)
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
            // ⛔ **The list is never grown** — CRAPP5. `check` refuses an index
            // past it; the arm stays total, and a control that is not there
            // reports `Absent` rather than padding zeros the device never had.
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
                self.device_mut(*track, *device)
                    .and_then(|held| held.params.get_mut(at))
                    .map_or(Value::Absent, |slot| {
                        // ⚠ The value that was there is what undo puts back.
                        let before = *slot;
                        *slot = value;
                        Value::Real(before)
                    })
            }

            // ⛔⛔ **EVERY CONTROL OF ONE DEVICE** — see [`Target::DeviceParams`].
            //
            // ⚠ The whole list is replaced — which is what completes a short one
            // and what undo's `before` puts back — and nothing else on the track
            // is touched. Anything that is not a `Params` leaves it alone and
            // reports `Absent`, like the single control's arm; a device that is
            // not in the chain lands nowhere.
            Target::DeviceParams { track, device } => {
                let Value::Params(values) = &edit.after else {
                    return Value::Absent;
                };
                self.device_mut(*track, *device)
                    .map_or(Value::Absent, |held| {
                        Value::Params(std::mem::replace(&mut held.params, values.clone()))
                    })
            }

            // ⛔⛔ **THE FILES ONE DEVICE PLAYS** — see
            // [`Target::DeviceSamples`]. The whole list is replaced and nothing
            // else on the track is touched.
            Target::DeviceSamples { track, device } => {
                let Value::Samples(slots) = &edit.after else {
                    return Value::Absent;
                };
                self.device_mut(*track, *device)
                    .map_or(Value::Absent, |held| {
                        Value::Samples(std::mem::replace(&mut held.samples, slots.clone()))
                    })
            }

            // ⛔⛔ **ONE DEVICE'S OWN DATA** — see [`Target::DeviceState`]. The
            // whole block is replaced and nothing else on the track is touched;
            // anything that is not a `State` leaves it alone.
            Target::DeviceState { track, device } => {
                let Value::State(bytes) = &edit.after else {
                    return Value::Absent;
                };
                self.device_mut(*track, *device)
                    .map_or(Value::Absent, |held| {
                        Value::State(std::mem::replace(&mut held.state, bytes.clone()))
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
                //
                // ⚠ **Borrowed, not cloned.** The index and the clips are two
                // fields, so one clip can be un-indexed, written and re-indexed
                // in place — a clone to read the old key copied the whole clip,
                // gain envelope and warp markers included, per drag event.
                let Some(clip) = self.clips.get_mut(id) else {
                    return Value::Absent;
                };
                self.index.remove(clip);
                let displaced = write_clip_field(clip, *field, &edit.after);
                self.index.insert(clip);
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
                        MidiSourceField::Swing => {
                            let previous = source.swing;
                            if let Some(swing) = edit.after.as_int().and_then(swing_of) {
                                source.swing = swing;
                            }
                            Value::Int(i64::from(previous))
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
            // makes undo of a first curve take it away again. ⚠ Every list
            // target below goes through `upsert`, which moves the displaced
            // value out rather than cloning it first.
            Target::Branch { id } => {
                let after = match &edit.after {
                    Value::Branch(branch) => Some((**branch).clone()),
                    _ => None,
                };
                // ⚠ Appended: a branch picker shows forks in the order they
                // were made, which is the order a producer remembers making
                // them in.
                upsert(&mut self.branches, |branch| branch.id, *id, after, false)
                    .map_or(Value::Absent, |branch| Value::Branch(Box::new(branch)))
            }

            // ⛔⛔ **A PATTERN — a whole-object write, like a Kata** — OWNER-B3.
            //
            // ▶ `Value::Pattern` writes or replaces it; anything else removes
            // it. ⚠ The `before` is reconciled from what was actually displaced,
            // exactly as every other target here, so an undo lands on the rack
            // that was really there rather than on one a builder guessed.
            Target::Pattern { id } => {
                let after = match &edit.after {
                    Value::Pattern(pattern) => Some((**pattern).clone()),
                    _ => None,
                };
                // ⚠ Appended rather than sorted: a producer's patterns are
                // listed in the order they made them, which is the order they
                // remember.
                upsert(&mut self.patterns, |found| found.id, *id, after, false)
                    .map_or(Value::Absent, |was| Value::Pattern(Box::new(was)))
            }
            Target::Kata { id } => {
                let after = match &edit.after {
                    Value::Kata(kata) => Some((**kata).clone()),
                    _ => None,
                };
                // ⚠ Appended rather than sorted: a Kata browser shows shapes in
                // the order they were named, which is the order a producer
                // remembers making them in.
                upsert(&mut self.katas, |kata| kata.id, *id, after, false)
                    .map_or(Value::Absent, |kata| Value::Kata(Box::new(kata)))
            }

            Target::Lyrics { id } => {
                let after = match &edit.after {
                    Value::Lyrics(lyrics) => Some((**lyrics).clone()),
                    _ => None,
                };
                // ⚠ Appended rather than sorted, for the reason a Kata is: a
                // producer remembers their sheets in the order they wrote them.
                //
                // ⚠ **On a removal, the takes that pointed at it are left
                // alone**, and that is deliberate. Clearing every snapshot here
                // would make deleting a sheet un-undoable in one press — the
                // removal is one edit, and the clip edits it silently made would
                // not be in it. The surface warns first; see `snapshots_of`.
                upsert(&mut self.lyrics, |found| found.id, *id, after, false)
                    .map_or(Value::Absent, |lyrics| Value::Lyrics(Box::new(lyrics)))
            }

            Target::Automation { track, target } => {
                let Some(found) = self.tracks.get_mut(track) else {
                    return Value::Absent;
                };
                let after = match &edit.after {
                    Value::Automation(lane) => Some((**lane).clone()),
                    _ => None,
                };
                // ⚠ Kept in target order, so two peers who draw two curves in
                // either order end up with the same file.
                upsert(
                    &mut found.automation,
                    |lane| lane.target,
                    *target,
                    after,
                    true,
                )
                .map_or(Value::Absent, |lane| Value::Automation(Box::new(lane)))
            }

            Target::DrumLane { track, pitch } => {
                let Some(found) = self.tracks.get_mut(track) else {
                    return Value::Absent;
                };
                let after = match &edit.after {
                    Value::DrumLane(lane) => Some((**lane).clone()),
                    _ => None,
                };
                // ⚠ Kept in pitch order, so two peers who name two voices in
                // either order end up with the same file.
                upsert(
                    &mut found.drum_lanes,
                    |lane| lane.pitch,
                    *pitch,
                    after,
                    true,
                )
                .map_or(Value::Absent, |lane| Value::DrumLane(Box::new(lane)))
            }

            Target::CcLane { source, controller } => {
                let Some(pattern) = self.midi_sources.get_mut(source) else {
                    return Value::Absent;
                };
                let after = match &edit.after {
                    Value::CcLane(lane) => Some((**lane).clone()),
                    _ => None,
                };
                // ⚠ Kept in controller order, so two peers who add two lanes in
                // either order end up with the same file.
                upsert(
                    &mut pattern.cc_lanes,
                    |lane| lane.controller,
                    *controller,
                    after,
                    true,
                )
                .map_or(Value::Absent, |lane| Value::CcLane(Box::new(lane)))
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
            ProjectField::MasterGranular => {
                let previous = self.master_granular;
                if let Some(amount) = after.as_real() {
                    self.master_granular = amount as f32;
                }
                Value::Real(f64::from(previous))
            }
            ProjectField::AudioMidiBalance => {
                let previous = self.audio_midi_balance;
                if let Some(balance) = after.as_real() {
                    self.audio_midi_balance = balance as f32;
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
                    // ⛔ H1, review item 14 — see `keep_local_states`.
                    keep_local_states(&mut self.master_chain, &previous);
                }
                Value::Chain(Box::new(previous))
            }
            ProjectField::TrackOrder => {
                let previous = std::mem::take(&mut self.track_order);
                if let Value::TrackOrder(order) = after {
                    self.track_order = normalised_order(order, &previous, &self.tracks);
                } else {
                    self.track_order.clone_from(&previous);
                }
                Value::TrackOrder(previous)
            }
            // ⛔ TASK-437S: the launcher's scenes, swapped whole as the markers are.
            ProjectField::Scenes => {
                let previous = std::mem::take(&mut self.scenes);
                if let Value::Scenes(scenes) = after {
                    self.scenes.clone_from(scenes);
                }
                Value::Scenes(previous)
            }
            // ⛔ TASK-437S: the clip groups, swapped whole as the scenes are.
            ProjectField::ClipGroups => {
                let previous = std::mem::take(&mut self.clip_groups);
                if let Value::ClipGroups(groups) = after {
                    self.clip_groups.clone_from(groups);
                }
                Value::ClipGroups(previous)
            }
        }
    }
}

// ── Validation ──────────────────────────────────────────────────────────────

/// Whether an id is present, counting what this operation has already staged.
///
/// ⚠ The staged answer wins when there is one — an entity this operation added
/// exists for the edits after it, and one it removed does not.
/// ⛔ **Writes or removes one keyed entry of a list, and answers what it
/// displaced.**
///
/// ▶ Seven targets — branches, patterns, Katas, lyric sheets, automation lanes,
/// drum lanes and CC lanes — are *a list of whole values, one per key*, and each
/// arm of [`Project::write`] spelled the same steps out by hand, cloning the
/// value it was about to overwrite or remove. Here that value is moved out.
///
/// `after` is `Some` to write — replacing the entry with that key where it
/// stands, or appending a new one — and `None` to remove it. ⚠ `sorted`
/// re-sorts by key after an APPEND only, which is what the lanes need; a
/// replacement keeps its place, exactly as it always did.
fn upsert<T, K: Ord>(
    list: &mut Vec<T>,
    key_of: impl Fn(&T) -> K,
    key: K,
    after: Option<T>,
    sorted: bool,
) -> Option<T> {
    let at = list.iter().position(|item| key_of(item) == key);
    match (after, at) {
        (Some(fresh), Some(index)) => Some(std::mem::replace(&mut list[index], fresh)),
        (Some(fresh), None) => {
            list.push(fresh);
            if sorted {
                list.sort_by_key(&key_of);
            }
            None
        }
        (None, Some(index)) => Some(list.remove(index)),
        (None, None) => None,
    }
}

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

/// ⛔ **One bounded list's staged presence, and how far its length has moved**
/// — CRPA21. See `Staged::lists`.
struct Presence<K> {
    staged: BTreeMap<K, bool>,
    delta: isize,
}

impl<K> Default for Presence<K> {
    fn default() -> Self {
        Self {
            staged: BTreeMap::new(),
            delta: 0,
        }
    }
}

impl<K: Ord + Copy> Presence<K> {
    /// Whether `id` is in the list once the edits so far land.
    fn present(&self, id: K, real: bool) -> bool {
        self.staged.get(&id).copied().unwrap_or(real)
    }

    /// The list's length once the edits so far land.
    fn len(&self, real_len: usize) -> usize {
        real_len.saturating_add_signed(self.delta)
    }

    /// Records that an edit leaves `id` present, or not.
    fn stage(&mut self, id: K, real: bool, now: bool) {
        let was = self.present(id, real);
        self.delta += isize::from(now) - isize::from(was);
        self.staged.insert(id, now);
    }
}

/// ⛔ The four lists a session bounds by count — CRPA21.
#[derive(Default)]
struct StagedLists {
    branches: Presence<crate::id::BranchId>,
    katas: Presence<crate::id::KataId>,
    patterns: Presence<crate::id::PatternId>,
    lyrics: Presence<crate::id::LyricTrackId>,
}

/// ⛔⛔ **AN ORDER IS EXACTLY THE PROJECT'S TRACKS, ONCE EACH** — CRPA2, RC
/// review of 2026-09-24.
///
/// ▶ A track order is written WHOLE, and `Project::tracks` walks it — so a track
/// the list omits is still in the project, counted, saved and playing, and drawn
/// nowhere. ⚠ Two ordinary sequences wrote such a list: a redo of a reorder made
/// before a track was added, and a peer's reorder built before this machine's
/// new track reached them. And the mirror made two machines disagree for good: a
/// peer's reorder naming a track deleted here was refused, so their order
/// changed and this one did not.
///
/// ⛔ **So the write owns the rule**: the incoming ids first, each once and only
/// if it is a track; then every track it omitted, in the order they stood; then
/// any track neither list named, in id order. The result is always a permutation
/// of the tracks, whatever arrived.
fn normalised_order(
    incoming: &[TrackId],
    previous: &[TrackId],
    tracks: &BTreeMap<TrackId, Track>,
) -> Vec<TrackId> {
    let mut seen = BTreeSet::new();
    let mut order = Vec::with_capacity(tracks.len());
    for id in incoming.iter().chain(previous).chain(tracks.keys()) {
        if tracks.contains_key(id) && seen.insert(*id) {
            order.push(*id);
        }
    }
    order
}

#[cfg(test)]
thread_local! {
    /// ⚠ **The work a removal of samples costs, counted** — S-1's gate
    /// (`project/removal_cost.rs`) reads this rather than a clock, which a
    /// busy machine makes flaky: every device whose slots are read on the way
    /// to who plays a source, and every earlier edit compared on the way to
    /// the one a mend writes into. Nothing outside this crate's own tests.
    static SLOT_WORK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Adds `steps` to `SLOT_WORK` — nothing outside this crate's tests.
#[inline]
fn tally(steps: usize) {
    #[cfg(test)]
    SLOT_WORK.with(|work| work.set(work.get() + steps));
    #[cfg(not(test))]
    let _ = steps;
}

#[cfg(test)]
thread_local! {
    /// ⚠ **The work the one-device-one-place check costs, counted** — S-3's
    /// gate (`project/whole_write_cost.rs`): every device of this project
    /// looked at on the way to whether a device a whole write carries already
    /// stands somewhere else. Nothing outside this crate's own tests.
    static ID_WORK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Adds `steps` to `ID_WORK` — nothing outside this crate's tests.
#[inline]
fn tally_ids(steps: usize) {
    #[cfg(test)]
    ID_WORK.with(|work| work.set(work.get() + steps));
    #[cfg(not(test))]
    let _ = steps;
}

/// ⛔⛔ **WHO PLAYS EACH SOURCE AN OPERATION REMOVES** — S-1, the M3
/// closeout's security review (387.2, 2026-10-31).
///
/// ▶ R3-5's check (`Staged::slot_plays`) and F2-6's mend
/// (`Staged::slots_playing`) each walked every device of every track once per
/// removal, so a peer's operation removing a thousand samples walked the
/// project a thousand times, in admit and again in apply, under the session
/// lock of every machine in the room. ⛔ The project's chains are walked once
/// now — when the view is told what the operation removes, and only if the
/// project holds one of them — and every slot list the operation writes is
/// noted as it is absorbed. ⚠ Only the sources the operation removes are
/// recorded: one that removes none notes nothing and walks nothing.
///
/// ⛔⛔ **AND IT KNOWS WHERE EACH ONE STANDS, AND WHICH NOTES STILL HOLD** —
/// R5A-1, the closeout's fifth review round (2026-10-31). ▶ It held only
/// which devices had named a source, so `slots_playing` walked every position
/// of every chain holding one, per removed sample, to find them again — 650 ms
/// for one 13 KB message over chains of 64, against 100 ms over chains of 1.
/// ⚠ Each note now carries the device's place in its chain, and when it was
/// made: a later note of the same device, or its track written whole or
/// removed since, makes the older ones stale — so what answers is exactly the
/// devices whose slots name a source NOW, each at its place, with no slot list
/// read again.
#[derive(Default)]
struct Players {
    /// The sources the operation removes.
    removing: HashSet<AudioSourceId>,
    /// For each of them, every note of a track's device naming it — some
    /// stale (see [`Players::holds`]), dropped when next asked.
    named: HashMap<AudioSourceId, Vec<Noted>>,
    /// When each device's slots were last noted.
    noted: HashMap<(TrackId, crate::id::DeviceId), u64>,
    /// When each track was last written whole, or removed.
    rewritten: HashMap<TrackId, u64>,
    /// ⚠ What orders the notes: one more at every write.
    clock: u64,
    /// The removed sources the master chain's slots name.
    master: HashSet<AudioSourceId>,
}

/// ⛔ One note of [`Players`]: a device naming a removed source, where it
/// stood, and when.
#[derive(Clone, Copy)]
struct Noted {
    track: TrackId,
    device: crate::id::DeviceId,
    /// Its place in the track's chain when it was noted — R5A-1.
    position: usize,
    /// [`Players::clock`] when it was noted.
    at: u64,
}

impl Players {
    /// ⚠ Whether this note still holds: the device has not been noted since,
    /// and its track has not been written whole or removed since.
    fn holds(&self, noted: &Noted) -> bool {
        self.noted.get(&(noted.track, noted.device)) == Some(&noted.at)
            && self
                .rewritten
                .get(&noted.track)
                .is_none_or(|at| noted.at >= *at)
    }

    /// Notes `device`, at `position` on `track`, for every removed source
    /// `slots` name — at `at`, which makes its older notes stale.
    fn note_at(
        &mut self,
        track: TrackId,
        device: crate::id::DeviceId,
        position: usize,
        slots: &[Option<AudioSourceId>],
        at: u64,
    ) {
        self.noted.insert((track, device), at);
        for source in slots.iter().flatten() {
            if self.removing.contains(source) {
                let named = self.named.entry(*source).or_default();
                // ⚠ Once per note, however many of its slots name it.
                if named
                    .last()
                    .is_none_or(|last| (last.track, last.device, last.at) != (track, device, at))
                {
                    named.push(Noted {
                        track,
                        device,
                        position,
                        at,
                    });
                }
            }
        }
    }

    /// One device's slots, written — a `DeviceSamples` edit, or a mend's.
    fn note(
        &mut self,
        track: TrackId,
        device: crate::id::DeviceId,
        position: usize,
        slots: &[Option<AudioSourceId>],
    ) {
        self.clock += 1;
        self.note_at(track, device, position, slots, self.clock);
    }

    /// A track written whole: every device it held before is stale, and every
    /// one it holds now is noted where it stands.
    fn rewrite(&mut self, track: TrackId, devices: &[crate::track::Device]) {
        self.clock += 1;
        let at = self.clock;
        self.rewritten.insert(track, at);
        for (position, device) in devices.iter().enumerate() {
            self.note_at(track, device.id, position, &device.samples, at);
        }
    }

    /// A track removed: nothing on it plays anything.
    fn remove_track(&mut self, track: TrackId) {
        self.clock += 1;
        self.rewritten.insert(track, self.clock);
    }

    /// The removed sources the master chain's slots name, now.
    fn note_master(&mut self, chain: &DeviceChain) {
        self.master.clear();
        for source in chain
            .devices
            .iter()
            .flat_map(|device| device.samples.iter().flatten())
        {
            if self.removing.contains(source) {
                self.master.insert(*source);
            }
        }
    }

    /// ⛔ The project's own chains, walked once — before any edit of the
    /// operation is absorbed, so what it reads is the project as it stands.
    fn walk(&mut self, project: &Project) {
        tally(project.master_chain.devices.len());
        self.note_master(&project.master_chain);
        self.clock += 1;
        let at = self.clock;
        for (id, track) in &project.tracks {
            for (position, device) in track.chain.devices.iter().enumerate() {
                tally(1);
                self.note_at(*id, device.id, position, &device.samples, at);
            }
        }
    }

    /// ⛔ **Every track's device whose slots name `source` now**, each where it
    /// stands — the stale notes dropped on the way, with no slot list read.
    fn playing(&mut self, source: AudioSourceId) -> Vec<Noted> {
        let Some(mut named) = self.named.remove(&source) else {
            return Vec::new();
        };
        named.retain(|noted| self.holds(noted));
        let found = named.clone();
        if !named.is_empty() {
            self.named.insert(source, named);
        }
        found
    }
}

/// ⛔ **One device of a track an operation wrote whole or reached into**, as
/// the later edits of the same gesture see it — see `Staged::devices`.
struct StagedDevice {
    id: crate::id::DeviceId,
    /// How many controls it carries — CRAPP5.
    params: usize,
    /// ⛔ Whether it is one of Wavelyne's own — R3-1: the device-grained
    /// doors open on a stock device only.
    stock: bool,
    /// ⛔ Its slots, when this operation wrote them (a whole track, a
    /// `DeviceSamples`) — R3-5. `None` is as the project holds them, so a knob
    /// turned in the same gesture copies no list.
    samples: Option<Vec<Option<AudioSourceId>>>,
}

impl StagedDevice {
    /// `device` as staged — with its slots when the operation `wrote` it.
    fn of(device: &crate::track::Device, wrote: bool) -> Self {
        Self {
            id: device.id,
            params: device.params.len(),
            stock: device.kind.is_stock(),
            samples: wrote.then(|| device.samples.clone()),
        }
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
    /// ⛔ **The devices of a track this operation wrote whole or reached into**
    /// — see [`StagedDevice`]. A `DeviceParam` after a whole-track edit in the
    /// same gesture is measured against the list that edit left (CRAPP5), a
    /// device door against the kind it left (R3-1), and a source's removal
    /// against the slots it left (R3-5).
    devices: BTreeMap<TrackId, Vec<StagedDevice>>,
    /// ⛔⛔ **WHICH STAGED TRACK HOLDS EACH DEVICE IN [`Self::devices`]** —
    /// S-3, the M3 closeout's security review (387.2, 2026-10-31), sized by
    /// its fifth round. ▶ Kept as `devices` changes, so H1's one-device-one-
    /// place check asks a map rather than walking every staged chain.
    staged_homes: HashMap<crate::id::DeviceId, TrackId>,
    /// ⛔ **Where each of the project's own devices stands** — its track, or
    /// `None` for the master chain — S-3. ▶ Listed once, at the first whole
    /// write that asks: it walked every device of every track per device a
    /// whole track carried, 367 ms for one message over 102,400 devices.
    project_homes: std::cell::OnceCell<HashMap<crate::id::DeviceId, Option<TrackId>>>,
    /// ⛔ **How much each bounded list has grown or shrunk so far in this
    /// operation** — CRPA21.
    ///
    /// ▶ `MAX_BRANCHES` and `MAX_LYRIC_TRACKS` were compared against the list's
    /// length BEFORE the operation, so one operation carrying a thousand
    /// additions checked every one of them against the same starting length.
    /// ⚠ Presence is staged per id — so adding and removing the same id in one
    /// gesture counts once — and the difference from the project is kept as a
    /// running delta, so the bound costs nothing per edit.
    lists: StagedLists,
    /// ⛔ **Who plays each source this operation removes** — S-1, see
    /// [`Players`]: the master chain's too, which R3-5 kept here as the
    /// staged chain's slots. ⚠ Behind a cell for the reason `ceiling` is:
    /// R3-5 asks from `check`, which reads, and an answer drops stale notes.
    players: std::cell::RefCell<Players>,
    /// ⚠ **The two-hour ceiling, worked out once per operation and only if an
    /// edit asks.** It walks the tempo map — up to sixty-four bisection steps
    /// through a ramp — and a marquee move of forty clips used to walk it forty
    /// times. Nothing an operation carries moves it: the checks read the
    /// project's own tempo map, which no edit changes until `write`.
    ceiling: std::cell::OnceCell<u64>,
    /// ⛔ **R3-5 is left to the mend that follows** — R6A-1: the check a
    /// peer's removal is asked before the mend walks the project
    /// (`Project::check_before_the_walk`).
    mending: bool,
    /// ⛔ **The tracks an edit of this operation locks** — read off the edits
    /// once, by [`Self::locking`]; half of [`Self::lockable`].
    locked_here: BTreeSet<TrackId>,
    /// ⛔⛔ **THE TRACKS A LOCK COULD GUARD IN THIS OPERATION** — TASK-393A:
    /// every track locked in the project, and every track an edit of this
    /// operation locks ([`Self::lockable`]). ⚠ Listed only when an edit a lock
    /// guards first asks (EFF#16): a fader frame, a knob turn or a rename never
    /// walks the tracks. Empty — every session that never locks a track — and
    /// no edit is asked anything more (`Self::check_lock`).
    lockable: std::cell::OnceCell<BTreeSet<TrackId>>,
    /// ⛔ **A track's lock as the earlier edits of this operation leave it** —
    /// a lock or an unlock, field or whole, before the edit it guards.
    locks: BTreeMap<TrackId, bool>,
    /// ⛔⛔ **The track a take lands on past its lock** — R2,
    /// [`LockRule::TakeOn`]. ⚠ Only that one: every other is asked as ever.
    passing: Option<TrackId>,
    /// ⛔ **Which of [`Self::lockable`] play each pattern** — their clips' notes
    /// and their rack rows' parts. ⚠ Listed once, at the first note edit that
    /// asks, from the project as the operation found it: a clip cannot be put
    /// on or taken off a locked track by this operation without being refused.
    played_by: std::cell::OnceCell<BTreeMap<MidiSourceId, Vec<TrackId>>>,
    /// ⛔ TASK-437S: the arrangements this operation writes — `Some(current)`,
    /// or `None` for one it removes. See `timelines`.
    arrangements: BTreeMap<crate::id::ArrangementId, Option<bool>>,
    /// ⛔ TASK-437S: this operation is a switch, whose clip edits park and
    /// unpark rather than change a clip — a lock does not refuse them.
    parking: bool,
}

impl<'a> Staged<'a> {
    fn new(project: &'a Project) -> Self {
        Self {
            arrangements: BTreeMap::new(),
            parking: false,
            mending: false,
            project,
            tracks: BTreeMap::new(),
            clips: BTreeMap::new(),
            midi_sources: BTreeMap::new(),
            audio_sources: BTreeMap::new(),
            notes: BTreeMap::new(),
            devices: BTreeMap::new(),
            staged_homes: HashMap::new(),
            project_homes: std::cell::OnceCell::new(),
            lists: StagedLists::default(),
            ceiling: std::cell::OnceCell::new(),
            players: std::cell::RefCell::default(),
            locked_here: BTreeSet::new(),
            lockable: std::cell::OnceCell::new(),
            locks: BTreeMap::new(),
            passing: None,
            played_by: std::cell::OnceCell::new(),
        }
    }

    /// ⛔⛔ **WHICH TRACKS AN EDIT OF `edits` LOCKS** — TASK-393A. See
    /// [`Self::lockable`]. ⚠ A walk of the edits, once per operation; the
    /// project's tracks are walked only if an edit a lock guards asks.
    fn locking(&mut self, edits: &[Edit]) {
        for edit in edits {
            match (&edit.target, &edit.after) {
                (
                    Target::TrackField {
                        id,
                        field: TrackField::Locked,
                    },
                    Value::Bool(true),
                ) => {
                    self.locked_here.insert(*id);
                }
                (Target::Track { id }, Value::Track(track)) if track.locked => {
                    self.locked_here.insert(*id);
                }
                _ => {}
            }
        }
    }

    /// ⛔ **The tracks a lock could guard in this operation**: every track
    /// locked in the project and every one an edit of it locks — listed once,
    /// at the first edit a lock guards (see the field).
    fn lockable(&self) -> &BTreeSet<TrackId> {
        self.lockable.get_or_init(|| {
            self.project
                .tracks
                .values()
                .filter(|track| track.locked)
                .map(|track| track.id)
                .chain(self.locked_here.iter().copied())
                .collect()
        })
    }

    /// Whether `track` is locked once the edits before this one land.
    fn is_locked(&self, track: TrackId) -> bool {
        self.locks.get(&track).copied().unwrap_or_else(|| {
            self.project
                .tracks
                .get(&track)
                .is_some_and(|held| held.locked)
        })
    }

    /// ⛔ **Whether `track`'s lock guards it from this operation** — locked
    /// once the edits before this one land, and not the track a take lands on
    /// past its lock (R2, [`Self::passing`]).
    fn guards(&self, track: TrackId) -> bool {
        self.passing != Some(track) && self.lockable().contains(&track) && self.is_locked(track)
    }

    /// ⛔ **The refusal for `track`, if it is locked.**
    fn refuse_if_locked(&self, track: TrackId) -> Result<(), ApplyError> {
        if !self.guards(track) {
            return Ok(());
        }
        Err(ApplyError::locked(
            track,
            self.project
                .tracks
                .get(&track)
                .map_or("a track", |held| held.name.as_str()),
        ))
    }

    /// ⛔ **The refusal for a pattern's notes, if a locked track plays them** —
    /// through a clip on it, or as its rack row's part.
    fn refuse_if_plays_locked(&self, source: MidiSourceId) -> Result<(), ApplyError> {
        if self.lockable().is_empty() {
            return Ok(());
        }
        let played_by = self.played_by.get_or_init(|| {
            let mut played_by: BTreeMap<MidiSourceId, Vec<TrackId>> = BTreeMap::new();
            let project = self.project;
            for track in self.lockable() {
                for clip in project.clips_on(*track) {
                    if let Some(source) = clip.content.midi_source() {
                        played_by.entry(source).or_default().push(*track);
                    }
                }
            }
            for row in project.patterns.iter().flat_map(|pattern| &pattern.rows) {
                if !self.lockable().contains(&row.track) {
                    continue;
                }
                let clip_source = row
                    .clip
                    .and_then(|clip| project.clips.get(&clip))
                    .and_then(|clip| clip.content.midi_source());
                for source in row.part.into_iter().chain(clip_source) {
                    played_by.entry(source).or_default().push(row.track);
                }
            }
            played_by
        });
        for track in played_by.get(&source).into_iter().flatten() {
            self.refuse_if_locked(*track)?;
        }
        Ok(())
    }

    /// ⛔⛔ **A LOCKED TRACK'S NOTES AND CLIPS STAY AS THEY ARE** — TASK-393A
    /// (owner, 2026-11-02). The one place this machine's own gestures, undos
    /// and redos are asked it — ⛔⛔ and never a peer's operation or a replay
    /// of what was admitted (R1, [`LockRule`]).
    ///
    /// ⚠ **What it guards**: a clip on a locked track — written whole, moved
    /// off it or onto it, or any field of it; a pattern's notes, controller
    /// lanes and fields when a locked track plays them; a locked track's rows
    /// in the Pattern Rack; and the locked track's own removal. ⚠ **What it
    /// leaves free**: the lock itself, the track's name, colour, fader, pan,
    /// mute, solo, knobs, devices and routing — every other track field and
    /// whole-track write — and every other track.
    fn check_lock(&self, edit: &Edit) -> Result<(), ApplyError> {
        // ⚠ Only the arms below ask [`Self::lockable`] — every other edit (a
        // fader, a knob, a rename) passes without the tracks being walked.
        match (&edit.target, &edit.after) {
            (Target::Track { id }, Value::Absent) => self.refuse_if_locked(*id),
            // ⛔ TASK-437S: a switch's clips are parked and unparked, unchanged.
            (Target::Clip { .. }, _) if self.parking => Ok(()),
            (Target::Clip { id }, after) => {
                if let Some(track) = self.clip_track(*id) {
                    self.refuse_if_locked(track)?;
                }
                match after {
                    Value::Clip(clip) => self.refuse_if_locked(clip.track_id),
                    _ => Ok(()),
                }
            }
            (Target::ClipField { id, .. }, _) => match self.clip_track(*id) {
                Some(track) => self.refuse_if_locked(track),
                None => Ok(()),
            },
            (
                Target::MidiSource { id: source }
                | Target::MidiSourceField { id: source, .. }
                | Target::Note { source, .. }
                | Target::NoteField { source, .. }
                | Target::CcLane { source, .. },
                _,
            ) => self.refuse_if_plays_locked(*source),
            (Target::Pattern { id }, after) => self.check_locked_rows(*id, after),
            _ => Ok(()),
        }
    }

    /// The track a clip sits on once the edits before this one land.
    fn clip_track(&self, id: ClipId) -> Option<TrackId> {
        match self.clips.get(&id) {
            Some(staged) => staged.as_ref().map(|clip| clip.track_id),
            None => self.project.clips.get(&id).map(|clip| clip.track_id),
        }
    }

    /// ⛔ **A locked track's rows in a pattern, exactly as they were** — added,
    /// taken out or changed, each is its part's notes changing. ⚠ Compared as a
    /// set, so the rows' order — the producer's drawing order — stays free.
    fn check_locked_rows(&self, id: crate::id::PatternId, after: &Value) -> Result<(), ApplyError> {
        if self.lockable().is_empty() {
            return Ok(());
        }
        let locked = |row: &&crate::pattern::PatternRow| self.guards(row.track);
        let before: Vec<&crate::pattern::PatternRow> = self
            .project
            .patterns
            .iter()
            .find(|pattern| pattern.id == id)
            .into_iter()
            .flat_map(|pattern| &pattern.rows)
            .filter(locked)
            .collect();
        let mut left: Vec<&crate::pattern::PatternRow> = match after {
            Value::Pattern(pattern) => pattern.rows.iter().filter(locked).collect(),
            _ => Vec::new(),
        };
        for row in before {
            match left.iter().position(|kept| *kept == row) {
                Some(at) => {
                    left.swap_remove(at);
                }
                None => return self.refuse_if_locked(row.track),
            }
        }
        match left.first() {
            Some(row) => self.refuse_if_locked(row.track),
            None => Ok(()),
        }
    }

    /// ⚠ This view, told which sources `edits` remove — S-1: the only ones
    /// [`Players`] records, and so the only ones [`Self::slot_plays`] and
    /// [`Self::slots_playing`] may be asked about. ⛔ The project is walked
    /// here, before any edit is absorbed, when it holds one of them: a source
    /// it does not hold is named by no slot of its own (`check_sources` on
    /// every write, `repair_slots` on every file), so nothing need be walked.
    fn removing(mut self, edits: &[Edit]) -> Self {
        let players = self.players.get_mut();
        players.removing = edits
            .iter()
            .filter_map(|edit| match (&edit.target, &edit.after) {
                (Target::AudioSource { id }, Value::Absent) => Some(*id),
                _ => None,
            })
            .collect();
        if players
            .removing
            .iter()
            .any(|id| self.project.audio_sources.contains_key(id))
        {
            players.walk(self.project);
        }
        self
    }

    /// ⛔ **How many controls a device carries once the edits before this one
    /// land** — CRAPP5. `None` when the device is not in that track's chain.
    fn params_len(&self, track: TrackId, device: crate::id::DeviceId) -> Option<usize> {
        match self.devices.get(&track) {
            Some(devices) => devices
                .iter()
                .find(|each| each.id == device)
                .map(|each| each.params),
            None => self.project.tracks.get(&track).and_then(|held| {
                held.chain
                    .devices
                    .iter()
                    .find(|found| found.id == device)
                    .map(|found| found.params.len())
            }),
        }
    }

    /// ⛔ **Whether a device is a stock one once the edits before this one
    /// land** — R3-1. `None` when it is not in that track's chain.
    fn device_is_stock(&self, track: TrackId, device: crate::id::DeviceId) -> Option<bool> {
        match self.devices.get(&track) {
            Some(devices) => devices
                .iter()
                .find(|each| each.id == device)
                .map(|each| each.stock),
            None => self.project.tracks.get(&track).and_then(|held| {
                held.chain
                    .devices
                    .iter()
                    .find(|found| found.id == device)
                    .map(|found| found.kind.is_stock())
            }),
        }
    }

    /// ⛔⛔ **THE DEVICE-GRAINED DOORS OPEN ON A STOCK DEVICE ONLY** — R3-1,
    /// the M3 review of 2026-10-31 (SEC-R1, brought back by TASK-378).
    ///
    /// ▶ `Target::DeviceState`'s check asked only that the track was there, and
    /// `Value::State` crosses a room whole — so a peer running a modified build
    /// replaced a HOSTED plugin's vendor blob on this machine, round the strip
    /// `Sync::admit` makes of a whole track, and the plugin was handed it at its
    /// next reload. `Target::DeviceSamples` is the same door. ⚠ A device that
    /// is not there lands nowhere rather than being refused, as a control's
    /// does: a peer's edit racing a removal is honest.
    fn require_stock(
        &self,
        edit: &Edit,
        track: TrackId,
        device: crate::id::DeviceId,
    ) -> Result<(), ApplyError> {
        if self.device_is_stock(track, device) == Some(false) {
            return Err(ApplyError::WrongValue {
                target: format!("{:?}", edit.target),
                value: "a device's own data or files — a hosted plugin's are its own, and \
                        never written by an edit"
                    .to_owned(),
            });
        }
        Ok(())
    }

    /// ⛔⛔ **EVERY SOURCE A DEVICE'S SLOTS NAME IS IN THE PROJECT** once the
    /// edits before this one land — TASK-380D's rule, and R3-6's: held on
    /// `Target::DeviceSamples` and wherever a device arrives whole (a track,
    /// the master chain). ⚠ A dangling slot is a pad that sounds nothing with
    /// nothing to say why.
    fn check_sources<'s>(
        &self,
        mut slots: impl Iterator<Item = &'s AudioSourceId>,
    ) -> Result<(), ApplyError> {
        match slots.find(|id| !self.audio_source_exists(**id)) {
            Some(missing) => Err(ApplyError::OutOfRange {
                what: "a device's samples".to_owned(),
                detail: format!("the source {missing} is not in the project"),
            }),
            None => Ok(()),
        }
    }

    /// ⛔⛔ **WHETHER A DEVICE'S SLOT STILL PLAYS THIS SOURCE** once the edits
    /// before this one land — R3-5, the M3 review of 2026-10-31.
    ///
    /// ▶ [`Self::source_in_use`] counts clips, and a sample only a pad or a
    /// sampler's slot played could be removed — by a peer, or a per-author undo
    /// of the gesture that added it — leaving the slot naming nothing. ⚠
    /// Through the staged view, as the clips are: a track this operation
    /// removed plays nothing, and a slot it rewrote plays what it now names —
    /// which is what lets the undo of an assignment (the slot back, then the
    /// source out) land.
    ///
    /// ⛔ S-1, the M3 closeout's security review (387.2, 2026-10-31): **asked
    /// of [`Players`], not of a walk per removal** — and not at all for a
    /// source that is not here. No slot names one: `check_sources` holds every
    /// write to that, and `repair_slots` every file. ⚠ R5A-1: a note that
    /// still holds is a device whose slots name it now, so nothing is read.
    fn slot_plays(&self, source: AudioSourceId) -> bool {
        if !self.audio_source_exists(source) {
            return false;
        }
        if self.master_plays(source) {
            return true;
        }
        let mut players = self.players.borrow_mut();
        debug_assert!(
            players.removing.contains(&source),
            "only a source this operation removes is recorded"
        );
        !players.playing(source).is_empty()
    }

    /// ⛔ **Whether the master chain's slots still play `source`** once the
    /// edits before this one land — R3-5, asked of [`Players`] (S-1), which
    /// holds what the master chain's slots name as each write of it is
    /// absorbed. ⚠ Only for a source this operation removes.
    fn master_plays(&self, source: AudioSourceId) -> bool {
        let players = self.players.borrow();
        debug_assert!(
            players.removing.contains(&source),
            "only a source this operation removes is recorded"
        );
        players.master.contains(&source)
    }

    /// ⛔ **Every track's device whose slots still play `source`** once the
    /// edits before this one land — F2-6, in the order the tracks and their
    /// chains stand: the project's tracks by id, then the ones this operation
    /// adds, each chain in its own order. Answers each one's track, its id and
    /// its place in that track's chain (see [`Self::device_at`]).
    ///
    /// ⛔ S-1: asked of [`Players`], not of a walk of every device. ⛔⛔ R5A-1,
    /// the closeout's fifth review round: **and each one found where it was
    /// noted standing**, in one step — it walked every position of every chain
    /// holding one, per removed sample. ⚠ Searched for only if it is not
    /// there, which nothing in one operation does but a whole write of its
    /// track — and that notes it again where it now stands. ⚠ Only for a
    /// source this operation removes.
    fn slots_playing(&self, source: AudioSourceId) -> Vec<(TrackId, crate::id::DeviceId, usize)> {
        let noted = {
            let mut players = self.players.borrow_mut();
            debug_assert!(
                players.removing.contains(&source),
                "only a source this operation removes is recorded"
            );
            players.playing(source)
        };
        let mut found: Vec<(bool, TrackId, usize, crate::id::DeviceId)> = noted
            .iter()
            .filter_map(|each| {
                let position = self.locate(each.track, each.device, each.position)?;
                Some((
                    !self.project.tracks.contains_key(&each.track),
                    each.track,
                    position,
                    each.device,
                ))
            })
            .collect();
        found.sort_unstable();
        found.dedup();
        found
            .into_iter()
            .map(|(_, track, position, device)| (track, device, position))
            .collect()
    }

    /// ⚠ **Where `device` stands in `track`'s chain** once the edits before
    /// this one land — asked at `position` first (R5A-1), and the chain
    /// searched only if it is not there. `None` when it is in neither.
    fn locate(
        &self,
        track: TrackId,
        device: crate::id::DeviceId,
        position: usize,
    ) -> Option<usize> {
        let at = |place: usize| {
            self.device_at(track, place)
                .is_some_and(|(id, _, _)| id == device)
        };
        if at(position) {
            return Some(position);
        }
        (0..self.chain_len(track)).find(|place| at(*place))
    }

    /// ⚠ How many devices `track`'s chain holds once the edits before this one
    /// land — none for a track that is not there.
    fn chain_len(&self, track: TrackId) -> usize {
        if matches!(self.tracks.get(&track), Some(false)) {
            return 0;
        }
        match self.devices.get(&track) {
            Some(staged) => staged.len(),
            None => self
                .project
                .tracks
                .get(&track)
                .map_or(0, |held| held.chain.devices.len()),
        }
    }

    /// ⚠ **The device at `position` in `track`'s chain** once the edits before
    /// this one land: its id, the slots it holds then, and whether it is a
    /// stock device. `None` past the chain's end, or for a track that is not
    /// there.
    fn device_at(
        &self,
        track: TrackId,
        position: usize,
    ) -> Option<(crate::id::DeviceId, &[Option<AudioSourceId>], bool)> {
        tally(1);
        if matches!(self.tracks.get(&track), Some(false)) {
            return None;
        }
        let held = self
            .project
            .tracks
            .get(&track)
            .map(|found| found.chain.devices.as_slice());
        match self.devices.get(&track) {
            Some(staged) => {
                let each = staged.get(position)?;
                let slots = match &each.samples {
                    Some(slots) => slots.as_slice(),
                    // ⚠ As the project holds them: the device at the same
                    // place, which is where `reach` copied it from — or,
                    // failing that, the one of the same id.
                    None => held
                        .and_then(|devices| {
                            devices
                                .get(position)
                                .filter(|found| found.id == each.id)
                                .or_else(|| devices.iter().find(|found| found.id == each.id))
                        })
                        .map_or(&[][..], |found| found.samples.as_slice()),
                };
                Some((each.id, slots, each.stock))
            }
            None => held?
                .get(position)
                .map(|device| (device.id, device.samples.as_slice(), device.kind.is_stock())),
        }
    }

    /// ⚠ The staged devices of `track`, taken from the project the first time
    /// an edit reaches into one of them without writing the track whole —
    /// each at home there (S-3), as it is in the project.
    fn reach(&mut self, track: TrackId) -> Option<&mut Vec<StagedDevice>> {
        if !self.devices.contains_key(&track) {
            let held: Vec<StagedDevice> = self
                .project
                .tracks
                .get(&track)
                .map(|found| {
                    found
                        .chain
                        .devices
                        .iter()
                        .map(|each| StagedDevice::of(each, false))
                        .collect()
                })
                .unwrap_or_default();
            for each in &held {
                self.staged_homes.insert(each.id, track);
            }
            self.devices.insert(track, held);
        }
        self.devices.get_mut(&track)
    }

    /// ⛔ **Whether this source is still played by a clip once the edits before
    /// this one land** — CRPA12.
    ///
    /// ⚠ The project's count from the index, corrected by every clip this
    /// operation has already staged: a clip it removed or repointed no longer
    /// plays the source, and one it added or repointed at it does. ▶ That is
    /// what lets `delete_take` remove a take and its audio in one gesture while
    /// refusing the same removal when a copy elsewhere still plays it.
    fn source_in_use(&self, plays: impl Fn(&Clip) -> bool, real_users: usize) -> bool {
        let mut users = real_users;
        for (id, staged) in &self.clips {
            if self.project.clips.get(id).is_some_and(&plays) {
                users = users.saturating_sub(1);
            }
            if staged.as_deref().is_some_and(&plays) {
                users += 1;
            }
        }
        users > 0
    }

    /// ⛔ **Refuses an addition that would carry a list past its bound** —
    /// CRPA21. `present` is whether the id is in the list once the earlier
    /// edits land; `len` is the list's length at that point.
    fn check_bound(present: bool, len: usize, max: usize, what: &str) -> Result<(), ApplyError> {
        if !present && len >= max {
            return Err(ApplyError::OutOfRange {
                what: what.to_owned(),
                detail: format!("a session holds at most {max}"),
            });
        }
        Ok(())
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

    /// Records what an edit that has already passed [`Self::check`] will do —
    /// or that the mend made or mended (F2-6).
    ///
    /// ⛔ S-1: **and every slot list it writes is noted in [`Players`]**, the
    /// mend's own too (R5A-1): a slot the mend emptied makes that device's
    /// older notes stale, so a later removal finds it no longer playing
    /// without reading its slots again.
    fn absorb(&mut self, edit: &Edit) {
        let noting = !self.players.get_mut().removing.is_empty();
        match (&edit.target, &edit.after) {
            (Target::Track { id }, after) => {
                self.tracks.insert(*id, !after.is_absent());
                // ⛔ TASK-393A: a whole write carries the lock; a removal has none.
                self.locks
                    .insert(*id, matches!(after, Value::Track(track) if track.locked));
                // ⛔ CRAPP5: the control counts a later `DeviceParam` reads —
                // and R3-1/R3-5: the kinds and the slots.
                let devices: Vec<StagedDevice> = match after {
                    Value::Track(track) => track
                        .chain
                        .devices
                        .iter()
                        .map(|device| StagedDevice::of(device, true))
                        .collect(),
                    _ => Vec::new(),
                };
                // ⛔ S-3: the devices it staged before leave; the ones it
                // holds now are at home here.
                if let Some(before) = self.devices.get(id) {
                    for each in before {
                        if self.staged_homes.get(&each.id) == Some(id) {
                            self.staged_homes.remove(&each.id);
                        }
                    }
                }
                for each in &devices {
                    self.staged_homes.insert(each.id, *id);
                }
                self.devices.insert(*id, devices);
                if noting {
                    let players = self.players.get_mut();
                    match after {
                        Value::Track(track) => players.rewrite(*id, &track.chain.devices),
                        _ => players.remove_track(*id),
                    }
                }
            }
            // ⛔ R3: a completed list is what a later `DeviceParam` in the same
            // gesture is measured against — the knob the completion was for.
            (Target::DeviceParams { track, device }, Value::Params(values)) => {
                if let Some(slot) = self
                    .reach(*track)
                    .and_then(|devices| devices.iter_mut().find(|each| each.id == *device))
                {
                    slot.params = values.len();
                }
            }
            // ⛔ R3-5: the files a later removal of a source is measured
            // against — and where the device stands, for R5A-1.
            (Target::DeviceSamples { track, device }, Value::Samples(slots)) => {
                let placed = self.reach(*track).and_then(|devices| {
                    let position = devices.iter().position(|each| each.id == *device)?;
                    if let Some(slot) = devices.get_mut(position) {
                        slot.samples = Some(slots.clone());
                    }
                    Some(position)
                });
                if let (true, Some(position)) = (noting, placed) {
                    self.players
                        .get_mut()
                        .note(*track, *device, position, slots);
                }
            }
            // ⛔ R3-5: and the master chain's, when it is written whole.
            (
                Target::ProjectField {
                    field: ProjectField::MasterChain,
                },
                Value::Chain(chain),
            ) => {
                if noting {
                    self.players.get_mut().note_master(chain);
                }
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
            // ⛔ **The four bounded lists** — CRPA21. Presence per id, so the
            // bound in `check` counts what this operation has already added.
            (Target::Branch { id }, after) => {
                let real = self.project.branches.iter().any(|held| held.id == *id);
                self.lists.branches.stage(*id, real, !after.is_absent());
            }
            (Target::Kata { id }, after) => {
                let real = self.project.katas.iter().any(|held| held.id == *id);
                self.lists.katas.stage(*id, real, !after.is_absent());
            }
            (Target::Pattern { id }, after) => {
                let real = self.project.patterns.iter().any(|held| held.id == *id);
                self.lists.patterns.stage(*id, real, !after.is_absent());
            }
            (Target::Lyrics { id }, after) => {
                let real = self.project.lyrics.iter().any(|held| held.id == *id);
                self.lists.lyrics.stage(*id, real, !after.is_absent());
            }
            // ⛔ TASK-437S: which arrangements stand, and which is current.
            (Target::Arrangement { id }, after) => self.absorb_arrangement(*id, after),
            // ⛔ TASK-393A: a lock or an unlock guards the edits after it.
            (
                Target::TrackField {
                    id,
                    field: TrackField::Locked,
                },
                Value::Bool(on),
            ) => {
                self.locks.insert(*id, *on);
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
        let ceiling = *self.ceiling.get_or_init(|| length::max_ticks(ppq, map));
        // ⚠ `length::fits`, with the ceiling it would have worked out again.
        if tick <= ceiling {
            Ok(())
        } else {
            Err(ApplyError::OutOfRange {
                what: "the timeline".to_owned(),
                detail: length::too_long(tick, ppq, map),
            })
        }
    }

    /// ⛔⛔ **ONE DEVICE ID IS ONE DEVICE** — H1, review item 15 (2026-09-25).
    ///
    /// ▶ Nothing refused two tracks carrying the same `DeviceId`, and a hostile
    /// file or a peer's whole-track write could do it. The application keys every
    /// plugin's sandbox and voice by that id, so two plan nodes then shared ONE
    /// voice — one plugin processing two tracks' audio, and a removal on one
    /// track taking the other's plugin away.
    ///
    /// ⚠ Checked against the project as the edits before this one leave it: a
    /// track this same operation rewrote or removed counts as it now stands.
    /// `owner` is the track whose chain this is — `None` for the master chain.
    fn check_device_ids(
        &self,
        chain: &DeviceChain,
        owner: Option<TrackId>,
    ) -> Result<(), ApplyError> {
        let mut seen = BTreeSet::new();
        for device in &chain.devices {
            if !seen.insert(device.id) || self.device_elsewhere(device.id, owner) {
                return Err(ApplyError::OutOfRange {
                    what: "a device".to_owned(),
                    detail: format!(
                        "{} is already in another place in this project, and one device \
                         cannot be in two",
                        device.id
                    ),
                });
            }
        }
        Ok(())
    }

    /// Whether `device` sits in any chain but `owner`'s once the edits before
    /// this one land — see [`Self::check_device_ids`]. ⚠ The project's master
    /// chain counts as elsewhere for a track's chain; a write of the master
    /// chain is measured against the tracks only.
    ///
    /// ⛔⛔ **LOOKED UP, NOT WALKED** — S-3, the M3 closeout's security review
    /// (387.2, 2026-10-31), sized by its fifth round. ▶ It walked every device
    /// of every track for each device a whole write carried: one 248 KB
    /// message of whole tracks, refused by its last edit (no strike, so free to
    /// repeat), cost 367 ms over 102,400 devices here against 2.6 ms over
    /// 1,024. ⚠ The same answers: a track this operation staged answers as it
    /// now stands ([`Self::staged_homes`]); any other is the project's
    /// ([`Self::project_homes`], listed once), unless this operation staged or
    /// removed it.
    fn device_elsewhere(&self, device: crate::id::DeviceId, owner: Option<TrackId>) -> bool {
        tally_ids(1);
        if self
            .staged_homes
            .get(&device)
            .is_some_and(|track| Some(*track) != owner)
        {
            return true;
        }
        let homes = self.project_homes.get_or_init(|| {
            let mut homes = HashMap::new();
            for held in &self.project.master_chain.devices {
                tally_ids(1);
                homes.insert(held.id, None);
            }
            for (id, track) in &self.project.tracks {
                for held in &track.chain.devices {
                    tally_ids(1);
                    homes.insert(held.id, Some(*id));
                }
            }
            homes
        });
        match homes.get(&device) {
            Some(Some(track)) => {
                Some(*track) != owner
                    && !self.devices.contains_key(track)
                    && !matches!(self.tracks.get(track), Some(false))
            }
            Some(None) => owner.is_some(),
            None => false,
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

            // ⛔⛔ **A SOURCE A CLIP STILL PLAYS DOES NOT LEAVE** — CRPA12, RC
            // review of 2026-09-24.
            //
            // ▶ `ops::delete_take` counted the other users of a take's audio on
            // the take's own track only, and `duplicate_clips`/`move_clips_to`
            // put a source on other tracks — so deleting a take removed the
            // audio a copy elsewhere was playing, and that copy pointed at
            // nothing, silent and unrelinkable. ⚠ Refused HERE rather than only
            // counted right in the builder, so a file's log, a peer and any
            // future builder cannot strand a clip either. ⚠ Counted through the
            // staged view: a clip this same operation removes or repoints no
            // longer plays the source, which is what lets a take and its audio
            // leave in one gesture.
            (Target::AudioSource { id }, Value::Absent) => {
                let plays = |clip: &Clip| clip.content.audio_source() == Some(*id);
                if self.source_in_use(plays, self.project.audio_placements_of(*id)) {
                    return Err(ApplyError::InUse(format!("set of samples {id}")));
                }
                // ⛔⛔ R3-5: and a pad or a sampler's slot is a user too. ⚠
                // R6A-1: unless the mend that empties them is still to come.
                if !self.mending && self.slot_plays(*id) {
                    return Err(ApplyError::InUse(format!(
                        "set of samples {id}, on a device's slot"
                    )));
                }
                Ok(())
            }
            (Target::MidiSource { id }, Value::Absent) => {
                let plays = |clip: &Clip| clip.content.midi_source() == Some(*id);
                if self.source_in_use(plays, self.project.placements_of(*id)) {
                    return Err(ApplyError::InUse(format!("pattern {id}")));
                }
                Ok(())
            }

            // ⛔ TASK-437S: the arrangement on the timeline is never deleted.
            (Target::Arrangement { id }, Value::Absent) => self.check_arrangement_removal(*id),

            // Any other removal is allowed; the target simply may not be there.
            (_, Value::Absent) => Ok(()),

            // ⛔⛔ TASK-437S — an arrangement whole, or its name; see `timelines`.
            (Target::Arrangement { id }, Value::Arrangement(entry)) => {
                self.check_arrangement(*id, entry)
            }
            (Target::ArrangementName { id }, Value::Text(name)) => {
                self.check_arrangement_name(*id, name)
            }

            // ⛔⛔ **A TRACK ORDER NAMING A TRACK THAT IS NOT HERE IS NO LONGER
            // REFUSED** — CRPA2, RC review of 2026-09-24.
            //
            // ▶ This arm used to refuse it, on the grounds that an order naming
            // a missing track would leave `tracks()` short. ⚠ The refusal was
            // the divergence: a peer's reorder, built before this machine's
            // delete reached them, landed on their machine and was refused on
            // this one — so the two orders differed for good. ⛔ The write arm
            // now drops ids that are not tracks and appends every track the
            // order omits (see `normalised_order`), so no order can leave
            // `tracks()` short whatever it names — and all that is left to
            // refuse is a list too long to be anybody's arrangement.
            (
                Target::ProjectField {
                    field: ProjectField::TrackOrder,
                },
                Value::TrackOrder(order),
            ) => {
                if order.len() > MAX_TRACK_ORDER {
                    return Err(ApplyError::OutOfRange {
                        what: "the track order".to_owned(),
                        detail: format!(
                            "{} entries, and an order holds at most {MAX_TRACK_ORDER}",
                            order.len()
                        ),
                    });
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
            // ⛔ H1, review item 15: the master chain's devices are devices too,
            // and one id is one device — see `check_device_ids`.
            (
                Target::ProjectField {
                    field: ProjectField::MasterChain,
                },
                Value::Chain(chain),
            ) => {
                check_project_field(ProjectField::MasterChain, &edit.after)?;
                // ⛔ R3-6: every slot names a source that is here.
                self.check_sources(slots_of(chain))?;
                self.check_device_ids(chain, None)
            }
            (Target::ProjectField { field }, value) => check_project_field(*field, value),

            (Target::Track { id }, Value::Track(track)) => {
                // ⛔ **The value's own id must match the target it lands at.**
                // Otherwise a hostile file leaves `tracks[k].id != k`, and every
                // later operation addressing that track by its own id finds
                // nothing — a track that draws, plays, and cannot be edited.
                check_identity(*id, track.id, "track")?;
                // ⛔⛔ **EVERYTHING INSIDE THE TRACK, NOT ONLY ITS OWN FIELDS** —
                // CRPA14. ▶ This arm checked the name, the gain, the pan, the
                // chain's shape and the drum lanes, and nothing else: a whole
                // track could carry an automation point at 1000 (+60 dB on the
                // audio thread), a send at 1000 dB, a `NaN` device control or an
                // overlapping comp straight past checks that existed for every
                // one of them on their own targets.
                check_track(track)?;
                // ⛔⛔ R3-6: every slot names a source that is here — the rule
                // `Target::DeviceSamples` keeps, at the door a whole track uses.
                self.check_sources(slots_of(&track.chain))?;
                // ⛔ H1, review item 15: one device id is one device.
                self.check_device_ids(&track.chain, Some(*id))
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
            // ⚠ **The index is bounded by the same constant `chain::set_param`
            // checks**, which is a guard against a file claiming four billion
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
                self.require_track(*track)?;
                // ⛔⛔ **PAST THE DEVICE'S LIST IS REFUSED, NEVER PADDED** —
                // CRAPP5's root, RC review of 2026-09-24 (found by D2). ▶ The
                // write arm grew a short list to fit, filling the gap with 0.0 —
                // and the model cannot know a device's defaults: on a factory
                // instrument saved with an empty list, turning control 3 wrote
                // controls 0..2 as zero (Engine 0, a Cello become a Wavetable),
                // and undo restored only control 3. ⚠ A short list is completed
                // WHOLE by whoever knows the defaults (`chain::set_param_completing`
                // for a knob — R3 — and `chain::set_params` for a recipe); a
                // device not in the chain still lands nowhere rather than being
                // refused, because a peer's turn racing a removal is honest.
                if let Some(count) = self.params_len(*track, *device) {
                    if *index as usize >= count {
                        return Err(ApplyError::OutOfRange {
                            what: "a device control".to_owned(),
                            detail: format!(
                                "control {index}, and that device holds {count} — a short list \
                                 is completed whole (`chain::set_param_completing`), never padded \
                                 with zeros"
                            ),
                        });
                    }
                }
                Ok(())
            }

            // ⛔⛔ **EVERY CONTROL OF ONE DEVICE** — R3, see [`Target::DeviceParams`].
            //
            // ⚠ The same three checks a control and a whole chain get: finite
            // numbers (a NaN reaches the DSP as a coefficient), no more than
            // `MAX_DEVICE_PARAMS` (the bound against a file claiming a billion),
            // and a track that is there. A device not in its chain lands
            // nowhere, as a single control's does.
            (Target::DeviceParams { track, .. }, Value::Params(values)) => {
                if values.iter().any(|value| !value.is_finite()) {
                    return Err(ApplyError::WrongValue {
                        target: format!("{:?}", edit.target),
                        value: "finite reals".to_owned(),
                    });
                }
                if values.len() > crate::chain::MAX_DEVICE_PARAMS {
                    return Err(ApplyError::OutOfRange {
                        what: "a device's controls".to_owned(),
                        detail: format!(
                            "{}, and a device has at most {}",
                            values.len(),
                            crate::chain::MAX_DEVICE_PARAMS
                        ),
                    });
                }
                self.require_track(*track)
            }
            // ⛔⛔ **THE FILES ONE DEVICE PLAYS** — TASK-380D. ⚠ Bounded, and
            // every source it names must be in the project: a dangling slot
            // would be a pad that sounds nothing with nothing to say why. ⛔
            // R3-1: a stock device's — see `require_stock`.
            (Target::DeviceSamples { track, device }, Value::Samples(slots)) => {
                check_slot_count(slots.len())?;
                self.check_sources(slots.iter().flatten())?;
                self.require_track(*track)?;
                self.require_stock(edit, *track, *device)
            }
            // ⛔⛔ **ONE DEVICE'S OWN DATA** — TASK-378, see
            // [`Target::DeviceState`]. ⚠ Bounded here, at the edge, against a
            // file or a peer claiming megabytes; what the bytes MEAN is the
            // device's to judge (`StockDevice::load_state` refuses what it
            // cannot read whole). ⛔⛔ R3-1: and only a STOCK device's — a
            // hosted plugin's blob is never written by an edit
            // (`require_stock`).
            (Target::DeviceState { track, device }, Value::State(bytes)) => {
                check_stock_state(bytes.len())?;
                self.require_track(*track)?;
                self.require_stock(edit, *track, *device)
            }
            (Target::Clip { id }, Value::Clip(clip)) => self.check_clip(*id, clip, true),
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
                self.check_midi_source(*id, source)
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
                //
                // ⛔ **Counted AFTER the earlier edits of this operation** —
                // CRPA21. It was compared against the length before the
                // operation, so one operation carrying a thousand branches
                // checked each against the same starting length and landed all
                // of them.
                let real = self.project.branches.iter().any(|held| held.id == *id);
                Self::check_bound(
                    self.lists.branches.present(*id, real),
                    self.lists.branches.len(self.project.branches.len()),
                    crate::rewind::MAX_BRANCHES,
                    "the branches",
                )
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
                // ⛔ **The bound is the MODEL's** — CRPA21. ▶ `MAX_PATTERNS` was
                // enforced only by the application's own gesture, which a file's
                // log and a peer never pass through.
                let real = self.project.patterns.iter().any(|held| held.id == *id);
                Self::check_bound(
                    self.lists.patterns.present(*id, real),
                    self.lists.patterns.len(self.project.patterns.len()),
                    crate::pattern::MAX_PATTERNS,
                    "the patterns",
                )?;
                // ⛔⛔ **A ROW NAMING A TRACK OR A CLIP THAT IS NOT HERE IS
                // ACCEPTED, AND IS INERT** — S1, review of 2026-09-25 (item 1).
                //
                // ▶ Every row had to name a track this project has (CRPA6 then
                // narrowed that to rows that changed). ⚠ In a room that is the
                // divergence: a peer adds a row for a track in the same instant
                // somebody removes it — the row lands on every machine the
                // removal had not reached and was refused on the ones it had, so
                // the pattern differed for good. ⛔ A row naming nothing draws
                // nothing (`patternrack::view` skips it) and plays nothing (rows
                // are never rendered — clips are), so it is accepted everywhere
                // alike; and because it is KEPT, an undo of the removal brings
                // the row back to life with the track. ⚠ What a pattern is still
                // checked for is its shape: its bounds and one row per track.
                Ok(())
            }

            // ⛔⛔ **THE ROOM'S BATTLE MUST BE ONE THAT CAN WORK** — CRB5. ⚠ Who
            // may write it is decided in `Project::check_operation`, the one
            // place that can see the operation's author.
            (Target::Battle, Value::Battle(arena)) => {
                if arena.is_valid() {
                    Ok(())
                } else {
                    Err(ApplyError::OutOfRange {
                        what: "a battle".to_owned(),
                        detail: format!(
                            "its order is empty or names somebody twice, a turn is no ticks \
                             long, or it runs past {} turns",
                            crate::kumite::MAX_TURNS
                        ),
                    })
                }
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
                // ⛔ **The Katas had no bound at all** — CRPA21. ▶ Every stamp
                // looks its shape up by id, per planning pass.
                let real = self.project.katas.iter().any(|held| held.id == *id);
                Self::check_bound(
                    self.lists.katas.present(*id, real),
                    self.lists.katas.len(self.project.katas.len()),
                    crate::kata::MAX_KATAS,
                    "the automation shapes",
                )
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
                // the branch list does. ⛔ Counted after the earlier edits of
                // this operation — CRPA21, as the branches are.
                let real = self.project.lyrics.iter().any(|held| held.id == *id);
                Self::check_bound(
                    self.lists.lyrics.present(*id, real),
                    self.lists.lyrics.len(self.project.lyrics.len()),
                    crate::lyrics::MAX_LYRIC_TRACKS,
                    "the lyric tracks",
                )?;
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
                check_stamps(&lane.stamps)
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

    /// ⛔ **A whole clip, as the `Clip` arm and [`Project::validate`] both check
    /// it.**
    ///
    /// ⚠ `ceiling` is `false` for a clip already in a file: the two-hour ceiling
    /// is measured against the tempo map, and a producer who slowed the tempo
    /// after placing a clip near the end moved that clip past it without any
    /// edit to the clip — refusing the file for it would lose their project.
    fn check_clip(&self, id: ClipId, clip: &Clip, ceiling: bool) -> Result<(), ApplyError> {
        check_identity(id, clip.id, "clip")?;
        // ⛔ A clip cannot be placed past the end of representable
        // time, and "the end of time" is two hours — see
        // `check_inside_timeline`.
        if ceiling {
            self.check_inside_timeline(clip.end_tick())?;
        }
        self.check_clip_body(clip)?;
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
        self.require_track(clip.track_id)
    }

    /// ⛔ **Everything about a clip that holds wherever it is** — on the
    /// timeline, or parked in an arrangement (TASK-437S): [`Self::check_clip`]
    /// without the id it is filed under, the ceiling and its track.
    fn check_clip_body(&self, clip: &Clip) -> Result<(), ApplyError> {
        check_name(&clip.name)?;
        check_span(clip.start_tick, clip.length_ticks, "clip")?;
        // ⛔ **The gain, like the track arm's.** It was missing, and a
        // whole-clip value from a hostile file could carry a
        // non-finite one straight past validation — and playback turns
        // it into the multiplier on every sample of the clip.
        check_gain(clip.gain_db)?;
        self.require_clip_source(clip)?;
        // ⛔ **And the gain envelope, for the reason the gain itself is
        // checked** — TASK-055A. A whole-clip value from a hostile file
        // can carry a non-finite gain, a million points, or an envelope
        // out of tick order that the renderer walks wrongly.
        check_gain_points(&clip.gain_points)?;
        // ⛔ **And its pitch moves** — TASK-412. Each is an offline render's
        // worth of work when the clip's rendition is made, so a hostile file
        // asking for a million of them, or an octave and a half, is refused.
        if let ClipContent::Audio { pitch_moves, .. } = &clip.content {
            check_pitch_moves(pitch_moves)?;
        }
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
        // ⛔ A lane is a ROW a producer has to be able to reach — the rule the
        // `TakeLane` field arm applies, which a whole clip did not pass through.
        if clip.take_lane >= crate::takes::MAX_TAKE_LANES {
            return Err(ApplyError::OutOfRange {
                what: "a take lane".to_owned(),
                detail: format!(
                    "{}, and a track has {} of them",
                    clip.take_lane,
                    crate::takes::MAX_TAKE_LANES
                ),
            });
        }
        Ok(())
    }

    /// ⛔ **A whole pattern of notes, as the `MidiSource` arm and
    /// [`Project::validate`] both check it.**
    ///
    /// ⛔ **Its controller lanes too** — CRPA14. ▶ A whole-pattern value carries
    /// its lanes, and the arm checked every note and not one lane: `check_cc_lane`
    /// existed and was reachable only through `Target::CcLane`.
    fn check_midi_source(&self, id: MidiSourceId, source: &MidiSource) -> Result<(), ApplyError> {
        check_identity(id, source.id, "pattern")?;
        check_name(&source.name)?;
        // ⛔ AR12: a classic's mark on its material is a classic's title — a
        // name, held to a name's length as the track's is (F1R3). A whole
        // pattern, a peer's or a file's, is the one door to it.
        if let Some(title) = &source.classic {
            check_name(title)?;
        }
        if source.swing > crate::source::MAX_SWING {
            return Err(ApplyError::OutOfRange {
                what: "a pattern's swing".to_owned(),
                detail: format!(
                    "{}, and a swing runs 0 to {}",
                    source.swing,
                    crate::source::MAX_SWING
                ),
            });
        }
        for (key, note) in &source.notes {
            // ⚠ Same rule one level down: a note keyed under an id it does not
            // carry is unaddressable.
            check_identity(*key, note.id, "note")?;
            check_note(note)?;
        }
        let mut controllers = BTreeSet::new();
        for lane in &source.cc_lanes {
            if !controllers.insert(lane.controller) {
                return Err(ApplyError::OutOfRange {
                    what: "a pattern's controller lanes".to_owned(),
                    detail: format!("two lanes for controller {}", lane.controller),
                });
            }
            check_cc_lane(lane.controller, lane)?;
        }
        Ok(())
    }
}

/// ⛔ **The most points one clip's gain envelope may carry.**
///
/// ⚠ The same reasoning as `MAX_CC_POINTS`, and the same number: a `.wavelyne`
/// is untrusted input, and a bound has to be a number rather than a hope.
pub const MAX_GAIN_POINTS: usize = 16_384;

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

/// ⛔ **A lane's Kata stamps are bounded and inside 0.0 to 1.0.**
///
/// ⛔ A `.wavelyne` is untrusted input, and a stamp is rendered per planning
/// pass. An unbounded list is a session that will not play; a `NaN` amount is a
/// fader nobody can move again. ⚠ One function, so the `Automation` arm and the
/// whole-track arm cannot disagree — CRPA14.
fn check_stamps(stamps: &[crate::kata::Stamp]) -> Result<(), ApplyError> {
    if stamps.len() > crate::kata::MAX_STAMPS {
        return Err(ApplyError::OutOfRange {
            what: "a lane's stamps".to_owned(),
            detail: format!(
                "{}, and a lane holds at most {}",
                stamps.len(),
                crate::kata::MAX_STAMPS
            ),
        });
    }
    if let Some(bad) = stamps.iter().find(|stamp| {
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
    // ⛔ 2026-11-14: a reach is a range inside the travel, low before high.
    if let Some((low, high)) = stamps.iter().find_map(|stamp| {
        stamp
            .reach
            .filter(|(low, high)| !((0.0..=1.0).contains(low) && (*low..=1.0).contains(high)))
    }) {
        return Err(ApplyError::OutOfRange {
            what: "a Kata stamp's reach".to_owned(),
            detail: format!("{low} to {high} — a range inside 0.0 to 1.0, low first"),
        });
    }
    Ok(())
}

/// ⛔⛔ **EVERYTHING A WHOLE TRACK CARRIES** — CRPA14, RC review of 2026-09-24.
///
/// ▶ The whole-`Track` arm checked the name, the gain, the pan, the chain's
/// shape and the drum lanes, and nothing else — while `check_automation`,
/// `check_comp` and the device-control bound all existed for their own targets.
/// So one whole-track write carried an automation point at 1000 (+60 dB on the
/// audio thread), a send at 1000 dB (an infinity downstream of the mixer), a
/// `NaN` device control or an overlapping comp past every one of them.
///
/// ⚠ **One function, used by the operation check AND by
/// [`Project::validate`]**, so a file and a gesture are held to the same rules.
fn check_track(track: &Track) -> Result<(), ApplyError> {
    check_name(&track.name)?;
    // ⛔ FR-118's mark is a classic's title — a name, and held to a name's
    // length (the 425.2 review, F1R3): a peer's or a file's whole track is the
    // one door to it, and nothing bounded what it carried.
    if let Some(title) = &track.classic {
        check_name(title)?;
    }
    check_gain(track.gain_db)?;
    check_pan(track.pan)?;
    // ⛔ The strip's knobs too: a whole-track write is a door to them.
    check_strip_fx(&track.fx)?;
    check_chain(&track.chain, track.id)?;
    check_drum_lanes(&track.drum_lanes)?;
    if let Some(map) = &track.drum_map {
        check_drum_map(map)?;
    }
    check_lanes(&track.automation)?;
    check_comp(&track.comp)?;
    if track.comp_crossfade_ticks > crate::takes::MAX_COMP_CROSSFADE {
        return Err(ApplyError::OutOfRange {
            what: "a comp crossfade".to_owned(),
            detail: format!(
                "{} ticks, and a seam takes at most {}",
                track.comp_crossfade_ticks,
                crate::takes::MAX_COMP_CROSSFADE
            ),
        });
    }
    if track.sends.len() > MAX_SENDS {
        return Err(ApplyError::OutOfRange {
            what: "a track's sends".to_owned(),
            detail: format!(
                "{}, and a track carries at most {MAX_SENDS}",
                track.sends.len()
            ),
        });
    }
    for send in &track.sends {
        check_gain(send.gain_db)?;
    }
    if track.device_groups.len() > crate::groups::MAX_GROUPS {
        return Err(ApplyError::OutOfRange {
            what: "a chain's groups".to_owned(),
            detail: format!(
                "{}, and a chain holds at most {}",
                track.device_groups.len(),
                crate::groups::MAX_GROUPS
            ),
        });
    }
    for group in &track.device_groups {
        check_name(&group.name)?;
    }
    Ok(())
}

/// ⛔ **A chain that reads `Note* Instrument? Audio*`, and devices whose numbers
/// are numbers** — CRPA14.
///
/// ⚠ `owner` names the chain in the refusal: the track, or nil for the master.
fn check_chain(chain: &DeviceChain, owner: TrackId) -> Result<(), ApplyError> {
    if !chain.is_valid() {
        return Err(ApplyError::InvalidChain(owner));
    }
    for device in &chain.devices {
        // ⛔ The bound `Target::DeviceParam` and `chain::set_param` both use —
        // a whole chain was the one door it did not reach.
        if device.params.len() > crate::chain::MAX_DEVICE_PARAMS {
            return Err(ApplyError::OutOfRange {
                what: "a device's controls".to_owned(),
                detail: format!(
                    "{}, and a device has at most {}",
                    device.params.len(),
                    crate::chain::MAX_DEVICE_PARAMS
                ),
            });
        }
        // ⛔ A `NaN` control reaches the DSP as a coefficient.
        if device.params.iter().any(|value| !value.is_finite()) {
            return Err(ApplyError::OutOfRange {
                what: "a device control".to_owned(),
                detail: "not a finite number".to_owned(),
            });
        }
        // ⛔ The bound `Device::state`'s own documentation promises.
        if device.state.len() > crate::track::MAX_STATE_BYTES {
            return Err(ApplyError::OutOfRange {
                what: "a plugin's state".to_owned(),
                detail: format!(
                    "{} bytes, and the limit is {}",
                    device.state.len(),
                    crate::track::MAX_STATE_BYTES
                ),
            });
        }
        // ⛔⛔ R3-1: **a stock device's own data is held to ITS bound here
        // too** — the one `Target::DeviceState` keeps. It crosses a room now
        // (`Device::shared`), so a whole track was a door around the bound.
        if device.kind.is_stock() {
            check_stock_state(device.state.len())?;
        }
        // ⛔⛔ R3-6: **and its slots to theirs** — the bound
        // `Target::DeviceSamples` keeps, which a whole track or chain (a peer's,
        // a recipe's, a file's) went straight past with five thousand.
        check_slot_count(device.samples.len())?;
        // ⛔⛔ F3-4, the M3 review's third round (2026-10-31): **and a hosted
        // plugin holds none** — the rule the one-device door keeps (R3-1).
        // ▶ A whole track was the door around it: a peer pinned a sample on a
        // plugin, where nothing plays it and nothing can empty it, so it could
        // never be removed — and a concurrent removal split the room. ⚠ A
        // peer's whole track or chain is mended first (`Project::mend_slots`)
        // and a file's repaired (`repair_slots`); what reaches here is a
        // producer's own, or damage, and is refused.
        if !device.kind.is_stock() && !device.samples.is_empty() {
            return Err(ApplyError::WrongValue {
                target: format!("device {}", device.id),
                value: "sample slots — a hosted plugin's sounds are its own, and it holds none"
                    .to_owned(),
            });
        }
        if let Some(name) = &device.preset_name {
            check_name(name)?;
        }
    }
    Ok(())
}

/// ⛔ **A stock device's own data, within `chain::MAX_DEVICE_STATE`** —
/// TASK-378, and R3-1 wherever the device arrives.
fn check_stock_state(len: usize) -> Result<(), ApplyError> {
    if len > crate::chain::MAX_DEVICE_STATE {
        return Err(ApplyError::OutOfRange {
            what: "a device's own data".to_owned(),
            detail: format!(
                "{len} bytes, and a stock device keeps at most {}",
                crate::chain::MAX_DEVICE_STATE
            ),
        });
    }
    Ok(())
}

/// ⛔ **A device's slots, within `chain::MAX_DEVICE_SAMPLES`** — TASK-380D,
/// and R3-6 wherever the device arrives.
fn check_slot_count(len: usize) -> Result<(), ApplyError> {
    if len > crate::chain::MAX_DEVICE_SAMPLES {
        return Err(ApplyError::OutOfRange {
            what: "a device's samples".to_owned(),
            detail: format!(
                "{len} slots, and a device keeps at most {}",
                crate::chain::MAX_DEVICE_SAMPLES
            ),
        });
    }
    Ok(())
}

/// Every source a chain's slots name.
fn slots_of(chain: &DeviceChain) -> impl Iterator<Item = &AudioSourceId> {
    chain
        .devices
        .iter()
        .flat_map(|device| device.samples.iter().flatten())
}

/// ⛔ **A track's lanes: one per parameter, each one sound** — CRPA14.
///
/// ⚠ One lane per target, because two would be two answers to where the fader
/// is. The ORDER is not checked: every reader finds a lane by its target, and a
/// file from a build that appended rather than sorted is not wrong.
fn check_lanes(lanes: &[crate::automation::AutomationLane]) -> Result<(), ApplyError> {
    let mut seen = BTreeSet::new();
    for lane in lanes {
        if !seen.insert(lane.target) {
            return Err(ApplyError::OutOfRange {
                what: "a track's automation".to_owned(),
                detail: "two lanes move the same parameter".to_owned(),
            });
        }
        check_automation(&lane.points)?;
        check_stamps(&lane.stamps)?;
    }
    Ok(())
}

/// ⛔⛔ **A TEMPO MAP IS BOUNDED, IN TICK ORDER, ONE MARK PER TICK, AND EVERY
/// TEMPO IS ONE** — IPA5, RC review of 2026-09-24.
///
/// ▶ The map had no bound and no order. ⚠ The transport walks it on the audio
/// thread, and `tempo_at`/`seconds_at` walk it in order: a hostile map of a
/// million marks was a million-step walk per block, and an unsorted one answered
/// the wrong tempo everywhere after its first inversion. ⛔ Two marks on one
/// tick are two answers to the tempo there. `ops::set_tempo_map` sorts and
/// deduplicates for the producer's own editor, so this only ever refuses a map
/// that arrived by hand — a file's log, or a peer.
fn check_tempo_map(map: &[TempoMark]) -> Result<(), ApplyError> {
    if map.len() > MAX_TEMPO_MARKS {
        return Err(ApplyError::OutOfRange {
            what: "the tempo map".to_owned(),
            detail: format!(
                "{} marks, and a map holds at most {MAX_TEMPO_MARKS}",
                map.len()
            ),
        });
    }
    if map.windows(2).any(|pair| pair[0].tick >= pair[1].tick) {
        return Err(ApplyError::OutOfRange {
            what: "the tempo map".to_owned(),
            detail: "its marks are out of tick order, or two share a tick".to_owned(),
        });
    }
    // ⛔ Every mark, not just the first. A tempo map is untrusted input like
    // anything else that arrives in a file.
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

/// ⛔ **A time-signature map is bounded, in tick order, one mark per tick** —
/// IPA5's twin. ⚠ `timeline::signature_at` and every bar-counting routine walk
/// it in order; see [`check_tempo_map`].
fn check_time_sig_map(map: &[TimeSigMark]) -> Result<(), ApplyError> {
    if map.len() > MAX_TIME_SIG_MARKS {
        return Err(ApplyError::OutOfRange {
            what: "the time-signature map".to_owned(),
            detail: format!(
                "{} marks, and a map holds at most {MAX_TIME_SIG_MARKS}",
                map.len()
            ),
        });
    }
    if map.windows(2).any(|pair| pair[0].tick >= pair[1].tick) {
        return Err(ApplyError::OutOfRange {
            what: "the time-signature map".to_owned(),
            detail: "its marks are out of tick order, or two share a tick".to_owned(),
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

/// ⛔ **A Drum Map is one row per note, in note order** — TASK-380B: two rows
/// for one note would be two answers to what it plays. ⚠ Untrusted: it
/// arrives from a `.wavelyne` or a room peer.
fn check_drum_map(map: &crate::track::DrumMap) -> Result<(), ApplyError> {
    if map.rows.len() > 128 {
        return Err(ApplyError::OutOfRange {
            what: "a drum map".to_owned(),
            detail: format!("{} rows, and MIDI has 128 notes", map.rows.len()),
        });
    }
    if map.rows.iter().any(|row| row.note > 127)
        || map.rows.windows(2).any(|pair| pair[0].note >= pair[1].note)
    {
        return Err(ApplyError::OutOfRange {
            what: "a drum map".to_owned(),
            detail: "its rows are not one per note in note order, or a note is past 127".to_owned(),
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

/// ⛔ **Are these pitch moves ones the model will accept?** — TASK-412: at most
/// `MAX_PITCH_MOVES`, each a span with something in it, an octave and half a
/// semitone at most either way.
fn check_pitch_moves(moves: &[crate::clip::PitchMove]) -> Result<(), ApplyError> {
    use crate::clip::{MAX_PITCH_CENTS, MAX_PITCH_MOVES, MAX_PITCH_SEMITONES};
    if moves.len() > MAX_PITCH_MOVES {
        return Err(ApplyError::OutOfRange {
            what: "the pitch moves".to_owned(),
            detail: format!(
                "{} of them, and a clip holds at most {MAX_PITCH_MOVES}",
                moves.len()
            ),
        });
    }
    if let Some(bad) = moves.iter().find(|step| {
        step.start_frame >= step.end_frame
            || !(-MAX_PITCH_SEMITONES..=MAX_PITCH_SEMITONES).contains(&step.semitones)
            || !(-MAX_PITCH_CENTS..=MAX_PITCH_CENTS).contains(&step.cents)
    }) {
        return Err(ApplyError::OutOfRange {
            what: "a pitch move".to_owned(),
            detail: format!(
                "{} semitones and {} cents over frames {}..{}, and a move is a span \
                 moved at most {MAX_PITCH_SEMITONES} semitones and {MAX_PITCH_CENTS} cents",
                bad.semitones, bad.cents, bad.start_frame, bad.end_frame
            ),
        });
    }
    Ok(())
}

/// ⛔ **Is this gain envelope one the model will accept?**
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
        Value::DrumMap(_) => "a drum map",
        Value::Samples(_) => "a device's samples",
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
        Value::Params(_) => "a device's controls",
        Value::State(_) => "a device's own data",
        Value::Battle(_) => "a battle",
        Value::Arrangement(_) => "an arrangement",
        Value::Scenes(_) => "the launcher's scenes",
        Value::ClipGroups(_) => "the clip groups",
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

/// ⛔ **The Audio ↔ MIDI balance** — TASK-393B: a number, −1 to +1.
/// ⚠ `pub(crate)` for the file's own check (`whole.rs`).
pub(crate) fn check_balance(balance: f32) -> Result<(), ApplyError> {
    check_finite("the Audio ↔ MIDI balance", f64::from(balance))?;
    if (-1.0..=1.0).contains(&balance) {
        Ok(())
    } else {
        Err(ApplyError::OutOfRange {
            what: "the Audio ↔ MIDI balance".to_owned(),
            detail: format!("{balance}, and the range is -1.0..=1.0"),
        })
    }
}

/// ⛔ **One of the strip's seven knobs, against its own travel** — ±18 dB for
/// the EQ, 0 to 1 for the rest. ⚠ Checked in `f64` before the narrowing, so a
/// value past `f32`'s range is refused rather than becoming an infinity.
fn check_strip_knob(knob: crate::track::StripFxField, value: f64) -> Result<(), ApplyError> {
    check_finite(knob.what(), value)?;
    let (low, high) = knob.range();
    if (f64::from(low)..=f64::from(high)).contains(&value) {
        Ok(())
    } else {
        Err(ApplyError::OutOfRange {
            what: knob.what().to_owned(),
            detail: format!("{value}, and the range is {low}..={high}"),
        })
    }
}

/// ⛔ All seven knobs of a strip — the whole-track twin of the field check.
fn check_strip_fx(fx: &crate::track::StripFx) -> Result<(), ApplyError> {
    for knob in crate::track::StripFxField::ALL {
        check_strip_knob(knob, f64::from(knob.get(fx)))?;
    }
    Ok(())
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
    // ⛔ TASK-398C's two arms: a pan and a fine tune past their ends would
    // arrive from a peer or a file, and a missing arm refuses nothing.
    if note.pan.unsigned_abs() > crate::source::MAX_NOTE_PAN.unsigned_abs() {
        return Err(ApplyError::OutOfRange {
            what: "a note's pan".to_owned(),
            detail: format!("{}, and the range is -100..=100", note.pan),
        });
    }
    if note.fine.unsigned_abs() > crate::source::MAX_FINE_CENTS.unsigned_abs() {
        return Err(ApplyError::OutOfRange {
            what: "a note's fine tune".to_owned(),
            detail: format!("{} cents, and the range is -100..=100", note.fine),
        });
    }
    // ⛔ TASK-437T: the two mods, from a peer or a file.
    if note.expression.mod_x > crate::source::MAX_NOTE_MOD
        || note.expression.mod_y > crate::source::MAX_NOTE_MOD
    {
        return Err(ApplyError::OutOfRange {
            what: "a note's Mod X or Mod Y".to_owned(),
            detail: "past 127, and MIDI stops there".to_owned(),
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
        // ⛔ TASK-423: against the strips' own Granular travel, through the
        // same check — one knob, one range.
        (ProjectField::MasterGranular, Value::Real(amount)) => {
            check_strip_knob(crate::track::StripFxField::Granular, *amount)
        }
        // ⛔ TASK-393B: −1 to +1, and a number — a `NaN` balance would silence
        // half the session with nothing in any log.
        (ProjectField::AudioMidiBalance, Value::Real(balance)) => check_balance(*balance as f32),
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
        | (ProjectField::Settings, Value::Settings(_))
        | (ProjectField::TrackOrder, Value::TrackOrder(_)) => Ok(()),
        (ProjectField::TimeSigMap, Value::TimeSigMap(map)) => check_time_sig_map(map),
        (ProjectField::TempoMap, Value::TempoMap(map)) => check_tempo_map(map),
        (ProjectField::Markers, Value::Markers(markers)) => {
            for marker in markers {
                check_name(&marker.name)?;
            }
            Ok(())
        }
        // ⛔ The master chain's devices get the same checks a track's do —
        // CRPA14: a `NaN` control on the master is a `NaN` on every sample.
        (ProjectField::MasterChain, Value::Chain(chain)) => check_chain(chain, TrackId::nil()),
        // ⛔ TASK-437S: the launcher's scenes, inside their bounds.
        (ProjectField::Scenes, Value::Scenes(scenes)) => timelines::check_scenes(scenes),
        // ⛔ TASK-437S: the clip groups, inside their bounds.
        (ProjectField::ClipGroups, Value::ClipGroups(groups)) => {
            if groups.len() > MAX_CLIP_GROUPS
                || groups
                    .iter()
                    .any(|group| group.clips.len() > MAX_GROUP_CLIPS)
            {
                return Err(ApplyError::OutOfRange {
                    what: "the clip groups".to_owned(),
                    detail: format!(
                        "at most {MAX_CLIP_GROUPS} groups of at most {MAX_GROUP_CLIPS} clips"
                    ),
                });
            }
            Ok(())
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
        // ⛔ The strip's knobs, each against its own travel (TASK-423 added
        // Granular and the compressor's six).
        (
            TrackField::EqLowDb
            | TrackField::EqMidDb
            | TrackField::EqHighDb
            | TrackField::Room
            | TrackField::Echo
            | TrackField::Heat
            | TrackField::PitchMod
            | TrackField::Granular
            | TrackField::CompressorOn
            | TrackField::CompressorThresholdDb
            | TrackField::CompressorRatio
            | TrackField::CompressorAttackMs
            | TrackField::CompressorReleaseMs
            | TrackField::CompressorMakeupDb
            | TrackField::HeatCharacter
            | TrackField::CompressorSource
            | TrackField::Tame,
            Value::Real(value),
        ) => match field.strip_fx() {
            Some(knob) => check_strip_knob(knob, *value),
            None => Err(wrong(&format!("{field:?}"), &Value::Real(*value))),
        },
        (TrackField::Color | TrackField::Height, Value::Int(_))
        | (
            TrackField::Muted
            | TrackField::Soloed
            | TrackField::Armed
            | TrackField::Monitor
            | TrackField::Frozen
            | TrackField::DrumKit
            | TrackField::Locked,
            Value::Bool(_),
        ) => Ok(()),
        (TrackField::Comp, Value::Comp(regions)) => check_comp(regions),
        (TrackField::DrumMap, Value::DrumMap(map)) => map.as_deref().map_or(Ok(()), check_drum_map),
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

/// ⛔ **A swing as a pattern keeps it** — TASK-380A: `None` outside
/// `0..=MAX_SWING`, which [`check_midi_source_field`] refuses first.
fn swing_of(value: i64) -> Option<u8> {
    u8::try_from(value)
        .ok()
        .filter(|swing| *swing <= crate::source::MAX_SWING)
}

fn check_midi_source_field(field: MidiSourceField, value: &Value) -> Result<(), ApplyError> {
    match (field, value) {
        (MidiSourceField::Name, Value::Text(name)) => check_name(name),
        (MidiSourceField::Swing, Value::Int(swing)) => match swing_of(*swing) {
            Some(_) => Ok(()),
            None => Err(ApplyError::OutOfRange {
                what: "a pattern's swing".to_owned(),
                detail: format!(
                    "{swing}, and a swing runs 0 to {}",
                    crate::source::MAX_SWING
                ),
            }),
        },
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
        (NoteField::Pan, Value::Int(pan)) => {
            candidate.pan = i8::try_from(*pan).map_err(|_| ApplyError::OutOfRange {
                what: "a note's pan".to_owned(),
                detail: format!("{pan}, and the range is -100..=100"),
            })?;
        }
        (NoteField::Fine, Value::Int(cents)) => {
            candidate.fine = i8::try_from(*cents).map_err(|_| ApplyError::OutOfRange {
                what: "a note's fine tune".to_owned(),
                detail: format!("{cents} cents, and the range is -100..=100"),
            })?;
        }
        // ⛔ TASK-437T's six — a missing arm refuses every edit at runtime and compiles.
        (NoteField::ReleaseVelocity, Value::Int(release)) => {
            candidate.release_velocity = seven_bits(*release, "a release velocity")?;
        }
        (NoteField::Slide | NoteField::Portamento, Value::Int(flag)) => {
            let on = match flag {
                0 => false,
                1 => true,
                _ => {
                    return Err(ApplyError::OutOfRange {
                        what: format!("a note's {field:?}"),
                        detail: format!("{flag}, and it is 0 or 1"),
                    })
                }
            };
            if field == NoteField::Slide {
                candidate.expression.slide = on;
            } else {
                candidate.expression.portamento = on;
            }
        }
        (NoteField::ModX, Value::Int(amount)) => {
            candidate.expression.mod_x = seven_bits(*amount, "a note's Mod X")?;
        }
        (NoteField::ModY, Value::Int(amount)) => {
            candidate.expression.mod_y = seven_bits(*amount, "a note's Mod Y")?;
        }
        (NoteField::Group, Value::Int(group)) => {
            candidate.group = u32::try_from(*group).map_err(|_| ApplyError::OutOfRange {
                what: "a note's group".to_owned(),
                detail: format!("{group}, and a group is a whole number from 0"),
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
        TrackField::EqLowDb
        | TrackField::EqMidDb
        | TrackField::EqHighDb
        | TrackField::Room
        | TrackField::Echo
        | TrackField::Heat
        | TrackField::PitchMod
        | TrackField::Granular
        | TrackField::CompressorOn
        | TrackField::CompressorThresholdDb
        | TrackField::CompressorRatio
        | TrackField::CompressorAttackMs
        | TrackField::CompressorReleaseMs
        | TrackField::CompressorMakeupDb
        | TrackField::HeatCharacter
        | TrackField::CompressorSource
        | TrackField::Tame => match field.strip_fx() {
            Some(knob) => {
                let slot = knob.slot(&mut track.fx);
                let previous = *slot;
                if let Some(value) = after.as_real() {
                    *slot = value as f32;
                }
                Value::Real(f64::from(previous))
            }
            None => Value::Absent,
        },
        TrackField::Muted => flag(&mut track.muted, after),
        TrackField::Soloed => flag(&mut track.soloed, after),
        TrackField::Armed => flag(&mut track.armed, after),
        TrackField::Monitor => flag(&mut track.monitor, after),
        TrackField::Frozen => flag(&mut track.frozen, after),
        TrackField::DrumKit => flag(&mut track.drum_kit, after),
        TrackField::Locked => flag(&mut track.locked, after),
        TrackField::Comp => {
            let previous = std::mem::take(&mut track.comp);
            if let Value::Comp(regions) = after {
                track.comp.clone_from(regions);
            }
            Value::Comp(previous)
        }
        TrackField::DrumMap => {
            let previous = track.drum_map.take();
            if let Value::DrumMap(map) = after {
                track.drum_map = map.as_deref().cloned();
            }
            Value::DrumMap(previous.map(Box::new))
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
        NoteField::Pan => signed_byte(&mut note.pan, after),
        NoteField::Fine => signed_byte(&mut note.fine, after),
        // ⛔ TASK-437T's six.
        NoteField::ReleaseVelocity => byte(&mut note.release_velocity, after),
        NoteField::Slide => int_flag(&mut note.expression.slide, after),
        NoteField::Portamento => int_flag(&mut note.expression.portamento, after),
        NoteField::ModX => byte(&mut note.expression.mod_x, after),
        NoteField::ModY => byte(&mut note.expression.mod_y, after),
        NoteField::Group => {
            let previous = note.group;
            if let Some(group) = after.as_int().and_then(|value| u32::try_from(value).ok()) {
                note.group = group;
            }
            Value::Int(i64::from(previous))
        }
    }
}

/// ⛔ **A value in MIDI's seven bits**, or refused — TASK-437T's release velocity and mods.
fn seven_bits(value: i64, what: &str) -> Result<u8, ApplyError> {
    u8::try_from(value)
        .ok()
        .filter(|byte| *byte <= crate::source::MAX_NOTE_MOD)
        .ok_or_else(|| ApplyError::OutOfRange {
            what: what.to_owned(),
            detail: format!("{value}, and the range is 0..=127"),
        })
}

/// ⛔ **A flag a note field carries as 0 or 1** — TASK-437T's slide and portamento, so every
/// note field is one `Value::Int` (`ops::set_note_field`). ⚠ Anything but 0 or 1 is refused
/// at `check_note_field`, before this.
fn int_flag(slot: &mut bool, after: &Value) -> Value {
    let previous = *slot;
    if let Some(value) = after.as_int() {
        *slot = value != 0;
    }
    Value::Int(i64::from(previous))
}

/// ⛔ **A track field as a value** — the shape [`write_track_field`] hands back
/// as what it displaced, so a read and an undo agree. CRPA8.
fn read_track_field(track: &Track, field: TrackField) -> Value {
    match field {
        TrackField::Name => Value::Text(track.name.clone()),
        TrackField::Color => Value::Int(i64::from(track.color)),
        TrackField::Height => Value::Int(i64::from(track.height)),
        TrackField::GainDb => Value::Real(f64::from(track.gain_db)),
        TrackField::Pan => Value::Real(f64::from(track.pan)),
        TrackField::EqLowDb
        | TrackField::EqMidDb
        | TrackField::EqHighDb
        | TrackField::Room
        | TrackField::Echo
        | TrackField::Heat
        | TrackField::PitchMod
        | TrackField::Granular
        | TrackField::CompressorOn
        | TrackField::CompressorThresholdDb
        | TrackField::CompressorRatio
        | TrackField::CompressorAttackMs
        | TrackField::CompressorReleaseMs
        | TrackField::CompressorMakeupDb
        | TrackField::HeatCharacter
        | TrackField::CompressorSource
        | TrackField::Tame => field.strip_fx().map_or(Value::Absent, |knob| {
            Value::Real(f64::from(knob.get(&track.fx)))
        }),
        TrackField::Muted => Value::Bool(track.muted),
        TrackField::Soloed => Value::Bool(track.soloed),
        TrackField::Armed => Value::Bool(track.armed),
        TrackField::Monitor => Value::Bool(track.monitor),
        TrackField::Frozen => Value::Bool(track.frozen),
        TrackField::DrumKit => Value::Bool(track.drum_kit),
        TrackField::Locked => Value::Bool(track.locked),
        TrackField::Comp => Value::Comp(track.comp.clone()),
        TrackField::DrumMap => Value::DrumMap(track.drum_map.clone().map(Box::new)),
        TrackField::CompCrossfade => Value::Ticks(track.comp_crossfade_ticks),
        TrackField::AutomationMode => Value::Text(
            serde_json::to_value(track.automation_mode)
                .ok()
                .and_then(|value| value.as_str().map(str::to_owned))
                .unwrap_or_default(),
        ),
    }
}

/// ⛔ A clip field as a value — see [`read_track_field`].
fn read_clip_field(clip: &Clip, field: ClipField) -> Value {
    match field {
        ClipField::Name => Value::Text(clip.name.clone()),
        ClipField::StartTick => Value::Ticks(clip.start_tick),
        ClipField::LengthTicks => Value::Ticks(clip.length_ticks),
        ClipField::ContentOffsetTicks => Value::Ticks(clip.content_offset_ticks),
        ClipField::GainDb => Value::Real(f64::from(clip.gain_db)),
        ClipField::Muted => Value::Bool(clip.muted),
        ClipField::LoopEnabled => Value::Bool(clip.loop_enabled),
        ClipField::TakeLane => Value::Int(i64::from(clip.take_lane)),
        ClipField::TransposeSemis => Value::Int(i64::from(clip.content.transpose_semis())),
    }
}

/// ⛔ A note field as a value — see [`read_track_field`].
fn read_note_field(note: &Note, field: NoteField) -> Value {
    match field {
        NoteField::StartTick => Value::Ticks(note.start_tick),
        NoteField::LengthTicks => Value::Ticks(note.length_ticks),
        NoteField::Pitch => Value::Int(i64::from(note.pitch)),
        NoteField::Velocity => Value::Int(i64::from(note.velocity)),
        NoteField::Channel => Value::Int(i64::from(note.channel)),
        NoteField::Chance => Value::Int(i64::from(note.chance)),
        NoteField::VelocityDeviation => Value::Int(i64::from(note.velocity_deviation)),
        NoteField::Pan => Value::Int(i64::from(note.pan)),
        NoteField::Fine => Value::Int(i64::from(note.fine)),
        NoteField::ReleaseVelocity => Value::Int(i64::from(note.release_velocity)),
        NoteField::Slide => Value::Int(i64::from(note.expression.slide)),
        NoteField::Portamento => Value::Int(i64::from(note.expression.portamento)),
        NoteField::ModX => Value::Int(i64::from(note.expression.mod_x)),
        NoteField::ModY => Value::Int(i64::from(note.expression.mod_y)),
        NoteField::Group => Value::Int(i64::from(note.group)),
    }
}

/// ⛔⛔ **A WHOLE WRITE THAT CARRIES NO PLUGIN STATE DOES NOT ERASE THIS
/// MACHINE'S** — H1, review item 14 (2026-09-25).
///
/// ▶ A plugin's state never crosses a room: `Device::shared` strips it on the
/// way out AND on the way in (`Sync::admit`). So every whole-track write a peer
/// sends carries EMPTY states — and applying one replaced this machine's stored
/// states on that track with nothing. A peer bypassing a reverb wiped the
/// sampler settings of everybody else in the room, and the next Save wrote the
/// loss into the file.
///
/// ⛔ **So an empty state never displaces a stored one for the same device**:
/// an empty state is never a choice anybody makes — no gesture writes one — it
/// is what "not carried" looks like. ⚠ It is also what an Undo to before the
/// first save looks like, and there too the stored state is the one the running
/// plugin holds. A device that is new here takes whatever it arrives with.
///
/// ⛔⛔ **AND ONLY INTO THE SAME KIND OF DEVICE** — F2-1, the M3 review's
/// second round (2026-10-31). ▶ The id was the only thing asked, so a peer
/// who sent a device back as another kind — same id, empty state — got this
/// machine's state copied across the stock/hosted line: a stock block the
/// peer had planted handed to a hosted plugin at its next load, or this
/// machine's vendor blob made a stock device's data, which `Device::shared`
/// sends to the room and which, past 64 KiB, failed this project's own
/// checks the next time it opened. See `DeviceKind::reads_the_state_of`. ⚠ A
/// device that changed kind starts empty: a different device, at its
/// defaults. ⚠ And a stock one never past its bound, whatever is held.
fn keep_local_states(incoming: &mut DeviceChain, held: &DeviceChain) {
    for device in &mut incoming.devices {
        if !device.state.is_empty() {
            continue;
        }
        let Some(stored) = held.devices.iter().find(|found| found.id == device.id) else {
            continue;
        };
        if !device.kind.reads_the_state_of(&stored.kind)
            || (device.kind.is_stock() && stored.state.len() > crate::chain::MAX_DEVICE_STATE)
        {
            continue;
        }
        device.state.clone_from(&stored.state);
    }
}

/// One device in a track's chain, to write — what a device-grained edit, its
/// undo and its rebase all look up.
fn device_in(track: &mut Track, id: crate::id::DeviceId) -> Option<&mut crate::track::Device> {
    track.chain.devices.iter_mut().find(|held| held.id == id)
}

/// ⛔⛔ **WRITES ONE FIELD'S VALUE INTO A WHOLE ENTITY THAT CONTAINS IT** —
/// CRPA8, RC review of 2026-09-24.
///
/// ▶ `Sync::admit` rebases an incoming whole-entity write — a track, a clip, a
/// pattern, a note, the tempo map — onto every field inside it that a NEWER
/// write has already decided, so the newest value of each field wins on every
/// machine whichever order the two arrived in. `current` is what this machine
/// holds for `child` now.
///
/// ⚠ **The same writers `Project::write` uses**, so a field patched here takes
/// exactly the shape it would have taken had the field's own edit been applied
/// to the entity. A pairing this does not know — a child that is not inside
/// this kind of entity — is left alone, which lands the incoming value as sent.
pub(crate) fn patch_value(parent: &mut Value, child: &Target, current: &Value) {
    match (parent, child) {
        (Value::Track(track), Target::TrackField { field, .. }) => {
            let _ = write_track_field(track, *field, current);
        }
        // ⛔ R3: a device's whole list inside a whole track...
        (Value::Track(track), Target::DeviceParams { device, .. }) => {
            if let (Value::Params(values), Some(held)) = (current, device_in(track, *device)) {
                held.params.clone_from(values);
            }
        }
        // ⛔ TASK-380D: a device's files inside a whole track.
        (Value::Track(track), Target::DeviceSamples { device, .. }) => {
            if let (Value::Samples(slots), Some(held)) = (current, device_in(track, *device)) {
                held.samples.clone_from(slots);
            }
        }
        // ⛔ TASK-378: a device's own data inside a whole track. ⛔⛔ F2-1: a
        // STOCK device's, within its bound — the door the field's own edit
        // opens on (`Staged::require_stock`). ▶ An older whole track that made
        // the device a plugin was rebased onto a newer drawing, and a peer's
        // block was written into the plugin's state.
        (Value::Track(track), Target::DeviceState { device, .. }) => {
            if let (Value::State(bytes), Some(held)) = (current, device_in(track, *device)) {
                if held.kind.is_stock() && bytes.len() <= crate::chain::MAX_DEVICE_STATE {
                    held.state.clone_from(bytes);
                }
            }
        }
        // ...and one control inside a device's whole list.
        (Value::Params(values), Target::DeviceParam { index, .. }) => {
            if let (Value::Real(value), Some(slot)) = (current, values.get_mut(*index as usize)) {
                *slot = *value;
            }
        }
        (Value::Track(track), Target::DeviceParam { device, index, .. }) => {
            let Value::Real(value) = current else {
                return;
            };
            // ⚠ Inside the list only — CRAPP5: a control is never padded.
            if let Some(slot) =
                device_in(track, *device).and_then(|held| held.params.get_mut(*index as usize))
            {
                *slot = *value;
            }
        }
        (Value::Track(track), Target::Automation { target, .. }) => {
            let lane = match current {
                Value::Automation(lane) => Some((**lane).clone()),
                _ => None,
            };
            let _ = upsert(
                &mut track.automation,
                |lane| lane.target,
                *target,
                lane,
                true,
            );
        }
        (Value::Track(track), Target::DrumLane { pitch, .. }) => {
            let lane = match current {
                Value::DrumLane(lane) => Some((**lane).clone()),
                _ => None,
            };
            let _ = upsert(&mut track.drum_lanes, |lane| lane.pitch, *pitch, lane, true);
        }
        (Value::Clip(clip), Target::ClipField { field, .. }) => {
            let _ = write_clip_field(clip, *field, current);
        }
        (Value::MidiSource(source), Target::MidiSourceField { field, .. }) => match field {
            MidiSourceField::Name => {
                if let Some(text) = current.as_text() {
                    source.name = text.to_owned();
                }
            }
            MidiSourceField::LengthTicks => {
                if let Some(ticks) = current.as_ticks() {
                    source.length_ticks = ticks;
                }
            }
            MidiSourceField::Swing => {
                if let Some(swing) = current.as_int().and_then(swing_of) {
                    source.swing = swing;
                }
            }
        },
        (Value::MidiSource(source), Target::Note { id, .. }) => match current {
            Value::Note(note) => {
                source.notes.insert(*id, (**note).clone());
            }
            _ => {
                source.notes.remove(id);
            }
        },
        (Value::MidiSource(source), Target::NoteField { id, field, .. }) => {
            if let Some(note) = source.notes.get_mut(id) {
                let _ = write_note_field(note, *field, current);
            }
        }
        (Value::MidiSource(source), Target::CcLane { controller, .. }) => {
            let lane = match current {
                Value::CcLane(lane) => Some((**lane).clone()),
                _ => None,
            };
            let _ = upsert(
                &mut source.cc_lanes,
                |lane| lane.controller,
                *controller,
                lane,
                true,
            );
        }
        (Value::Note(note), Target::NoteField { field, .. }) => {
            let _ = write_note_field(note, *field, current);
        }
        // ⛔ Gemini's review, B-14: a newer rename inside an older whole arrangement.
        (Value::Arrangement(entry), Target::ArrangementName { .. }) => {
            if let Some(name) = current.as_text() {
                name.clone_into(&mut entry.name);
            }
        }
        (
            Value::TempoMap(map),
            Target::ProjectField {
                field: ProjectField::Tempo,
            },
        ) => {
            if let Some(bpm) = current.as_real() {
                if let Some(mark) = map.first_mut() {
                    mark.bpm = bpm;
                } else {
                    map.push(TempoMark {
                        tick: 0,
                        bpm,
                        curve: TempoCurve::Instant,
                    });
                }
            }
        }
        _ => {}
    }
}

/// ⛔ Gemini's review (2026-12-01), B-14: a rename is a child of its whole arrangement
/// (`Target::ArrangementName`'s parent is `Target::Arrangement`), and a room rebases an older
/// whole write onto every newer child through [`patch_value`]. With no arm for the name, the
/// older whole write landing second put the old name back on one machine and not the other.
#[cfg(test)]
mod a_rename_inside_a_whole_arrangement {
    use super::{patch_value, Target, Value};
    use crate::arrangements::Arrangement;
    use crate::id::ArrangementId;

    #[test]
    fn a_newer_name_is_kept_when_an_older_whole_arrangement_lands() {
        let id = ArrangementId::new();
        let mut whole = Value::Arrangement(Box::new(Arrangement {
            id,
            name: "Verse".to_owned(),
            current: false,
            clips: Vec::new(),
            markers: Vec::new(),
        }));
        patch_value(
            &mut whole,
            &Target::ArrangementName { id },
            &Value::Text("Chorus".to_owned()),
        );
        let name = match &whole {
            Value::Arrangement(entry) => entry.name.clone(),
            _ => String::new(),
        };
        assert_eq!(
            name, "Chorus",
            "the older whole write put the old name back"
        );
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

/// ⚠ [`byte`] for a signed one — a note's pan and fine tune (TASK-398C).
fn signed_byte(slot: &mut i8, after: &Value) -> Value {
    let previous = *slot;
    if let Some(value) = after.as_int() {
        if let Ok(value) = i8::try_from(value) {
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

    /// ⛔ CRPA8 — what `Sync::admit` rebases an older whole-entity write onto.
    fn current(&self, target: &Target) -> Option<Value> {
        Some(self.value_at(target))
    }

    /// ⛔ R5A-4 — whether anything stands there, copying nothing.
    fn holds(&self, target: &Target) -> Option<bool> {
        Some(self.stands_at(target))
    }

    /// ⛔ S1 — the check `apply` makes, asked before `Sync` records anything.
    ///
    /// ⛔⛔ R1: a peer's operation is never asked this machine's locks — it
    /// was asked them where it started ([`LockRule::Admitted`]).
    fn admissible(&self, operation: &Operation) -> Result<(), ApplyError> {
        self.check_operation(operation, LockRule::Admitted)
    }

    /// ⛔ F2-6 — see [`Project::mend_slots`].
    fn mend(
        &self,
        operation: &mut Operation,
        barred: &BTreeSet<TrackId>,
    ) -> Result<Mend, ApplyError> {
        self.mend_slots(operation, barred)
    }
}

impl Project {
    /// ⛔⛔ **A PEER'S OPERATION, MENDED TO THE SAMPLES THIS MACHINE HOLDS** —
    /// F2-6, the M3 review's second round (2026-10-31; the owner's decision:
    /// repair, don't refuse).
    ///
    /// ▶ R3-5 refuses the removal of a sample a pad or a sampler's slot still
    /// plays, and R3-6 a slot naming a sample that is not in the project. ⚠
    /// For a room both are an arrival order: Ana undoes putting a sample on a
    /// pad (the slot back, then the sample out) while Ben bypasses a device on
    /// that track — a whole track, carrying the slot. Where Ben's was newer it
    /// covered Ana's slot write, so her removal found the pad still playing
    /// and was refused; on her machine his track named a sample that had gone
    /// and was refused. One machine lost the bypass, the other kept the
    /// sample, for good. ⛔ So, as an opened file is (`whole.rs`,
    /// `repair_slots`):
    ///
    /// - **a slot naming a sample that is not here** — in a whole track, the
    ///   master chain or one device's slots — **is emptied**, which is what
    ///   it would have sounded like;
    /// - **a removal empties every slot still playing what it removes**, by an
    ///   edit of its own just before it: one device's slots
    ///   (`Target::DeviceSamples`), or the master chain whole.
    ///
    /// ⚠ Every machine that hears both edits ends with the same empty slot,
    /// whichever came first. ⚠ The added edits are recorded, logged and
    /// journalled as part of the peer's operation — what landed is what a
    /// replay replays. ⛔ **Never a producer's own gesture**: this is called
    /// from `Sync::admit` alone, so a local removal of a sample a pad plays is
    /// still refused (R3-5) and a local slot naming nothing still is (R3-6).
    /// ⚠ One case keeps its refusal: slots the same operation writes again
    /// AFTER the removal (a second write to one place in one gesture).
    ///
    /// ⛔⛔ **ONE WRITE PER DEVICE** — F3-2, the M3 review's third round
    /// (2026-10-31). ▶ An edit was put in per removed sample, so an undo of
    /// *Add samples…* with two files mended into `[slots, out, slots, out]` —
    /// one place written twice, logged and carried on in a snapshot — and a
    /// hostile list of removals into an edit per removal. ⚠ A device already
    /// written earlier in this operation (by the sender, or by this mend for an
    /// earlier removal) has THAT write mended, as the master chain's is; so the
    /// mend adds at most one edit per device, and `Sync::admit` permits what
    /// it made.
    ///
    /// ⛔⛔ **AND A HOSTED PLUGIN HOLDS NO SLOTS** — F3-4: a whole track or
    /// chain carrying slots on one has them emptied here (a producer's own is
    /// refused by `check_chain`), so a sample pinned where nothing plays or
    /// removes it never splits the room.
    ///
    /// ⛔⛔ **AND IT COSTS ONE WALK** — S-1, the M3 closeout's security review
    /// (387.2, 2026-10-31). ▶ Each removal walked every device of every track,
    /// each device it found searched the edits made so far backwards for its
    /// own, and the bound was asked only of the finished mend — so a peer's
    /// 16 KB removal of 128 samples, over 8,192 drum machines playing them all,
    /// held the session lock for 14.7 s on every machine in the room. ⛔ Who
    /// plays a source is asked of `Players` (one walk of the project), each
    /// found where it stands (R5A-1); the edit a device was last written by is
    /// found by its target; and a removal of a sample that is not here has
    /// nobody to look for.
    ///
    /// ⛔⛔ **AND EACH DEVICE IS EMPTIED ONCE, OF EVERY SAMPLE THE OPERATION
    /// REMOVES** — R5A-1/R5A-2, the closeout's fifth review round. ▶ It was
    /// emptied of one sample per removal, so a device playing a hundred removed
    /// samples was found, read and written a hundred times. ⚠ The first
    /// removal that finds it empties all of them: the later removals in the
    /// same operation would have emptied the same write, and a slot the sender
    /// writes again after one is refused as before.
    ///
    /// ⛔⛔ **AND NEVER REFUSED FOR ITS SIZE** — R5A-2. ▶ S-1 stopped here at
    /// `MAX_EDITS`, and what this adds depends on what THIS machine holds: a
    /// removal landed where the drum machines playing it had not arrived yet
    /// and was refused where they had — two songs, for good. ⚠ It adds at most
    /// one edit per stock device here, and every one it adds is named in
    /// [`Operation::mended`], which last-writer-wins skips (R5A-3).
    ///
    /// ⛔⛔ **AND THE PROJECT IS ASKED BEFORE THE WALK** — R6A-1, the
    /// closeout's sixth review round. ▶ R5A-2 let the mend finish whatever
    /// its size, and it ran before the project was asked: 128 removals of
    /// samples 4,096 kits play, with a last edit the project refuses, were
    /// mended into 4,224 edits — permitted, checked — and only then refused,
    /// which is no strike: 153.8 ms under the session lock on every machine,
    /// 678 ms at 16,384 kits, and free to send again. ⛔ What the sender's own
    /// writes name that is not here is emptied first, which walks nothing; the
    /// operation is then checked with R3-5 — the one rule the walk mends — left
    /// out (`check_before_the_walk`). Refused there, nothing is walked. ⚠ What
    /// only the walk can refuse is answered as [`Mend::LeftForALaterWrite`].
    ///
    /// ⛔⛔ **AND A TRACK THE SENDER MAY NOT WRITE IS ASKED BEFORE THE WALK
    /// TOO** — R7-1, the closeout's seventh review round. ▶ Track T handed to
    /// H, a kit on T playing sample S, and X — holding nothing — sends a bare
    /// removal of S: about no track, so the grants let it in; the walk then
    /// wrote every kit, T's among them, and `Sync::admit` refused the mended
    /// operation as outside X's scope. No strike, so free to send again: 69.6
    /// ms at 4,096 kits. ⛔ `barred` is every track the sender may not write
    /// (`Grants::barred`); when a stock device on one of them plays a sample
    /// this operation removes, the answer is [`Mend::Barred`] and nothing is
    /// walked (`Self::plays_on_one_of`). ⚠ The same answer the walk gave: the
    /// sender wrote nothing on those tracks — the grants refused it as it
    /// arrived — so the walk would have found each such device where it
    /// stands here, and written it.
    ///
    /// # Errors
    /// The refusal [`Self::check_operation`] would give, for anything but a
    /// slot still playing a sample this operation removes.
    fn mend_slots(
        &self,
        operation: &mut Operation,
        barred: &BTreeSet<TrackId>,
    ) -> Result<Mend, ApplyError> {
        // ⚠ Most operations name no slot and remove no sample.
        let master = Target::ProjectField {
            field: ProjectField::MasterChain,
        };
        if !operation.edits.iter().any(|edit| {
            matches!(
                (&edit.target, &edit.after),
                (Target::Track { .. }, Value::Track(_))
                    | (Target::DeviceSamples { .. }, Value::Samples(_))
                    | (Target::AudioSource { .. }, Value::Absent)
            ) || (edit.target == master && matches!(edit.after, Value::Chain(_)))
        }) {
            return Ok(Mend::Whole);
        }
        // ⛔ R3-6 and F3-4: what the sender's own writes name that is not
        // here, emptied — one pass over what was sent, nothing walked. ⚠ Asked
        // of the view as each edit lands, so a sample the same operation adds
        // or removes first is counted.
        let mut staged = Staged::new(self);
        for edit in &mut operation.edits {
            let missing = |id: AudioSourceId| !staged.audio_source_exists(id);
            match (&edit.target, &mut edit.after) {
                (Target::Track { .. }, Value::Track(track)) => {
                    mend_chain(&mut track.chain, missing);
                }
                (target, Value::Chain(chain)) if *target == master => {
                    mend_chain(chain, missing);
                }
                (Target::DeviceSamples { .. }, Value::Samples(slots)) => {
                    empty_slots(slots, missing);
                }
                _ => {}
            }
            staged.absorb(edit);
        }
        // ⛔ R5A-1: every sample the operation removes — what a device the
        // mend writes is emptied of, all at once.
        let removed: HashSet<AudioSourceId> = operation
            .edits
            .iter()
            .filter_map(|edit| match (&edit.target, &edit.after) {
                (Target::AudioSource { id }, Value::Absent) => Some(*id),
                _ => None,
            })
            .collect();
        if removed.is_empty() {
            return Ok(Mend::Whole);
        }
        // ⛔⛔ R6A-1: the walk comes only for a sample this project holds
        // (`Staged::removing`) — and only after the project has said yes to
        // everything else.
        if removed.iter().any(|id| self.audio_sources.contains_key(id)) {
            self.check_before_the_walk(operation)?;
            // ⛔ R7-1: and a write the grants refuse, found with no walk.
            if self.plays_on_one_of(barred, &removed) {
                return Ok(Mend::Barred);
            }
        }
        Ok(self.mend_removals(operation, &removed))
    }

    /// ⛔ **Whether a stock device on one of `tracks` plays a sample of
    /// `removed` this project holds** — R7-1: a write [`Self::mend_removals`]
    /// would make there, found without it. ⚠ One step a device of those
    /// tracks alone: at most `tracks` × `MAX_CHAIN_LENGTH` devices, each of at
    /// most `MAX_DEVICE_SAMPLES` slots.
    fn plays_on_one_of(
        &self,
        tracks: &BTreeSet<TrackId>,
        removed: &HashSet<AudioSourceId>,
    ) -> bool {
        tracks
            .iter()
            .filter_map(|track| self.tracks.get(track))
            .flat_map(|track| &track.chain.devices)
            .any(|device| {
                tally(1);
                device.kind.is_stock()
                    && device.samples.iter().flatten().any(|source| {
                        removed.contains(source) && self.audio_sources.contains_key(source)
                    })
            })
    }

    /// ⛔ **Every slot still playing a sample `operation` removes, emptied by an
    /// edit just before the removal** — [`Self::mend_slots`]' walk, F2-6 as
    /// S-1, R5A-1 and R5A-2 shaped it. `removed` is every sample it removes.
    fn mend_removals(&self, operation: &mut Operation, removed: &HashSet<AudioSourceId>) -> Mend {
        let master = Target::ProjectField {
            field: ProjectField::MasterChain,
        };
        let named: HashSet<Target> = operation.edits.iter().map(|edit| edit.target).collect();
        let gone = |each: AudioSourceId| removed.contains(&each);
        let mut staged = Staged::new(self).removing(&operation.edits);
        let mut out: Vec<Edit> = Vec::with_capacity(operation.edits.len());
        // ⛔ R5A-3: which of `out` the mend added.
        let mut added: Vec<u32> = Vec::new();
        // ⛔ S-1: where in `out` each device's slots, and the master chain,
        // were last written — what F3-2 searched back for.
        let mut written: HashMap<Target, usize> = HashMap::new();
        // ⛔ R6A-1: whether a player was left to a write the sender makes later.
        let mut mend = Mend::Whole;
        for edit in std::mem::take(&mut operation.edits) {
            match (&edit.target, &edit.after) {
                // ⛔ S-1: a sample that is not here is named by no slot —
                // `check_sources` holds every write to that, `repair_slots`
                // every file — so its removal has nothing to mend.
                (Target::AudioSource { id }, Value::Absent) if staged.audio_source_exists(*id) => {
                    let source = *id;
                    for (track, device, position) in staged.slots_playing(source) {
                        let Some((_, slots, stock)) = staged
                            .device_at(track, position)
                            .filter(|(found, _, _)| *found == device)
                        else {
                            continue;
                        };
                        if !stock {
                            continue;
                        }
                        let target = Target::DeviceSamples { track, device };
                        // ⛔ F3-2: written earlier in this operation — that
                        // write is the one mended, so no place is written twice.
                        if let Some(earlier) = written.get(&target).and_then(|at| out.get_mut(*at))
                        {
                            if let Value::Samples(held) = &mut earlier.after {
                                empty_slots(held, gone);
                            }
                            staged.absorb(earlier);
                            continue;
                        }
                        // ⚠ Written AFTER the removal: two writes — refused,
                        // and said so (R6A-1).
                        if named.contains(&target) {
                            mend = Mend::LeftForALaterWrite;
                            continue;
                        }
                        let mut slots = slots.to_vec();
                        empty_slots(&mut slots, gone);
                        let emptied = Edit::new(target, Value::Absent, Value::Samples(slots));
                        staged.absorb(&emptied);
                        written.insert(target, out.len());
                        added.push(u32::try_from(out.len()).unwrap_or(u32::MAX));
                        out.push(emptied);
                    }
                    if staged.master_plays(source) {
                        // ⚠ Written whole earlier in this operation: that
                        // write is the one mended. Not written at all: a
                        // write of its own, unless a later one would make it
                        // two.
                        if let Some(earlier) = written.get(&master).and_then(|at| out.get_mut(*at))
                        {
                            if let Value::Chain(chain) = &mut earlier.after {
                                for device in &mut chain.devices {
                                    empty_slots(&mut device.samples, gone);
                                }
                            }
                            staged.absorb(earlier);
                        } else if !named.contains(&master) {
                            let mut chain = self.master_chain.clone();
                            for device in &mut chain.devices {
                                empty_slots(&mut device.samples, gone);
                            }
                            let emptied =
                                Edit::new(master, Value::Absent, Value::Chain(Box::new(chain)));
                            staged.absorb(&emptied);
                            written.insert(master, out.len());
                            added.push(u32::try_from(out.len()).unwrap_or(u32::MAX));
                            out.push(emptied);
                        } else {
                            mend = Mend::LeftForALaterWrite;
                        }
                    }
                }
                _ => {}
            }
            staged.absorb(&edit);
            if matches!(edit.target, Target::DeviceSamples { .. }) || edit.target == master {
                written.insert(edit.target, out.len());
            }
            out.push(edit);
        }
        operation.edits = out;
        operation.mended = added;
        mend
    }
}

/// ⛔ A peer's whole chain, mended — see `Project::mend_slots`: a stock
/// device's slots naming a sample `missing` says is not here are emptied, and
/// a hosted plugin's slots go altogether (F3-4).
fn mend_chain(chain: &mut DeviceChain, missing: impl Fn(AudioSourceId) -> bool) {
    for device in &mut chain.devices {
        if device.kind.is_stock() {
            empty_slots(&mut device.samples, &missing);
        } else {
            device.samples.clear();
        }
    }
}

/// Every slot of `slots` naming a source `gone` says is gone, emptied.
fn empty_slots(slots: &mut [Option<AudioSourceId>], gone: impl Fn(AudioSourceId) -> bool) {
    for slot in slots {
        if slot.is_some_and(&gone) {
            *slot = None;
        }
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

    /// ⛔ CRB5 — the battle every machine in the room holds.
    fn arena(&self) -> Option<&crate::kumite::Arena> {
        self.battle.as_ref()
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
    /// ⛔⛔ TASK-900: **audio covers the ticks its seconds last, from where it starts** — the
    /// one sum a finished take's clip and its live shape both stand on.
    #[test]
    fn audio_covers_the_ticks_its_seconds_last_from_where_it_starts() {
        let project = Project::new(AuthorId::new(), "Take", 0);
        let ppq = u64::from(project.ppq());
        let rate = 48_000_u32;
        // ⚠ Two beats of audio, at whatever tempo a new project has.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = (project.seconds_at(ppq * 2) * f64::from(rate)).round() as u64;
        for start in [0, ppq * 3, ppq * 64 + 17] {
            let covered = project.ticks_covered(start, frames, rate);
            assert!(
                covered.abs_diff(ppq * 2) <= 1,
                "two beats of audio from tick {start} cover {covered} ticks, not {}",
                ppq * 2
            );
        }
        // ⚠ Twice the audio, twice the ticks: the live shape grows as the clip will stand.
        assert!(project.ticks_covered(0, frames * 2, rate).abs_diff(ppq * 4) <= 1);
        // ⚠ Never zero: nothing recorded yet, or no rate at all, is the one tick.
        assert_eq!(project.ticks_covered(ppq, 0, rate), 1);
        assert_eq!(project.ticks_covered(ppq, frames, 0), 1);
    }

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

#[cfg(test)]
mod change_nothing_tests {
    use super::*;
    use crate::ops;
    use crate::track::{Track, TrackKind};

    /// ⛔⛔ **R7-3 — `would_change_nothing` AND `commit` AGREE ABOUT EVERY
    /// GESTURE.**
    ///
    /// ▶ `Session::commit` lets a step past the room's bound through when
    /// [`Project::would_change_nothing`] says it records nothing, and refuses
    /// it otherwise. ⚠ Where the two disagreed one way, a step recorded here
    /// would reach nobody — the room split R6A-5 closed; the other way, a step
    /// that does nothing would be refused. ⛔ So each gesture below is asked
    /// both ways: before, and by committing it to a copy.
    #[test]
    fn would_change_nothing_and_commit_agree_about_every_gesture() {
        let mut project = Project::new(AuthorId::new(), "Agree", 0);
        let (keys, bass) = (
            Track::new(TrackKind::Midi, "Keys"),
            Track::new(TrackKind::Midi, "Bass"),
        );
        let (keys_id, bass_id) = (keys.id, bass.id);
        let mut part = MidiSource::empty("Part", 7_680);
        let notes: Vec<Note> = (0..4_u64)
            .map(|at| ops::note(AuthorId::nil(), at * 4, 4, 60, 100))
            .collect();
        for note in &notes {
            part.notes.insert(note.id, note.clone());
        }
        let part_id = part.id;
        for gesture in [
            ops::add_track(keys),
            ops::add_track(bass),
            ops::add_midi_source(part),
        ] {
            if let Err(error) = project.commit(gesture, 0) {
                panic!("the room is refused: {error}");
            }
        }
        let same: Vec<(NoteId, u8)> = notes.iter().map(|note| (note.id, 100)).collect();
        let mut one = same.clone();
        one[0].1 = 99;
        let order: Vec<TrackId> = project.tracks().iter().map(|track| track.id).collect();
        let mut sloppy = order.clone();
        sloppy.push(order[0]);
        sloppy.push(TrackId::new());
        let Some(whole) = project.track(keys_id).cloned() else {
            panic!("Keys is gone");
        };
        let cases: Vec<(&str, ops::Gesture, bool)> = vec![
            ("nothing at all", (OpKind::EditNotes, Vec::new()), true),
            (
                "every velocity as it is",
                ops::set_velocities(part_id, &same),
                true,
            ),
            (
                "one velocity moved",
                ops::set_velocities(part_id, &one),
                false,
            ),
            ("a name as it is", ops::rename_track(bass_id, "Bass"), true),
            ("a new name", ops::rename_track(bass_id, "Low end"), false),
            (
                "a whole track as it is",
                (
                    OpKind::EditTrack,
                    vec![Edit::new(
                        Target::Track { id: keys_id },
                        Value::Absent,
                        Value::Track(Box::new(whole)),
                    )],
                ),
                true,
            ),
            (
                "the order as it is, written sloppily",
                ops::reorder_tracks(sloppy),
                true,
            ),
            (
                "the order turned round",
                ops::reorder_tracks(order.iter().rev().copied().collect()),
                false,
            ),
        ];
        for (what, gesture, nothing) in cases {
            let said = project.would_change_nothing(&gesture.1);
            let committed = match project.clone().commit(gesture, 1) {
                Ok(committed) => committed,
                Err(error) => panic!("{what}: refused — {error}"),
            };
            assert_eq!(said, nothing, "⛔ {what}: the fixture is not what it says");
            assert_eq!(
                said,
                committed.is_none(),
                "⛔⛔ {what}: `would_change_nothing` says {said}, and `commit` recorded {:?}",
                committed.map(|operation| operation.edits.len())
            );
        }
    }
}

#[cfg(test)]
mod without_history_tests {
    use super::*;
    use crate::ops;
    use crate::track::{Track, TrackKind};

    /// ⛔ **A copy to work on carries everything but the history** — the 425.2
    /// review (G-R5). ▶ *Suggest* and *Mix it for me* cloned the whole project
    /// for every render — every operation the producer ever made among it —
    /// to throw the copy away. ⚠ Every field but the log, and the log empty
    /// and the same author's, so what is committed to the copy is still theirs.
    #[test]
    fn a_copy_without_history_is_the_project_but_its_log() {
        let author = AuthorId::new();
        let mut project = Project::new(author, "Worked on", 0);
        let track = Track::new(TrackKind::Midi, "Keys");
        let id = track.id;
        let source = MidiSource::empty("Verse", 3_840);
        let source_id = source.id;
        for gesture in [
            ops::add_track(track),
            ops::add_midi_source(source),
            ops::place_pattern(id, source_id, 0, 3_840, "Verse"),
            ops::set_master_gain(-6.0),
        ] {
            assert!(
                matches!(project.commit(gesture, 1), Ok(Some(_))),
                "the fixture lands"
            );
        }
        assert_eq!(project.log().len(), 4);

        let copy = project.without_history();
        assert!(
            copy.log().is_empty(),
            "⛔ the producer's history came along: {} operations",
            copy.log().len()
        );
        assert_eq!(copy.author(), author, "the copy is the same author's");
        // ⛔ Everything else, the derived index included.
        assert_eq!(
            Project {
                log: project.log.clone(),
                ..copy.clone()
            },
            project,
            "⛔ the copy lost something that is not history"
        );
        assert_eq!(copy.clips_on(id).len(), 1);
        assert_eq!(copy.placements_of(source_id), 1);

        // ⚠ And the copy works: a commit to it lands, and the original is
        // untouched.
        let mut copy = copy;
        assert!(matches!(
            copy.commit(ops::set_master_gain(0.0), 2),
            Ok(Some(_))
        ));
        assert_eq!(copy.log().len(), 1);
        assert!((project.master_gain_db() + 6.0).abs() < f32::EPSILON);
    }
}
