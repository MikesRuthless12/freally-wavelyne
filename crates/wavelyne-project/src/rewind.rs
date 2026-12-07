//! ⛔ **Session Rewind and Branch** — TASK-063, FR-024, § F-10.
//!
//! *"A second timeline — not of the song, of the session. Drag it and watch the
//! arrangement rebuild itself backwards. Stop anywhere and press Branch to fork
//! the project from that moment into an alternate take, keeping both."*
//!
//! ⛔ **SCRUBBING IS A VIEW, NEVER A MUTATION.** § F-10: *"Never mutate the log
//! while scrubbing."* Every function here answers with a NEW project and leaves
//! the log exactly as it was — which is also what makes *"Return to now"* free.
//!
//! ⛔ **SNAPSHOTS ARE WHAT MAKE IT INTERACTIVE.** Replaying ten thousand
//! operations from zero on every scrub frame is unusable; replay from the
//! nearest snapshot is bounded to [`SNAPSHOT_EVERY`].
//!
//! ⛔ **A BRANCH DISCARDS NOTHING.** Both sides survive and the fork point is
//! recorded, which is the difference between this and every DAW's undo stack.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::log::OperationLog;
use crate::op::Operation;
use crate::project::Project;
use crate::AuthorId;

/// ⛔ **How many operations one snapshot covers.**
///
/// ⚠ § F-10 names 250. It is the number that decides whether a scrub is
/// interactive: a replay is bounded to this many operations however long the
/// session is, so the worst frame is the same at ten operations and at ten
/// thousand.
pub const SNAPSHOT_EVERY: usize = 250;

/// The most branches one project may hold.
///
/// ⚠ A bound because a `.wavelyne` is untrusted input, and a branch picker with
/// four billion rows is not a picker.
pub const MAX_BRANCHES: usize = 256;

/// ⛔ **One fork of the session.**
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Branch {
    /// Its identity.
    pub id: crate::id::BranchId,
    /// What the producer calls it.
    pub name: String,
    /// ⛔ **Where it forked**, as a Lamport stamp. § F-10: the fork point is
    /// recorded, so a producer can always see what they branched away from.
    #[ts(type = "number")]
    pub forked_from_lamport: u64,
    /// When, in milliseconds since the epoch.
    #[ts(type = "number")]
    pub created_at: i64,
}

/// ⛔ **One point a scrub can stop at**, as the strip draws it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Moment {
    /// Which operation.
    pub id: String,
    /// Its place in the session's order.
    #[ts(type = "number")]
    pub lamport: u64,
    /// Who made it. ⚠ What the strip colours by.
    pub author: String,
    /// What kind of edit it was. ⚠ What the strip labels by on hover.
    pub kind: String,
    /// When, in milliseconds since the epoch. ⚠ What the strip clusters by.
    #[ts(type = "number")]
    pub at: i64,
}

/// ⛔ **Every moment in the session, oldest first** — what the strip draws.
#[must_use]
pub fn moments(log: &OperationLog) -> Vec<Moment> {
    log.operations()
        .iter()
        .map(|op| Moment {
            id: op.id.to_string(),
            lamport: op.lamport,
            author: op.author.to_string(),
            kind: format!("{:?}", op.kind),
            at: op.timestamp,
        })
        .collect()
}

/// ⛔ **The project as it stood at a Lamport stamp.**
///
/// ⛔ **A NEW project, built into a shadow and handed back.** § F-10: *"Never
/// let a scrub leave the project in a half-rebuilt state on error — rebuild into
/// a shadow project and swap."* Nothing here touches the caller's project or the
/// log, so a scrub that fails halfway leaves a producer exactly where they were.
///
/// ⚠ `from` is the nearest snapshot at or before `lamport` and the stamp it
/// was taken at, when there is one. Passing `None` replays from the very
/// beginning, which is what a session shorter than one snapshot does.
#[must_use]
pub fn replay_to(
    author: AuthorId,
    name: &str,
    created_at: i64,
    operations: &[Operation],
    lamport: u64,
    from: Option<(&Project, u64)>,
) -> Project {
    let mut project = match from {
        Some((snapshot, _)) => snapshot.clone(),
        None => Project::new(author, name, created_at),
    };
    // ⚠ **The snapshot carries its own stamp**, rather than the project
    // storing a high-water mark. A field on `Project` would be derived state
    // the architecture gate is written against — and this is the only caller
    // that needs it. Re-applying what a snapshot already holds is not merely
    // slow, it is WRONG: an *add* twice is a duplicate.
    let already = from.map_or(0, |(_, at)| at);

    for op in operations {
        // ⚠ Strictly after the snapshot and up to and including the stamp: a
        // snapshot AT a stamp already contains that operation.
        if op.lamport <= already || op.lamport > lamport {
            continue;
        }
        // ⚠ **A refused operation is SKIPPED, not fatal.** The log is the
        // truth and it was legal when it was made; a replay that stopped at the
        // first refusal would leave a producer with half a session and no way
        // to tell which half. § F-10: rebuild into a shadow and swap.
        let _ = project.apply(op);
    }
    project
}

/// ⛔ **Which snapshot to replay from**, given how far back a scrub went.
///
/// ⚠ The LAST one at or before the stamp. A snapshot after it holds operations
/// the producer has scrubbed past, and replaying forward cannot take them back.
#[must_use]
pub fn snapshot_before(snapshots: &[(u64, usize)], lamport: u64) -> Option<usize> {
    snapshots
        .iter()
        .rfind(|(at, _)| *at <= lamport)
        .map(|(_, index)| *index)
}

/// The stamps a session should keep snapshots at.
///
/// ⚠ Every [`SNAPSHOT_EVERY`] operations, by the stamp of the operation there.
/// The first operation is never a snapshot point: replaying one operation is
/// cheaper than storing a project.
#[must_use]
pub fn snapshot_points(operations: &[Operation]) -> Vec<u64> {
    operations
        .iter()
        .enumerate()
        .filter(|(at, _)| *at > 0 && at % SNAPSHOT_EVERY == 0)
        .map(|(_, op)| op.lamport)
        .collect()
}
