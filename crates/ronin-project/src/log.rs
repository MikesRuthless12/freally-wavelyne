//! The operation log, and the clock that orders it.
//!
//! ⛔ **One log, four readings.** Undo ([`crate::history`]), collaboration
//! (Phase 9), Session Rewind (Phase 5) and the Split Sheet (Phase 10) are all
//! ways of looking at this list. Nothing keeps a second record that could
//! disagree with it.
//!
//! ⚠ **Snapshots are [`crate::journal`]'s business, not this module's.** There
//! used to be a `SNAPSHOT_EVERY` here as well as there, with the same value and
//! nothing reading this one — two public constants for one interval is how a
//! tuning change lands in the wrong file and is right half the time.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::id::AuthorId;
use crate::op::{Edit, Operation};

/// ⛔ **A Lamport clock. The only thing that orders the log.**
///
/// ⚠ Not a wall clock, and the difference is the whole point: a wall clock is
/// not monotonic, is not agreed between two peers, and goes backwards twice a
/// year. A Lamport stamp only ever increases, and merging two peers' clocks is
/// one `max`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
// ⚠ `ts-rs` does not read `#[serde(transparent)]`, so the TypeScript is stated
// here. Without it the binding would be `{ 0: number }` — an object the wire
// format never carries.
#[serde(transparent)]
#[ts(export, export_to = "../../../src/bindings/", type = "number")]
pub struct Lamport(u64);

impl Lamport {
    /// A clock at the beginning of time.
    #[must_use]
    pub const fn new() -> Self {
        Self(0)
    }

    /// The value now, without moving it.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }

    /// Moves the clock on and hands back the new value.
    ///
    /// ⚠ Saturating. `u64::MAX` operations is not reachable — a producer
    /// emitting a thousand a second for a hundred years reaches about 3×10¹² —
    /// but a wrap would silently reorder the entire log, and there is no
    /// recovery from that.
    pub fn tick(&mut self) -> u64 {
        self.0 = self.0.saturating_add(1);
        self.0
    }

    /// Takes account of a stamp seen from somebody else.
    ///
    /// ⛔ **`max`, then the next `tick` is higher than both.** This is what
    /// makes two peers' operations totally orderable without a server, and it is
    /// why Phase 9 needs no clock synchronisation.
    pub fn observe(&mut self, seen: u64) {
        self.0 = self.0.max(seen);
    }
}

/// The list of every operation, in the order they were applied.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct OperationLog {
    /// The person at this machine.
    author: AuthorId,
    /// The clock.
    clock: Lamport,
    /// Every operation, oldest first.
    operations: Vec<Operation>,
}

impl OperationLog {
    /// ⛔⛔ **THIS LOG AS IT IS ALLOWED TO LEAVE THE MACHINE** — TASK-106B.
    ///
    /// ⚠ **The log is the half of the snapshot that is easy to forget.** A
    /// project's `audioSources` map is the obvious place a sample's path lives;
    /// the `add_audio_source` operation that PUT it there holds a second copy,
    /// and a room sends the whole log so that per-author undo still works on the
    /// far side. ▶ Found by `a_room_never_sends_a_sample` on its first run,
    /// after the map had already been stripped.
    #[must_use]
    pub fn shared(&self) -> Self {
        Self {
            author: self.author,
            clock: self.clock,
            operations: self.operations.iter().map(Operation::shared).collect(),
        }
    }

    /// An empty log belonging to one author.
    #[must_use]
    pub fn new(author: AuthorId) -> Self {
        Self {
            author,
            clock: Lamport::new(),
            operations: Vec::new(),
        }
    }

    /// The person at this machine.
    #[must_use]
    pub const fn author(&self) -> AuthorId {
        self.author
    }

    /// ⛔ **Says who is at this machine now.** See `Project::reauthor`.
    ///
    /// ⚠ Only affects who the *next* operation is attributed to; the operations
    /// already here keep the authors who performed them.
    pub fn reauthor(&mut self, author: AuthorId) {
        self.author = author;
    }

    /// The clock's value now.
    #[must_use]
    pub const fn lamport(&self) -> u64 {
        self.clock.get()
    }

    /// The next stamp, moving the clock on.
    pub fn next_stamp(&mut self) -> u64 {
        self.clock.tick()
    }

    /// Takes account of a stamp from a peer. See [`Lamport::observe`].
    pub fn observe(&mut self, seen: u64) {
        self.clock.observe(seen);
    }

    /// How many operations are in the log.
    #[must_use]
    pub fn len(&self) -> usize {
        self.operations.len()
    }

    /// Whether nothing has happened yet.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.operations.is_empty()
    }

    /// Every operation, oldest first.
    #[must_use]
    pub fn operations(&self) -> &[Operation] {
        &self.operations
    }

    /// The most recent operation.
    #[must_use]
    pub fn last(&self) -> Option<&Operation> {
        self.operations.last()
    }

    /// Every operation by one author, most recent first.
    ///
    /// ⚠ **Undo is per author from day one** — even before there are other
    /// authors — because retrofitting authorship into undo is the same trap as
    /// retrofitting the log itself.
    pub fn by_author(&self, author: AuthorId) -> impl DoubleEndedIterator<Item = &Operation> {
        self.operations.iter().filter(move |op| op.author == author)
    }

    /// Puts an operation in the log.
    ///
    /// ⛔ **This does not apply anything.** It records what
    /// [`crate::Project::apply`] already did — the two are separate so that a
    /// replay (recovery, Session Rewind, a peer's operation arriving) can apply
    /// without appending a second copy.
    ///
    /// ⚠ It also moves the clock past the operation's own stamp, so a replayed
    /// log leaves the clock where the session left it rather than at zero.
    pub fn append(&mut self, operation: Operation) {
        self.clock.observe(operation.lamport);
        self.operations.push(operation);
    }

    /// Merges an operation into the one before it, when the gesture allows.
    ///
    /// ⛔ **Only [`OpKind::coalesces`], only the same author, and only when the
    /// two touch the same targets.** A fader drag emits an operation per frame
    /// and undoing it one frame at a time is not a feature — but two *different*
    /// faders moved in sequence are two gestures, and merging them would make
    /// one undo press move a control the producer never touched.
    ///
    /// ⚠ The merged operation keeps the **older** `before` and the **newer**
    /// `after`, which is what makes one undo return the fader to where the drag
    /// started rather than to one frame ago.
    ///
    /// Returns `true` when the operation was merged rather than appended.
    pub fn append_coalescing(&mut self, operation: Operation) -> bool {
        let merged = self
            .operations
            .last_mut()
            .filter(|previous| {
                previous.kind.coalesces()
                    && previous.kind == operation.kind
                    && previous.author == operation.author
                    && same_targets(previous, &operation)
            })
            .map(|previous| {
                for (slot, incoming) in previous.edits.iter_mut().zip(&operation.edits) {
                    slot.after = incoming.after.clone();
                }
                previous.lamport = operation.lamport;
                previous.timestamp = operation.timestamp;
            })
            .is_some();

        self.clock.observe(operation.lamport);
        if !merged {
            self.operations.push(operation);
        }
        merged
    }

    /// Everything up to and including a stamp — what Session Rewind scrubs to.
    #[must_use]
    pub fn up_to(&self, lamport: u64) -> &[Operation] {
        let end = self.operations.partition_point(|op| op.lamport <= lamport);
        &self.operations[..end]
    }
}

/// Whether two operations address exactly the same places, in the same order.
fn same_targets(a: &Operation, b: &Operation) -> bool {
    a.edits.len() == b.edits.len()
        && a.edits
            .iter()
            .zip(&b.edits)
            .all(|(left, right): (&Edit, &Edit)| left.target == right.target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::TrackId;
    use crate::op::{OpKind, Target, TrackField, Value};

    fn fader(author: AuthorId, lamport: u64, track: TrackId, from: f64, to: f64) -> Operation {
        Operation::new(
            author,
            lamport,
            OpKind::Mix,
            vec![Edit::new(
                Target::TrackField {
                    id: track,
                    field: TrackField::GainDb,
                },
                Value::Real(from),
                Value::Real(to),
            )],
            0,
        )
    }

    #[test]
    fn the_clock_only_ever_goes_forwards() {
        let mut clock = Lamport::new();
        assert_eq!(clock.tick(), 1);
        assert_eq!(clock.tick(), 2);
        // ⛔ A stamp from behind must not drag it back — that would let a peer
        // with a slow clock reorder the log.
        clock.observe(1);
        assert_eq!(clock.get(), 2);
        assert_eq!(clock.tick(), 3);
    }

    #[test]
    fn observing_a_peer_ahead_of_us_puts_our_next_stamp_past_theirs() {
        // ⛔ The property that makes two peers' operations totally orderable
        // with no server and no clock synchronisation.
        let mut clock = Lamport::new();
        clock.tick();
        clock.observe(500);
        assert_eq!(clock.tick(), 501);
    }

    #[test]
    fn the_clock_saturates_rather_than_wrapping() {
        // ⚠ Unreachable in practice; a wrap would silently reorder the whole
        // log and there is no recovery from that.
        let mut clock = Lamport::new();
        clock.observe(u64::MAX);
        assert_eq!(clock.tick(), u64::MAX);
    }

    #[test]
    fn a_replayed_log_leaves_the_clock_where_the_session_left_it() {
        // ⛔ Otherwise the first edit after opening a project reuses a stamp the
        // file already contains, and two different operations share an order.
        let author = AuthorId::new();
        let mut log = OperationLog::new(author);
        log.append(fader(author, 40, TrackId::new(), 0.0, -3.0));
        assert_eq!(log.lamport(), 40);
        assert_eq!(log.next_stamp(), 41);
    }

    #[test]
    fn one_fader_dragged_across_frames_collapses_to_one_undo_press() {
        // ⛔ The reason `coalesces` exists.
        let author = AuthorId::new();
        let track = TrackId::new();
        let mut log = OperationLog::new(author);

        log.append_coalescing(fader(author, 1, track, 0.0, -1.0));
        for (n, to) in [-2.0, -3.0, -4.0].into_iter().enumerate() {
            let stamp = 2 + n as u64;
            assert!(log.append_coalescing(fader(author, stamp, track, to + 1.0, to)));
        }

        assert_eq!(log.len(), 1);
        let only = log.last().unwrap();
        // ⚠ The oldest `before`, the newest `after` — one press returns the
        // fader to where the drag started, not to one frame ago.
        assert_eq!(only.edits[0].before, Value::Real(0.0));
        assert_eq!(only.edits[0].after, Value::Real(-4.0));
        assert_eq!(only.lamport, 4);
    }

    #[test]
    fn two_different_faders_are_two_gestures() {
        // ⛔ Merging these would make one undo press move a control the producer
        // never touched.
        let author = AuthorId::new();
        let mut log = OperationLog::new(author);
        log.append_coalescing(fader(author, 1, TrackId::new(), 0.0, -1.0));
        assert!(!log.append_coalescing(fader(author, 2, TrackId::new(), 0.0, -1.0)));
        assert_eq!(log.len(), 2);
    }

    #[test]
    fn a_peers_fader_never_merges_into_ours() {
        // ⛔ Undo is per author. A merge across authors would put somebody
        // else's move inside our undo entry.
        let me = AuthorId::new();
        let them = AuthorId::new();
        let track = TrackId::new();
        let mut log = OperationLog::new(me);
        log.append_coalescing(fader(me, 1, track, 0.0, -1.0));
        assert!(!log.append_coalescing(fader(them, 2, track, -1.0, -2.0)));
        assert_eq!(log.len(), 2);
    }

    #[test]
    fn a_gesture_that_does_not_coalesce_never_merges() {
        let author = AuthorId::new();
        let track = TrackId::new();
        let mut log = OperationLog::new(author);
        let mut note_move = fader(author, 1, track, 0.0, -1.0);
        note_move.kind = OpKind::MoveNotes;
        let mut second = fader(author, 2, track, -1.0, -2.0);
        second.kind = OpKind::MoveNotes;

        log.append_coalescing(note_move);
        assert!(!log.append_coalescing(second));
        assert_eq!(log.len(), 2);
    }

    #[test]
    fn undo_can_find_only_this_authors_operations() {
        let me = AuthorId::new();
        let them = AuthorId::new();
        let track = TrackId::new();
        let mut log = OperationLog::new(me);
        log.append(fader(me, 1, track, 0.0, -1.0));
        log.append(fader(them, 2, track, -1.0, -2.0));
        log.append(fader(me, 3, track, -2.0, -3.0));

        assert_eq!(log.by_author(me).count(), 2);
        assert_eq!(log.by_author(them).count(), 1);
        // ⚠ Most recent first is what undo actually asks for.
        let newest = log.by_author(me).next_back().unwrap();
        assert_eq!(newest.lamport, 3);
    }

    #[test]
    fn scrubbing_to_a_stamp_takes_everything_up_to_and_including_it() {
        let author = AuthorId::new();
        let track = TrackId::new();
        let mut log = OperationLog::new(author);
        for stamp in 1..=5 {
            log.append(fader(author, stamp, track, 0.0, -1.0));
        }
        assert_eq!(log.up_to(3).len(), 3);
        assert_eq!(log.up_to(0).len(), 0);
        assert_eq!(log.up_to(99).len(), 5);
    }
}
