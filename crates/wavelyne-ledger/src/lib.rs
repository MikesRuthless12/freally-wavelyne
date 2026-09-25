//! # `wavelyne-ledger`
//!
//! The authorship ledger and the Split Sheet export.
//!
//! A third reading of `wavelyne-project`'s operation log. It derives who wrote what;
//! it never keeps a second record that could disagree with the first.
//!
//! # ⛔⛔ THIS CRATE HAD NO CALLER FOR NINE PHASES
//!
//! It was a workspace member from the first commit, its `[dependencies]` was
//! empty, and no crate declared it. Its only test asserted a string constant
//! against itself — a gate that matches its own text and could never go red for
//! anything that mattered. ▶ That is this project's most-recorded defect, and
//! TASK-115A closed it **before** the Split Sheet was derived, so the derivation
//! landed into a seam already proven to reach the screen.
//!
//! # ⛔⛔ AN UNDO IS A NORMAL OPERATION, AND THAT IS THE WHOLE DIFFICULTY
//!
//! ⚠ `Operation::undoes` exists because *"the alternative — popping the log —
//! was rejected"*: a popped log cannot be broadcast, cannot be scrubbed, and
//! cannot answer *"who wrote this"*. ▶ So the log is a record of **what
//! happened**, not of what currently stands.
//!
//! ⛔⛔ **A derivation that counted edits would therefore credit a producer for
//! eight notes they took back — and report it in a document people sign.** Worse,
//! it credits them **twice**: once for the original operation and once for the
//! undo that reversed it.
//!
//! ▶ [`derive`] nets the undone set out **first**, in one pass, before it counts
//! anything. ⚠ **And redo is the same act**: an operation that undoes an *undo*
//! puts the original back, so the reversal has to be resolved transitively
//! rather than by a single `contains` — see [`standing`].
//!
//! # ⛔ THREE PLACES A NAIVE DERIVATION SILENTLY READS ZERO
//!
//! 1. **`devicesAdded` is not an `OpKind`.** `chain::add_device` builds a whole
//!    replacement `Track` and goes through `ops::replace_track` as
//!    `OpKind::EditTrack`. ▶ Devices are recovered by **diffing the `DeviceId`s**
//!    in `Value::Track(before)` against `Value::Track(after)`.
//! 2. ⛔ **`ops::set_master_chain` is a second, separate path**, writing
//!    `Target::ProjectField { MasterChain }` with a `Value::Chain` that the track
//!    diff never sees. ⚠ Every master-bus device is invisible unless both arms
//!    exist, so both arms exist.
//! 3. **A note added inside a new pattern** arrives as `Value::MidiSource`, not
//!    as a `Target::Note` edit — a producer who imports a MIDI file writes
//!    hundreds of notes in one operation with no note target anywhere in it.
//!
//! # ⛔⛔ THE TYPE SYSTEM IS THE GUARD HERE, NOT A TEST
//!
//! [`Contribution`] derives `Serialize` and `TS` and **deliberately not
//! `Deserialize`**. ▶ A derived fact that cannot be deserialised **cannot arrive**
//! from a `.wavelyne`, from a peer's snapshot, from preferences or from the page —
//! it can only ever be computed. ⚠ § F-03's *"never re-enter anything by hand
//! into the derived columns"* becomes a compile error covering code nobody has
//! written yet.
//!
//! ⛔ **And it carries no `String` at all** — only ids, integers and timestamps.
//! A struct with no strings cannot carry a file path or a plugin state blob out
//! of the process whatever the derivation is later taught to read. ▶ Names are
//! resolved by the *exporter*, from ids, at the edge.

use std::collections::{BTreeMap, BTreeSet};

use wavelyne_project::id::{AuthorId, DeviceId, OpId, TrackId};
use wavelyne_project::op::{Operation, Target, Value};
use serde::Serialize;

/// ⛔ **One producer's share of a project, as arithmetic over the log.**
///
/// ▶ `build-prompts-guide.md` § F-03. ⚠ **No `String` fields, deliberately** —
/// see the module header. Names belong to the exporter.
///
/// ⚠ **`parts` is `TrackId`s, not roles** — owner's decision, 2026-09-09. § F-03
/// models `Drums|Melody|Chords|Bass|Counter|Vocal|Other` and **no such field
/// exists**: `TrackKind` is `Audio|Midi|Group|Master` and a `Track` has no role.
/// Inferring one from the drum kit or the instrument device is out by this
/// project's own *arithmetic, not a model* rule — a confidently wrong *"Melody"*
/// in a document people sign is exactly what that rule exists to prevent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Contribution {
    /// Who. ⚠ An id: the handle is unverified and belongs to the negotiated half
    /// of the sheet, not to the derived half.
    #[ts(type = "string")]
    pub author: AuthorId,
    /// ⛔ **Operations that still stand.** Undone work is not counted.
    pub operations: u32,
    /// Notes they wrote that still stand.
    pub notes: u32,
    /// Clips they placed that still stand.
    pub clips: u32,
    /// ⛔ Devices they added, from **both** paths — see the module header.
    pub devices: u32,
    /// ⚠ The tracks they touched, as ids. The exporter resolves the names.
    #[ts(type = "string[]")]
    pub parts: Vec<TrackId>,
    /// When they first wrote, in milliseconds since the Unix epoch.
    ///
    /// ⛔ **For the human reading the sheet, never for ordering.** A wall clock
    /// is not monotonic, is not agreed between peers, and goes backwards twice a
    /// year — `lamport` is the ordering key and it is not in this struct.
    #[ts(type = "number")]
    pub first_at: i64,
    /// When they last wrote.
    #[ts(type = "number")]
    pub last_at: i64,
}

/// ⛔⛔ **THE SPLIT SHEET** — who wrote what, derived from the one operation log.
///
/// ⚠ **`derived` is not decoration.** An empty `contributions` can mean two
/// opposite things — *the derivation has not run* and *the derivation ran and
/// found nobody* — and a producer reading a credit document has to be able to
/// tell them apart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct SplitSheet {
    /// One row per author, most operations first.
    pub contributions: Vec<Contribution>,
    /// ⛔ The denominator every share is a fraction of. ⚠ **Standing operations**,
    /// so it agrees with the numerators above it.
    pub total_operations: u32,
}

/*
 * ⛔⛔ **THERE IS NO `derived` FLAG AND NO `empty()` ANY MORE.**
 *
 * ⚠ Both existed for TASK-115A, when `split_sheet` answered a **placeholder**:
 * an empty `contributions` meant either *the derivation has not run* or *it ran
 * and found nobody*, and a producer signing a credit document has to be able to
 * tell those apart. ▶ The flag carried that distinction honestly.
 *
 * ⛔ **TASK-115 removed the case it distinguished.** `split_sheet` now calls
 * [`derive`], which always runs — so the flag was always `true`, `empty()` had
 * no production caller, and the panel's *"not derived yet"* branch and its
 * eighteen translations were unreachable. ▶ A field that cannot vary is the data
 * form of this project's most-recorded defect, and it would have read as a live
 * safeguard to the next person.
 *
 * ✅ **An empty sheet now means exactly one thing**: the derivation ran and
 * nobody has written anything that still stands. That is a true sentence, and it
 * is the only one this type can now produce.
 */

/// ⛔⛔ **WHICH OPERATIONS STILL STAND.**
///
/// ▶ An undo is a normal operation carrying `undoes: Some(id)`. A **redo** is an
/// operation that undoes *the undo* — so reversal is transitive and cannot be
/// answered by one `contains`.
///
/// ⚠ **Walked newest-first, and that is the whole trick.** An operation is
/// reversed if some *live* operation undoes it; whether that one is live depends
/// on whether anything undoes **it**, which is later in the log. ▶ Going
/// backwards means the answer for every later operation is already known.
///
/// ⛔ The undo *operations themselves* are never counted as work either: they are
/// reversals, not authorship, and counting them would credit a producer for
/// taking something back.
#[must_use]
fn standing(log: &[Operation]) -> Vec<&Operation> {
    let mut reversed: BTreeSet<OpId> = BTreeSet::new();
    let mut undos: BTreeSet<OpId> = BTreeSet::new();

    // ⛔⛔ **AN UNDO MAY ONLY REVERSE ITS OWN AUTHOR'S WORK.**
    //
    // ▶ `Operation::undoes` is a **wire field a peer chose**, and nothing
    // validates it — not `Sync::admit`, not `Project::check`. ⚠ Without this map
    // a peer harvested victim `OpId`s off the broadcast, sent operations with one
    // trivial edit and `undoes: <victim's id>`, and **deleted that work from the
    // sheet on every machine** — driving the victim's share to zero and their
    // own to 100 %, from one JSON field, with no strike.
    //
    // ⚠ `History::observe` was never exposed to this: it keys every stack by
    // `operation.author`, so a foreign `undoes` only ever pops the sender's own.
    // ▶ This is the same invariant, written where the ledger can see it.
    //
    // ⚠ **Only the operations some undo names**, because nothing else is ever
    // looked up — a map of every id to its author was a second copy of the log
    // beside the two small sets below. The same entries win as before: later
    // operations overwrite earlier ones with the same id, in log order.
    let targets: BTreeSet<OpId> = log
        .iter()
        .filter_map(|operation| operation.undoes)
        .collect();
    let author_of: BTreeMap<OpId, AuthorId> = log
        .iter()
        .filter(|operation| targets.contains(&operation.id))
        .map(|operation| (operation.id, operation.author))
        .collect();

    for operation in log.iter().rev() {
        if let Some(target) = operation.undoes {
            // ⚠ An `undoes` naming an operation this log does not hold is not a
            // reversal of anything, and must not mark the sender's own work.
            if author_of.get(&target) != Some(&operation.author) {
                continue;
            }
            undos.insert(operation.id);
            // ⚠ **Only a LIVE undo reverses anything.** An undo that has itself
            // been undone is a redo, and the original stands again.
            if !reversed.contains(&operation.id) {
                reversed.insert(target);
            }
        }
    }

    // ⛔ **The surviving operations, not a set of their ids.** ⚠ Collecting every
    // standing `OpId` into a `BTreeSet` and then asking `contains` per operation
    // is a second copy of the log plus an `O(log n)` probe each — on a 400 000
    // operation project, to tell perhaps fifty undone ones from the rest. ▶ The
    // two sets above stay small because they only ever hold undo targets.
    log.iter()
        .filter(|operation| !reversed.contains(&operation.id) && !undos.contains(&operation.id))
        .collect()
}

/// ⛔⛔ **THE SPLIT SHEET, DERIVED.**
///
/// ▶ One pass to find what stands, one pass to count it. ⚠ Nothing here reads
/// the project model: the log **is** the record, and a second source would be a
/// second opinion about authorship that could disagree with the first.
#[must_use]
pub fn derive(log: &[Operation]) -> SplitSheet {
    // ⛔⛔ **NOBODY'S WORK IS NOT ON THE SHEET** — CRPA17, RC review of
    // 2026-09-24.
    //
    // ▶ `Template::open` commits a new session's tracks, tempo, metre, settings
    // and master through `Project::commit_as(AuthorId::nil(), ..)` — *"authored
    // by nobody"*, which is what keeps them off every producer's undo stack. ⚠
    // This derivation counted them anyway: a row for `00000000-…` holding the
    // scaffolding of every session — in a short session, the LARGEST share of a
    // document people sign — and every nil operation swelled
    // `total_operations`, so each real share was a fraction of work nobody did.
    //
    // ⚠ Filtered AFTER `standing`, not before: an undo is only ever of its
    // author's own work, so a nil operation cannot reverse anybody else's — but
    // the reversal walk is the one place that decides what stands, and it must
    // see the whole log to decide it.
    let live: Vec<&Operation> = standing(log)
        .into_iter()
        .filter(|operation| !operation.author.is_nil())
        .collect();
    // ⛔⛔ **ONE ID IS ONE OPERATION** — S1, review of 2026-09-25. ▶ A peer's
    // drag keeps one id for every frame, and a frame that arrived after an edit
    // of this producer's is a second log entry under it: the sheet counted that
    // drag twice here and once on the machine that made it. ⚠ The LAST entry
    // for an id is the one counted — it holds the drag as it ended.
    let mut last_of: BTreeMap<OpId, usize> = BTreeMap::new();
    for (at, operation) in live.iter().enumerate() {
        last_of.insert(operation.id, at);
    }
    let live: Vec<&Operation> = live
        .iter()
        .enumerate()
        .filter(|(at, operation)| last_of.get(&operation.id) == Some(at))
        .map(|(_, operation)| *operation)
        .collect();

    let mut rows: BTreeMap<AuthorId, Row> = BTreeMap::new();
    for operation in &live {
        let row = rows.entry(operation.author).or_default();
        row.operations += 1;
        row.first_at = Some(match row.first_at {
            Some(at) => at.min(operation.timestamp),
            None => operation.timestamp,
        });
        row.last_at = Some(match row.last_at {
            Some(at) => at.max(operation.timestamp),
            None => operation.timestamp,
        });
        for edit in &operation.edits {
            row.count(edit);
        }
    }

    let mut contributions: Vec<Contribution> = rows
        .into_iter()
        .map(|(author, row)| row.finish(author))
        .collect();
    // ⚠ **Most operations first, then by id.** The tiebreak is not decoration: a
    // sort that left equal rows in map order would reorder a signed document
    // between two runs over identical input.
    contributions.sort_by(|left, right| {
        right
            .operations
            .cmp(&left.operations)
            .then_with(|| left.author.to_string().cmp(&right.author.to_string()))
    });

    SplitSheet {
        total_operations: u32::try_from(live.len()).unwrap_or(u32::MAX),
        contributions,
    }
}

/// ⚠ One author's tallies while they are being built.
#[derive(Default)]
struct Row {
    operations: u32,
    notes: u32,
    clips: u32,
    devices: u32,
    parts: BTreeSet<TrackId>,
    first_at: Option<i64>,
    last_at: Option<i64>,
}

impl Row {
    fn count(&mut self, edit: &wavelyne_project::op::Edit) {
        // ⛔⛔ **DEVICES ARE COUNTED BEFORE THE MATCH, AND THAT IS STRUCTURAL.**
        //
        // ▶ **Two places a naive derivation reads zero, and they were two arms.**
        // `chain::add_device` builds a whole replacement `Track` and goes through
        // `ops::replace_track` as `OpKind::EditTrack` — there is no `AddDevice`
        // kind to count — while `ops::set_master_chain` writes
        // `ProjectField::MasterChain` with a `Value::Chain` that the track diff
        // never sees. ⚠ Written as two arms, a future third path is a third arm
        // somebody has to remember.
        //
        // ⚠ **`chain_of` answers an empty set for every other value**, so this is
        // a no-op everywhere else and the "both paths" rule stops being something
        // an arm can forget.
        self.devices += added(chain_of(&edit.before), chain_of(&edit.after));

        match &edit.target {
            // ⚠ **An added note, not an edited one.** `before == Absent` is what
            // separates *wrote a note* from *nudged somebody else's*.
            Target::Note { .. } => {
                if matches!(edit.before, Value::Absent) {
                    self.notes += 1;
                }
            }

            Target::Clip { .. } => {
                if matches!(edit.before, Value::Absent) {
                    self.clips += 1;
                }
                // ⚠ The clip carries its own track, so a placement credits the
                // part even when the track itself was never edited.
                if let Value::Clip(clip) = &edit.after {
                    self.parts.insert(clip.track_id);
                }
            }

            Target::Track { id } | Target::TrackField { id, .. } => {
                self.parts.insert(*id);
            }

            Target::DrumLane { track, .. }
            | Target::Automation { track, .. }
            | Target::DeviceParam { track, .. } => {
                self.parts.insert(*track);
            }

            // ⛔ **THE THIRD PLACE.** A producer importing a MIDI file writes
            // hundreds of notes in ONE operation, arriving as a whole
            // `Value::MidiSource` with no `Target::Note` anywhere in it.
            Target::MidiSource { .. } => {
                let was = match &edit.before {
                    Value::MidiSource(source) => source.notes.len(),
                    _ => 0,
                };
                let now = match &edit.after {
                    Value::MidiSource(source) => source.notes.len(),
                    _ => 0,
                };
                self.notes += u32::try_from(now.saturating_sub(was)).unwrap_or(u32::MAX);
            }

            _ => {}
        }
    }

    fn finish(self, author: AuthorId) -> Contribution {
        Contribution {
            author,
            operations: self.operations,
            notes: self.notes,
            clips: self.clips,
            devices: self.devices,
            parts: self.parts.into_iter().collect(),
            first_at: self.first_at.unwrap_or(0),
            last_at: self.last_at.unwrap_or(0),
        }
    }
}

/// ⚠ The device ids in a value that might be a track or a chain, in either arm.
fn chain_of(value: &Value) -> BTreeSet<DeviceId> {
    match value {
        Value::Track(track) => track.chain.devices.iter().map(|device| device.id).collect(),
        Value::Chain(chain) => chain.devices.iter().map(|device| device.id).collect(),
        _ => BTreeSet::new(),
    }
}

/// ⚠ How many ids are in `after` and not in `before`.
///
/// ⛔ **A set difference, not a length subtraction.** A gesture that removed one
/// device and added another leaves the count unchanged and must still credit the
/// addition.
fn added(before: BTreeSet<DeviceId>, after: BTreeSet<DeviceId>) -> u32 {
    u32::try_from(after.difference(&before).count()).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests;
