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

/// ⛔⛔ **THE LONGEST PAUSE INSIDE ONE DRAG, IN MILLISECONDS** — S1, review of
/// 2026-09-25 (item 9).
///
/// ▶ Coalescing had no boundary in time at all: two separate turns of one knob
/// — a minute apart, or either side of a save and a reopen — merged into ONE
/// undo step, and `Ctrl+Z` took back both decisions. ⚠ Nothing on the wire
/// marks where a drag ends, so the gap between frames does: a pointer moving
/// sends frames tens of milliseconds apart, and a second held longer than this
/// without moving is where one gesture stops and the next begins.
pub const COALESCE_WINDOW_MS: u64 = 1_000;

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

    /// ⛔ **Every operation, to be read across** — the lane migration of 2026-11-14
    /// (`Project::migrate_lanes`) and nothing else. ⚠ Not a door for edits: it may rewrite
    /// what a recorded value MEANS in this build's ranges, never which operations there
    /// are, their ids, their stamps or their order.
    pub(crate) fn operations_mut(&mut self) -> &mut [Operation] {
        &mut self.operations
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
    ///
    /// ⛔⛔ **A LATER FRAME OF THE LAST OPERATION MERGES INTO IT** — IPA2, RC
    /// review of 2026-09-24. ▶ A coalesced drag keeps ONE id for all its frames
    /// (see [`Self::append_coalescing`]), and every frame is broadcast and
    /// journalled as it happens — so a peer, and a crash recovery, receive the
    /// same id several times with a newer `after` each time. Pushed as-is, that
    /// was one log entry per frame with the same id: a log that disagreed with
    /// the one that sent it, and an id `History` could not tell apart. ⚠ Merged
    /// the way a local frame is — the older `before`, the newer `after` — so the
    /// receiving log holds exactly the operation the sender's does.
    pub fn append(&mut self, operation: Operation) {
        self.clock.observe(operation.lamport);
        if let Some(previous) = self.operations.last_mut() {
            // ⚠ The very same operation twice is a duplicate delivery, not a
            // second thing that happened.
            if *previous == operation {
                return;
            }
            if previous.id == operation.id && mergeable(previous, &operation) {
                merge(previous, &operation);
                return;
            }
        }
        self.operations.push(operation);
    }

    /// Merges an operation into the one before it, when the gesture allows.
    ///
    /// ⛔ **Only [`OpKind::coalesces`], only the same author, only a continuous
    /// target, and only when the two touch the same targets.** A fader drag
    /// emits an operation per frame and undoing it one frame at a time is not a
    /// feature — but two *different* faders moved in sequence are two gestures,
    /// and merging them would make one undo press move a control the producer
    /// never touched.
    ///
    /// ⛔⛔ **And never into, or out of, an undo** — CRPA16. ▶ An undo keeps the
    /// kind of what it reversed, so the undo of a fader move is `OpKind::Mix` by
    /// the same author on the same target — and the next frame of a NEW drag
    /// was merged into it: the undo's `after` became the new drag's value, so
    /// the log claimed the undo had put the fader where the producer later
    /// dragged it, and a redo "restored" a value nobody had undone.
    ///
    /// ⛔⛔ **And never a click** — CRPA15. ▶ `OpKind::Mix` also covers mute,
    /// solo, arm and monitor. Mute-then-unmute merged into one operation whose
    /// `before` and `after` were both *unmuted*: two decisions became one no-op
    /// in the file. Only a target a producer DRAGS coalesces — see
    /// [`crate::op::Target::is_continuous`].
    ///
    /// ⚠ The merged operation keeps the **older** `before` and the **newer**
    /// `after`, which is what makes one undo return the fader to where the drag
    /// started rather than to one frame ago. ⚠ It keeps the older ID too, so
    /// every later frame is announced — to `History`, the journal and the room —
    /// as the one operation it now is; [`crate::Project::commit_as`] returns it.
    ///
    /// Returns `true` when the operation was merged rather than appended.
    pub fn append_coalescing(&mut self, operation: Operation) -> bool {
        let merged = self
            .operations
            .last_mut()
            .filter(|previous| {
                previous.kind.coalesces()
                    && previous.kind == operation.kind
                    // ⛔ S1, item 9: frames of ONE drag, not two drags.
                    && previous.timestamp.abs_diff(operation.timestamp) <= COALESCE_WINDOW_MS
                    && mergeable(previous, &operation)
            })
            .map(|previous| merge(previous, &operation))
            .is_some();

        self.clock.observe(operation.lamport);
        if !merged {
            self.operations.push(operation);
        }
        merged
    }

    /// ⛔⛔ **WHERE THE LOG STANDS, AS SOMETHING A SAVE CAN REMEMBER** — CRPA15.
    ///
    /// ▶ The application decided *"are there unsaved changes"* by comparing
    /// `len()` against the length at the last save. ⚠ A drag that coalesces
    /// changes the last operation IN PLACE: the length does not move, so a fader
    /// dragged after a save left no unsaved marker, and quitting lost it
    /// silently. ⛔ This moves on every append AND every merge — a merge always
    /// carries a newer Lamport stamp — so comparing marks is the question the
    /// length only pretended to answer.
    #[must_use]
    pub fn mark(&self) -> LogMark {
        LogMark {
            len: self.operations.len(),
            last: self
                .operations
                .last()
                .map(|operation| (operation.id, operation.lamport)),
        }
    }

    /// Everything up to and including a stamp — what Session Rewind scrubs to — in the order it
    /// was applied.
    ///
    /// ⛔ Gemini's review, B-15: **a filter, never a binary search.** The log is in arrival order,
    /// and in a room a peer's operation made at the same time as one here can carry a lower stamp
    /// than the last one here, so the stamps are not sorted and a search cut the log in the wrong
    /// place.
    #[must_use]
    pub fn up_to(&self, lamport: u64) -> Vec<Operation> {
        self.operations
            .iter()
            .filter(|op| op.lamport <= lamport)
            .cloned()
            .collect()
    }
}

/// ⛔ **What [`OperationLog::mark`] answers** — enough to tell whether anything
/// has been recorded since, including a merge into the last operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogMark {
    /// How many operations there were.
    len: usize,
    /// The last one's id and stamp. ⚠ The stamp is what moves on a merge.
    last: Option<(crate::id::OpId, u64)>,
}

/// Whether two runs of edits address exactly the same places, in the same order.
fn same_targets(a: &[Edit], b: &[Edit]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(left, right): (&Edit, &Edit)| left.target == right.target)
}

/// ⛔⛔ **WHERE IN `previous` A LATER FRAME LANDS** — the index of the edit its
/// first edit merges into, or `None` when it does not belong to `previous`.
///
/// ▶ `0` for the ordinary case: a frame addresses exactly what the drag's first
/// frame did. ⛔ R3, review of 2026-09-25: the first frame of a knob drag on a
/// device whose list was never written COMPLETES that list —
/// `[DeviceParams{t,d}, DeviceParam{t,d,i}]` (`chain::set_param_completing`) —
/// and every later frame, the list now full, is `[DeviceParam{t,d,i}]` alone.
/// Those land at `1`, so the whole drag is ONE operation and one press of undo
/// puts the device back as it was saved. ⚠ Only a control of THAT device, and
/// only the control the completion was for: a different knob turned next is a
/// different gesture.
///
/// ⛔⛔ **THE MERGED OPERATION NEVER GOES TO THE ROOM** — F1, final review of
/// 2026-09-25. Re-sent at every frame's newer stamp, the completion it carries
/// covered a collaborator's knob on the same device turned after they had seen
/// it, and it snapped back. The room is sent each frame alone — see
/// `crate::project::Committed` — and a peer's [`OperationLog::append`] lands it
/// here exactly as the local frame did.
fn landing(previous: &Operation, incoming: &Operation) -> Option<usize> {
    if same_targets(&previous.edits, &incoming.edits) {
        return Some(0);
    }
    let (first, rest) = previous.edits.split_first()?;
    let completes = matches!(first.target, crate::op::Target::DeviceParams { .. })
        && same_targets(rest, &incoming.edits)
        && incoming.edits.iter().all(|edit| {
            matches!(edit.target, crate::op::Target::DeviceParam { .. })
                && edit.target.parent() == Some(first.target)
        });
    completes.then_some(1)
}

/// ⛔ **Whether `incoming` may be merged into `previous` at all** — the rules
/// both merge paths share. See [`OperationLog::append_coalescing`].
fn mergeable(previous: &Operation, incoming: &Operation) -> bool {
    previous.author == incoming.author
        // ⛔ CRPA16: never into an undo, never an undo into anything.
        && previous.undoes.is_none()
        && incoming.undoes.is_none()
        && !incoming.edits.is_empty()
        // ⛔ CRPA15: a drag, never a click.
        && incoming.edits.iter().all(|edit| edit.target.is_continuous())
        && landing(previous, incoming).is_some()
}

/// The older `before`, the newer `after`, the newer stamp — for the edits the
/// frame lands on (see [`landing`]).
fn merge(previous: &mut Operation, incoming: &Operation) {
    let from = landing(previous, incoming).unwrap_or(0);
    for (slot, arriving) in previous.edits.iter_mut().skip(from).zip(&incoming.edits) {
        slot.after = arriving.after.clone();
    }
    previous.lamport = incoming.lamport;
    previous.timestamp = incoming.timestamp;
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

    /// ⛔⛔ **TWO DRAGS OF ONE FADER, SECONDS APART, ARE TWO GESTURES** — S1,
    /// review of 2026-09-25 (item 9).
    ///
    /// ▶ Coalescing asked only *"same author, same kind, same continuous
    /// target?"*, so a second, separate drag of the same fader — a minute
    /// later, or after a save and a reopen — merged into the first, and one
    /// press of `Ctrl+Z` took back both decisions.
    #[test]
    fn two_drags_of_one_fader_seconds_apart_are_two_gestures() {
        let author = AuthorId::new();
        let track = TrackId::new();
        let mut log = OperationLog::new(author);
        let mut first = fader(author, 1, track, 0.0, -1.0);
        first.timestamp = 1_000;
        log.append_coalescing(first);
        // ⚠ The same drag going on, a frame later: still one gesture.
        let mut frame = fader(author, 2, track, -1.0, -2.0);
        frame.timestamp = 1_016;
        assert!(
            log.append_coalescing(frame),
            "⛔ a drag's own frame split off"
        );

        let mut again = fader(author, 3, track, -2.0, -6.0);
        again.timestamp = 1_016 + 5_000;
        assert!(
            !log.append_coalescing(again),
            "⛔⛔ a separate drag five seconds later merged into the first"
        );
        assert_eq!(log.len(), 2);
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

    /// ⛔ Gemini's review (2026-12-01), B-15: a room's log is in arrival order, and a peer's
    /// operation made at the same time as one here can carry a lower stamp than the last one
    /// here. A binary search assumed the stamps were sorted, and cut the log in the wrong place.
    #[test]
    fn scrubbing_takes_a_peer_operation_that_arrived_after_a_later_stamp() {
        let (me, them) = (AuthorId::new(), AuthorId::new());
        let track = TrackId::new();
        let mut log = OperationLog::new(me);
        for (author, stamp) in [(me, 1), (me, 2), (me, 5), (them, 3), (them, 4)] {
            log.append(fader(author, stamp, track, 0.0, -1.0));
        }
        let stamps = |upto: u64| {
            log.up_to(upto)
                .iter()
                .map(|op| op.lamport)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            stamps(3),
            vec![1, 2, 3],
            "Session Rewind to 3 dropped or took the wrong ones"
        );
        assert_eq!(stamps(4), vec![1, 2, 3, 4]);
        assert_eq!(
            stamps(5),
            vec![1, 2, 5, 3, 4],
            "every operation, in the order it was applied"
        );
    }
}
