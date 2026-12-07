//! ⛔ **The gate that keeps "every mutation is an `Operation`" true as the
//! codebase grows.**
//!
//! Undo, redo, collaboration, Session Rewind and the Split Sheet are four
//! readings of one log. A mutation that bypasses it breaks all four, silently,
//! and only one of them will ever be noticed. Build Philosophy § 4 states the
//! rule; without this test it decays within two phases, because the way it
//! decays is somebody adding one convenient `set_name(&mut self)` in a hurry.
//!
//! # What it actually checks
//!
//! Two halves, and both are needed:
//!
//! 1. ⛔ **No public `&mut self` method may exist outside the allowlist.** The
//!    source of this crate is parsed with `syn` — not grepped — so a signature
//!    split across three lines, or a comment containing the words, cannot fool
//!    it.
//! 2. ⛔ **No field of `Project` may be public.** The first half is worthless if
//!    `project.tracks.get_mut(&id)` compiles, and no method-level check can see
//!    that.
//!
//! # Why an allowlist rather than a rule about return types
//!
//! ⚠ The obvious alternative — "a public `&mut self` method must return an
//! `Operation`" — was tried and it is worse. `record` returns nothing and is
//! correct; `next_stamp` returns a `u64` and is correct. Both change the *log*
//! rather than the *project*, and no signature distinguishes those. An
//! allowlist with a written reason per entry says which is which, and adding to
//! it is a deliberate act somebody has to justify in review.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use syn::visit::Visit;

// ⚠ An integration test binary links the whole crate's dependency list, so
// `unused_crate_dependencies` fires on every dependency this particular test
// does not name — and CI runs clippy with `-D warnings`. These lines are the
// documented way to say "linked, deliberately not used here". ⛔ They are not an
// `#[allow]`: keeping the lint on means a dependency that becomes genuinely
// unused *by the library* is still a build failure.
use serde as _;
use serde_json as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;
use wavelyne_project as _;

/// The public `&mut self` methods that are allowed to exist, and why each is.
///
/// ⛔ **Adding an entry here is a design decision, not a formality.** Every one
/// of these either produces an `Operation` or changes something that is not
/// project content. If a new entry is neither, the rule has been broken and the
/// entry is the bug.
const ALLOWED: &[(&str, &str)] = &[
    (
        "Project::apply",
        "⛔ THE one function that changes project state. It takes an Operation.",
    ),
    (
        "Project::commit",
        "Stamps a gesture, applies it and records it. It returns the Operation.",
    ),
    (
        "Project::commit_sending",
        "⛔ The same commit, answering what the room is told beside what the log \
         recorded — F1, final review of 2026-09-25: for a later frame of a drag, \
         that frame alone, so an edit it did not make is never re-stamped. It \
         returns both Operations.",
    ),
    (
        "Project::commit_take",
        "⛔ The same commit, for a take that started while its track was \
         unlocked — R2, the M4 code review: it lands on that track past a lock \
         that arrived mid-take, and every other track's lock is still asked. It \
         returns both Operations.",
    ),
    (
        "Project::commit_as",
        "The same, on behalf of somebody else. ⚠ Its one caller is the default \
         session, which authors as nobody so its tracks are in the log and in \
         no producer's undo stack.",
    ),
    (
        "Project::accept",
        "Applies an operation that came from a peer, a replay or an undo.",
    ),
    (
        "Project::record",
        "Appends to the log. ⚠ Changes no track, clip or note.",
    ),
    (
        "Project::next_stamp",
        "Moves the Lamport clock. ⚠ Not project content.",
    ),
    (
        "Project::observe",
        "⛔ Takes account of a stamp seen from a peer — TASK-106. Moves the          Lamport clock and nothing else. ⚠ It exists for the operation that          last-writer-wins DROPPED: an applied one moves the clock through          `accept`, but a superseded one is still evidence of how far the room          has got, and ignoring it would mint a local stamp a peer has spent.",
    ),
    (
        "Project::reauthor",
        "⛔⛔ Says who is at this machine now — TASK-106. It re-authors the LOG,          never the operations in it: each keeps the author who performed it,          which is what per-author undo reads. ⚠ It exists because a project          opened from a file carries the id of whoever SAVED it, and without          this `Ctrl+Z` did nothing at all after any open.",
    ),
    (
        "Project::relink_audio",
        "⛔⛔ Points a source at a file on THIS machine — TASK-106B. ⚠ Where a          machine reads a sample from is that machine's own business and is NOT          project content: two producers in one room resolve the same source to          two different paths, and neither is an edit the other should ever see.          ▶ It exists because a room sends the reference to a sample and never          the sample, so the far side has to point at its OWN copy of the pack.",
    ),
    (
        "Project::keep_device_state",
        "⛔⛔ Keeps what a loaded plugin REPORTED as its state — H1, review item 3. \
         ⚠ The state belongs to THIS machine's instance of the plugin: it never \
         crosses a room (`Device::shared`), it is nobody's undo step, and it is a \
         report FROM the plugin rather than an edit TO the project. As an \
         operation it was a whole-track copy in the log per save — hundreds of MB \
         per save with a few big samplers, until the file could not be opened. \
         It lives in the saved snapshot alone, where one save costs one copy.",
    ),
    (
        "Project::keep_device_latency",
        "⛔ Keeps the delay a loaded plugin REPORTED — H1, review item 5. ⚠ The \
         same reasoning as `keep_device_state`: this machine's copy of the plugin \
         says it, it is saved so a machine without the plugin still compensates, \
         and as a broadcast whole-track commit it dirtied every project on open, \
         left an undo step nobody made, and wiped peers' stored states.",
    ),
    (
        "Project::migrate_lanes",
        "⛔⛔ Reads an OLD file's automation lanes on a widened stock control across to this          build's ranges — the owner's answer of 2026-11-14 (TASK-620's second table: *an old          project's lanes rewritten on load so it sounds as it did*). ⚠ It changes what a stored          fraction MEANS, never what the producer made: every value it asks for is the one the          file always asked for. As an operation it would be an undo step nobody made, dirty every          old project on open, and go to a room whose peers read it at their own ranges. It runs          once, at the door a project arrives through (`wavelyne_app::widened::read_across`,          from `Session::adopt`, `adopt_snapshot` and `accept_recovery`), before anything reads          the project, and the version it records makes the next call a no-op.",
    ),
    (
        "Sync::wrote",
        "⛔ TASK-106's last-writer-wins table. ⚠ It records the STAMP a target          was last written at and holds no project content at all — the only question it answers is whether something newer has already written there.          Holding values would make it a second model that could disagree with          the first, which is the thing this gate exists to prevent.",
    ),
    (
        "Sync::admit",
        "⛔⛔ Turns a peer's bytes into an Operation, or refuses them — TASK-106.          ⚠ It APPLIES nothing: it hands the operation back and          `Session::admit` puts it through `Project::accept`, which is on this          list. The only state it changes is the stamp table above.",
    ),
    (
        "Battle::start",
        "⛔⛔ TASK-114's turn table. ⚠ It holds an immutable peer order and a          window length in TICKS — who may place a clip where, for the length of          one battle. That is SESSION state, never saved and never loaded, and it          is dropped whole when the room closes. ▶ Precedent is `Grants::give`          and `Sync::wrote`, both here for the same reason. ⛔ The windows are          fixed HERE, once, and the predicate that reads them consults nothing —          see `kumite`'s header on why a wall clock cannot be the boundary.",
    ),
    (
        "Battle::stop",
        "The same table, when the battle ends or the room closes. ⚠ Everything          written during a battle stays written: a battle is a permission, not a          container.",
    ),
    (
        "Grants::give",
        "⛔⛔ TASK-112's takeover table. ⚠ It holds a TrackId, a PeerId and a          revoke stamp — who may write where, for as long as a connection lasts.          That is SESSION state and not project content: it is never saved, never          loaded, and dropped whole when the room closes, so two producers in one          room legitimately hold different tables and neither is an edit the          other should see. ▶ Precedent is exact: `Sync::wrote` is here for the          same reason.",
    ),
    (
        "Grants::revoke",
        "The same table, taking one back. ⚠ Stamps the row rather than deleting          it, because an operation the holder minted before the revoke is still          theirs — § F-02. No project content either way.",
    ),
    (
        "Grants::release_holder",
        "The same table, on a disconnect. ⛔ Without it everybody leaves and the          producer is locked out of their own track for the rest of the session          by somebody who is not there.",
    ),
    (
        "Grants::clear",
        "The same table, when the room closes. ⚠ A grant means nothing outside a          room, and keeping one past the close is the same lock-out.",
    ),
    (
        "Binding::check",
        "⛔⛔ TASK-112A's channel→author table. ⚠ It learns which AuthorId a data          channel speaks for, first-writer-wins, so a peer cannot restamp a third          party's author on an operation. ▶ Per-session identity, minted fresh          every connection and never written to a .wavelyne — the opposite of          project content. ⚠ It checks and records in ONE call deliberately: two          calls are two chances for a caller to do one and not the other, and the          one that gets forgotten is always the check.",
    ),
    (
        "Binding::forget",
        "The same table, on a departure. ⛔ Peer ids are minted per session, so a          kept row would let an id the sidecar later hands to somebody else          inherit a stranger's author.",
    ),
    (
        "Sync::forget",
        "The one door to `Binding::forget`, so a departure is one call rather          than two things to remember — see `Session::release_peer`.",
    ),
    (
        "Sync::introduce",
        "⛔ CRB5 — a peer naming its author before its first operation, so a \
         battle can seat it. ⚠ It writes the channel↔author binding and nothing \
         else: the same `Binding::check` an operation's author goes through, and \
         no track, clip or note.",
    ),
    (
        "OperationLog::reauthor",
        "The log half of the same — see `Project::reauthor`. ⚠ Changes no track,          clip or note, and no operation already recorded.",
    ),
    (
        "OperationLog::append",
        "The log recording what apply already did.",
    ),
    (
        "OperationLog::append_coalescing",
        "The same, merging a fader drag into one undo press.",
    ),
    (
        "OperationLog::next_stamp",
        "The Lamport clock lives here.",
    ),
    ("OperationLog::observe", "Merging a peer's clock."),
    ("Lamport::tick", "The clock itself."),
    ("Lamport::observe", "The clock itself."),
    (
        "History::observe",
        "The undo index taking account of an operation that was already recorded.",
    ),
    (
        "History::undo",
        "Produces and applies the inverse Operation. Returns the Step it recorded.",
    ),
    (
        "History::redo",
        "The same act as undo — it undoes an undo.",
    ),
    (
        "RecentProjects::touch",
        "⚠ NOT project state. The recent list lives beside the preferences and \
         is a record of what somebody has been working on — no track, clip or \
         note is reachable from it.",
    ),
    (
        "RecentProjects::remove",
        "The same list. ⚠ It is the user's to edit — TASK-041A.",
    ),
    (
        "RecentProjects::clear",
        "The same list, emptied. ⚠ The user's to clear.",
    ),
    (
        "RecentProjects::refresh_presence",
        "Re-checks which recent files are still on disk. ⚠ Marks, never removes.",
    ),
    (
        "Journal::append",
        "⚠ NOT project state — the opposite. It writes an operation that \
         `Project::apply` has ALREADY applied to a sidecar on disk, so a crash \
         costs nothing. It cannot change a project: it does not have one.",
    ),
    (
        "Journal::snapshot",
        "Writes a whole project to the journal so recovery replays from there \
         rather than from the beginning. ⚠ Reads the project; never writes it.",
    ),
    (
        "Journal::flush",
        "Pushes the journal to the operating system, and to the platter at the \
         boundaries that matter. ⚠ Touches no project state.",
    ),
    (
        "Writer::push",
        "Appends bytes to a `.wavelyne` file being laid out. ⚠ Not project state —          it is a buffer, and the project it came from is behind a shared          reference the whole time.",
    ),
];

/// Types whose fields may be public.
///
/// ⚠ Everything a `Value` can carry is a plain record that travels **inside**
/// an operation. Their fields are public because they are values, not state:
/// you can only get one out of a `Project` behind a shared reference, so
/// mutating it is not possible without going through `apply`.
///
/// ⛔ `Project` is deliberately absent, and that is the point of this list.
const MAY_HAVE_PUBLIC_FIELDS: &[&str] = &[
    "Note",
    // ⛔ TASK-437T: a part of a `Note`'s value (its slide, glide and two mods), reached only
    // through a note the project hands out behind `&`, and written only by `NoteField` edits.
    "NoteExpression",
    // ⛔ TASK-437S: a group of clips, a value carried by `Value::ClipGroups` and reached only
    // behind `Project::clip_groups`' shared reference; written only by `ops::set_clip_groups`.
    "ClipGroup",
    "CcLane",
    "CcPoint",
    "MidiSource",
    "AudioSource",
    //  ⛔ One window of TASK-114's battle, and a value like every other name on
    //  this list. ⚠ `Serialize` + `TS` so the panel and the ruler can draw it,
    //  and deliberately NOT `Deserialize` — nothing decodes a turn off the wire
    //  into an enforcing row, exactly as nothing decodes a `Grant`.
    "Turn",
    //  ⛔⛔ The ROOM's battle — CRB5, RC review of 2026-09-24 — and a value like
    //  every other name on this list. ⚠ Unlike `Turn` it IS `Deserialize`, on
    //  purpose: it is project state now, written through `Target::Battle` by
    //  `ops::open_battle` and reachable only behind `Project::battle`'s shared
    //  reference, so changing one is a write through `apply` — which refuses
    //  anybody but its host. `Seat` is one window of it, drawn and never
    //  decoded, exactly as `Turn` is.
    "Arena",
    "Seat",
    //  ⛔⛔ One row of TASK-112's takeover table, and a value like every other
    //  name on this list. ⚠ It travels OUT to the panel and the track rails
    //  (`Serialize` + `TS`) and is deliberately NOT `Deserialize`: nothing
    //  decodes a grant off the wire, from a .wavelyne or from the page, so a
    //  foreign grant cannot enter this machine's table at all. ▶ That is what
    //  makes "a grant binds only the machine that issued it" an invariant of the
    //  container rather than a comparison somebody can forget.
    "Grant",
    //  ⛔ TASK-112A's borrowed bundle of what `Sync::admit` is allowed to
    //  consult — two shared references and nothing else. ⚠ It owns nothing and
    //  outlives nothing; it exists so the signature is shaped ONCE for the
    //  takeover scope and the kumite turn rather than twice.
    "Permissions",
    //  ⛔ What you must already own to hear a sample — TASK-106B. Two names
    //  that ride inside an `AudioSource`, which is itself on this list; it holds
    //  no project state of its own and is replaced wholesale like every other
    //  value here.
    "Need",
    //  ⛔⛔ OWNER-B3's rack, and a value like every other name on this list. ⚠ It
    //  is replaced WHOLESALE through `Target::Pattern` — `ops::set_pattern` reads
    //  one, changes it, and hands it back — so a public field here is a field of
    //  a value in transit rather than a door into `Project`. ▶ The `patterns`
    //  field on `Project` itself is private, which is the half that matters, and
    //  `the_project_has_no_public_field_to_reach_around_apply` asserts it two
    //  lines below this list is consulted.
    "Pattern",
    //  ⛔ One row of the rack above, and a value for the same reason. ⚠ It names
    //  a track and a clip by ID and owns neither.
    "PatternRow",
    "Clip",
    "WarpMarker",
    "Fade",
    //  A point on a clip's gain envelope — a two-field record that rides
    // INSIDE `Clip`, which is on this list. Reachable only behind a shared
    // reference, so changing one still means a whole-clip write through
    // `apply`. See `GainPoint`.
    "GainPoint",
    // ⛔ TASK-412: a pitch move on a span of an audio clip — a four-field
    // value (two frames, semitones, cents) that rides INSIDE `Clip`'s audio content,
    // which is on this list. Reachable only behind a shared reference, so adding
    // or clearing one is still a whole-clip write through `apply`
    // (`a_pitch_move_is_one_operation.rs`).
    "PitchMove",
    // ⛔ **A producer-defined group of devices** — TASK-102. It rides INSIDE
    // `Track`, which is on this list, and is reachable only behind a shared
    // reference — so switching a group off is still a whole-track write through
    // `apply`, which is what makes it undoable and journalled like every other
    // change. ⚠ `wavelyne_project::groups` has no `&mut Project` anywhere in it
    // for exactly that reason: every one of its functions answers a `Gesture`.
    "DeviceGroup",
    "Track",
    // ⚠ One voice of a drum kit — a four-field record that rides INSIDE
    // `Track`, which is on this list. Reachable only behind a shared reference,
    // so muting a lane still means a write through `apply` against
    // `Target::DrumLane`. See `DrumLane`.
    "DrumLane",
    // ⚠ TASK-380B: the Drum Map and its rows — records that ride INSIDE
    // `Track`, reachable only behind a shared reference, so a map still changes
    // through `apply` against `TrackField::DrumMap`. See `DrumMap`.
    "DrumMap",
    "DrumMapRow",
    // ⛔ The strip's seven knobs — a seven-number record that rides INSIDE
    // `Track`, which is on this list. Reachable only behind a shared reference,
    // so turning a knob still means a write through `apply` against one
    // `TrackField` per knob. See `track::StripFx`.
    "StripFx",
    // ⚠ One parameter's curve, and one point on it — both ride INSIDE
    // `Track`, which is on this list. Reachable only behind a shared reference,
    // so drawing a curve still means a write through `apply` against
    // `Target::Automation`. See `automation::AutomationLane`.
    "AutomationLane",
    "AutomationPoint",
    // ⚠ One choice in a comp — a three-field record that rides INSIDE `Track`,
    // which is on this list. Reachable only behind a shared reference, so a
    // swipe still means a write through `apply`. See `takes::CompRegion`.
    "CompRegion",
    // ⚠ One clip the blade crossed — a request that crosses the seam, not
    // project state at all. It never lives inside a `Project`; it is what a
    // stroke is turned into on the way to `ops::cut`. See `cut::CutAt`.
    "CutAt",
    // ⚠ One note as the analyser heard it — TASK-099A. Like `CutAt`, it is a
    // REQUEST rather than state: it never lives inside a `Project`, it is what
    // `wavelyne-midiex` hands `convert::audio_to_midi` on the way to a gesture, and
    // it is measured in SECONDS because the project is what turns those into
    // ticks. See `convert::Heard`.
    "Heard",
    // ⚠ A saved automation shape and one point of it. `Kata` is reachable only
    // behind a shared reference — `Project::kata` answers `&Kata` — so editing
    // one still means a write through `apply` against `Target::Kata`.
    "Kata",
    "KataPoint",
    // ⚠ **The words for one vocal, and the two things it is made of** —
    // TASK-118, FR-025. Exactly the same argument as `Kata` above: a
    // `LyricTrack` rides in the project's own list and is reachable only behind
    // a shared reference — `Project::lyrics_for` and `Project::lyric_track` both
    // answer `&LyricTrack` — so changing one word still means a write through
    // `apply` against `Target::Lyrics`. ⛔ Public fields are what let
    // `wavelyne_app::lyrics::gesture` build the next version of a sheet **without
    // touching the project**, which is how the fork that protects a sung take is
    // built: it clones, edits the clone, and hands it to `ops::set_lyrics`.
    "LyricTrack",
    "LyricLine",
    "LyricSyllable",
    // ⚠ One placement of a Kata on a lane. It rides INSIDE `AutomationLane`,
    // which rides inside `Track`. ⛔ It carries a Kata's ID and never its
    // points, which is the whole feature — see `kata::Stamp`.
    "Stamp",
    // ⚠ One fork of the session, and one point a scrub can stop at. `Branch`
    // rides in the project's own list and is written through `apply` against
    // `Target::Branch`; `Moment` is a VIEW built for the strip and never lives
    // in a `Project` at all. See `rewind`.
    "Branch",
    "Moment",
    "Device",
    "DeviceChain",
    // ⚠ **A chain preset is a FILE, and none of these three ever lives inside a
    // `Project`** — TASK-084A. `ChainPreset` and `PresetDevice` are what gets
    // written to disk and read back; `Loaded` is the read's result on its way to
    // `chain::replace_chain`, which is the gesture that puts it on a track and
    // therefore the write that goes through `apply`. ⛔ Reading a preset changes
    // nothing at all until that gesture is committed, which is what makes the
    // recall one undo step. See `chain_preset`.
    "ChainPreset",
    "PresetDevice",
    "Loaded",
    // ⚠ What `Project::migrate_lanes` read across — two counts handed back, never project
    // state, and never inside a `Project`.
    "LanesRead",
    "PluginIdentity",
    "InputRouting",
    "OutputRouting",
    "Send",
    "TempoMark",
    "TimeSigMark",
    "LoopSpan",
    //  The session's scale — a two-field record that rides INSIDE
    // `ProjectSettings`, which is itself on this list. It is reachable only
    // behind a shared reference, so changing one still means a whole-settings
    // write through `apply`. See `Scale`.
    "Scale",
    "Marker",
    "Scene",
    // ⚠ TASK-437S: one arrangement — a name and its parked clips and markers.
    // It rides in the project's own list and is written through `apply` against
    // `Target::Arrangement` (a switch, a delete) and `Target::ArrangementName`
    // (a rename); it is reachable only behind a shared reference. See
    // `arrangements`.
    "Arrangement",
    "ProjectSettings",
    "Operation",
    "Edit",
    "Step",
    // ⚠ The container. These are the *result of parsing a file*, not project
    // state: a `Directory` is offsets into a byte slice and an `Opened` is the
    // project plus how far it may be trusted. Nothing here is reachable from a
    // live `Project`.
    "ChunkEntry",
    "Directory",
    "Opened",
    // ⚠ A chunk of an opened file this build does not rewrite, carried to the
    // next save byte for byte — CRPA20. Bytes, a kind and an id; never inside a
    // `Project`.
    "KeptChunk",
    // ⚠ The recent-projects list and the default session. Neither is project
    // state: one is a list of paths beside the preferences, the other is the
    // *shape* a new session opens with — and a `Template` deliberately has
    // nowhere a clip or a source could live. See `template.rs`.
    "RecentProject",
    "RecentProjects",
    "Template",
    "TemplateTrack",
    // ⚠ The journal. A `Replay` is what was read out of a sidecar and a
    // `Recovery` is the offer made to the producer — ⛔ **offered, never
    // applied**, which is the whole point of it being a separate type rather
    // than a project that has already been changed.
    "Replay",
    "Recovery",
];

#[derive(Default)]
struct Surface {
    /// Every public `&mut self` method, as `Type::method`.
    mutators: BTreeSet<String>,
    /// Every type that has at least one public field.
    public_fields: BTreeSet<String>,
    /// The impl block being walked.
    current_type: Option<String>,
}

impl<'ast> Visit<'ast> for Surface {
    fn visit_item_impl(&mut self, node: &'ast syn::ItemImpl) {
        // ⚠ Only inherent impls. A trait impl cannot widen the surface: the
        // trait already decided the signature, and `Visit::visit_item_impl` sees
        // `impl Serialize for X` as well as `impl X`.
        if node.trait_.is_some() {
            return;
        }
        let previous = self.current_type.take();
        self.current_type = type_name(&node.self_ty);
        syn::visit::visit_item_impl(self, node);
        self.current_type = previous;
    }

    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        if !matches!(node.vis, syn::Visibility::Public(_)) {
            return;
        }
        let takes_mut_self = node.sig.inputs.first().is_some_and(|arg| {
            matches!(
                arg,
                syn::FnArg::Receiver(syn::Receiver {
                    mutability: Some(_),
                    reference: Some(_),
                    ..
                })
            )
        });
        if takes_mut_self {
            if let Some(owner) = &self.current_type {
                self.mutators.insert(format!("{owner}::{}", node.sig.ident));
            }
        }
        syn::visit::visit_impl_item_fn(self, node);
    }

    fn visit_item_struct(&mut self, node: &'ast syn::ItemStruct) {
        let has_public_field = node
            .fields
            .iter()
            .any(|field| matches!(field.vis, syn::Visibility::Public(_)));
        if has_public_field {
            self.public_fields.insert(node.ident.to_string());
        }
        syn::visit::visit_item_struct(self, node);
    }
}

fn type_name(ty: &syn::Type) -> Option<String> {
    match ty {
        syn::Type::Path(path) => path.path.segments.last().map(|s| s.ident.to_string()),
        _ => None,
    }
}

fn source_files(dir: &Path, into: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            source_files(&path, into);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            into.push(path);
        }
    }
}

fn walk_the_crate() -> Surface {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    source_files(&src, &mut files);

    // ⛔ A gate that selects nothing must never look like a pass — HANDOFF trap
    // 15. Phase 0 shipped a runner where a typo ran zero gates and printed a
    // tick. If this crate is ever restructured so the walk finds nothing, this
    // test has to fail rather than quietly agree with everything.
    assert!(
        files.len() >= 8,
        "the mutation-surface walk found only {} source files under {}, which \
         means it is checking almost nothing",
        files.len(),
        src.display()
    );

    let mut surface = Surface::default();
    for path in &files {
        // ⛔ A file this walk cannot read is a file it is not checking, which
        // must be a failure rather than a skip — see the count assertion above.
        // ⚠ `panic!` rather than `expect`: `clippy::expect_used` is denied and
        // its test exemption does not reach a free function in an integration
        // test binary.
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) => panic!("{} could not be read: {error}", path.display()),
        };
        let parsed = syn::parse_file(&text)
            .unwrap_or_else(|error| panic!("{} does not parse: {error}", path.display()));
        surface.visit_file(&parsed);
    }
    surface
}

#[test]
fn no_function_changes_project_state_without_producing_an_operation() {
    let surface = walk_the_crate();
    let allowed: BTreeSet<&str> = ALLOWED.iter().map(|(name, _)| *name).collect();

    // ⚠ The walk has to find the ones we know about, or it is not working.
    assert!(
        surface.mutators.contains("Project::apply"),
        "the walk did not even find `Project::apply`, so it is not parsing this \
         crate: {:?}",
        surface.mutators
    );

    let unexpected: Vec<&String> = surface
        .mutators
        .iter()
        .filter(|name| !allowed.contains(name.as_str()))
        .collect();

    assert!(
        unexpected.is_empty(),
        "⛔ These public `&mut self` methods can change state without producing \
         an `Operation`:\n  {}\n\nEvery mutation in Wavelyne is an `Operation` — \
         undo, redo, collaboration, Session Rewind and the Split Sheet are four \
         readings of one log, and a mutation that bypasses it breaks all four \
         silently.\n\nEither route the change through `Project::commit`, or — if \
         it genuinely does not touch project content — add it to `ALLOWED` in \
         this file **with the reason**.",
        unexpected
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>()
            .join("\n  ")
    );
}

#[test]
fn the_project_has_no_public_field_to_reach_around_apply() {
    // ⛔ The half no method-level check can see. `Project::apply` being the only
    // mutator is worth nothing if `project.tracks.get_mut(&id).unwrap().name = …`
    // compiles.
    let surface = walk_the_crate();

    let allowed: BTreeSet<&str> = MAY_HAVE_PUBLIC_FIELDS.iter().copied().collect();
    let leaks: Vec<&String> = surface
        .public_fields
        .iter()
        .filter(|name| !allowed.contains(name.as_str()))
        .collect();

    assert!(
        leaks.is_empty(),
        "⛔ These types expose public fields and are not on the value allowlist: \
         {leaks:?}\n\n`Project`'s state must be reachable only behind a shared \
         reference, so that `apply` is the single way in."
    );
    assert!(
        !surface.public_fields.contains("Project"),
        "⛔ `Project` has a public field. Every mutation must go through `apply`."
    );
}

#[test]
fn every_allowlist_entry_carries_a_reason_and_still_exists() {
    // ⚠ An allowlist that accumulates dead entries stops being a list of
    // decisions and becomes a list of things nobody dares remove.
    let surface = walk_the_crate();

    for (name, reason) in ALLOWED {
        assert!(
            !reason.trim().is_empty(),
            "the allowlist entry for {name} has no reason"
        );
        assert!(
            surface.mutators.contains(*name),
            "⛔ `{name}` is on the mutation allowlist and no longer exists. \
             Remove it — a stale exemption is how the next one gets waved \
             through."
        );
    }
}
