//! Unlimited undo and redo — ⛔ **per author from the first commit.**
//!
//! ⚠ **Per author before there is anybody else to share a session with**, and
//! that is deliberate: retrofitting authorship into undo is the same trap as
//! retrofitting the log. `Ctrl`/`Cmd`+`Z` undoes **your** last operation, never
//! somebody else's — `prd.md` § 2.5 — and a single-author implementation
//! quietly assumes "the last operation" means "mine", which is exactly the
//! assumption that cannot be unpicked later.
//!
//! # Nothing here is persisted
//!
//! ⛔ **The history is derived from the log, not kept beside it.** An undo is a
//! normal operation whose [`crate::op::Operation::undoes`] names what it
//! reversed, so *what currently stands* is a function of the log alone. Save,
//! quit and reopen therefore restores the undo stack for free, and there is no
//! second record that can disagree with the first.
//!
//! ⚠ [`History::from_log`] rebuilds the index in one pass over the log. Every
//! [`History::undo`] and [`History::redo`] after that is O(1) amortised, which
//! is what FR-012's "undo in under 16 ms at ten thousand operations" needs.

use std::collections::HashMap;

use crate::id::{AuthorId, OpId};
use crate::op::Operation;
use crate::project::{ApplyError, Project};

/// What an undo or a redo did.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// The operation that was recorded to perform it.
    pub operation: Operation,
    /// The operation it reversed.
    pub reversed: OpId,
}

/// The per-author undo and redo stacks, derived from the log.
#[derive(Debug, Clone, Default)]
pub struct History {
    /// Per author, the operations that currently stand, oldest first.
    ///
    /// ⚠ Only operations that are **not** themselves undos. An undo lives on
    /// [`Self::undone`] instead, which is what makes redo the mirror of undo.
    standing: HashMap<AuthorId, Vec<OpId>>,
    /// Per author, the undos that have not been redone, oldest first.
    undone: HashMap<AuthorId, Vec<OpId>>,
    /// Every operation, by id, so a step can be built without a scan.
    by_id: HashMap<OpId, Operation>,
    /// ⛔ **The stamp each operation last began to stand at** — S1, review of
    /// 2026-09-25 (item 10). ▶ Its own stamp, its newest frame's for a drag,
    /// and the REDO's for one that was undone and redone: a redo puts the
    /// original back on the stack with its original, older stamp, so
    /// *"Undo to here"* read a change redone after the moment as older than
    /// it and left it standing. See [`Self::stood_since`].
    since: HashMap<OpId, u64>,
}

impl History {
    /// An empty history.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Rebuilds the stacks from a log. ⚠ One pass; see the module note.
    #[must_use]
    pub fn from_log(operations: &[Operation]) -> Self {
        let mut history = Self::new();
        for operation in operations {
            history.observe(operation);
        }
        history
    }

    /// Takes account of one operation that has just been recorded.
    ///
    /// ⛔ Three cases, and the third is what makes redo work:
    /// 1. a plain edit — it now stands;
    /// 2. an undo of a plain edit — that edit no longer stands, and this undo
    ///    becomes redoable;
    /// 3. an undo **of an undo** — that is a redo, so the original edit stands
    ///    again and there is nothing left to redo.
    pub fn observe(&mut self, operation: &Operation) {
        // ⛔⛔ **A BATTLE IS NOBODY'S UNDO STEP** — F1, final review of
        // 2026-09-25 (B #2).
        //
        // ▶ Since S1 anybody may END a battle, and the close was an ordinary
        // step on the closer's stack. ⚠ Its undo writes the host's arena back
        // under the closer's name, which `Project::apply` refuses
        // (`NotTheHost`, and rightly: nobody opens a battle as somebody else) —
        // so `Ctrl+Z` stopped there for good and every earlier step became
        // unreachable. ⛔ Opening and ending one are Start and End, the panel's
        // own controls; neither is on anybody's stack, nor is an undo of one
        // that an older log still holds.
        if operation
            .edits
            .iter()
            .any(|edit| edit.target == crate::op::Target::Battle)
        {
            return;
        }
        // ⛔⛔ **AN ID SEEN BEFORE IS THE SAME ENTRY, NEWER** — IPA2, RC review of
        // 2026-09-24.
        //
        // ▶ A fader drag merges every frame into the FIRST frame's operation in
        // the log, and `Project::commit_as` now hands back that merged
        // operation — same id, oldest `before`, newest `after` — for every frame.
        // ⚠ This used to push an entry per call, which is exactly how a drag was
        // one undo step per frame in the session and one after a reopen. ▶ So a
        // repeat replaces what is held for the id and moves no stack: the entry
        // is already standing where the first frame put it, and the undo it
        // builds now reverses the whole drag.
        //
        // ⛔⛔ **BUT ONLY ITS OWN AUTHOR'S** — S1, review of 2026-09-25 (item 2).
        // ▶ An id is chosen by its sender, and this replaced the held entry
        // whoever sent it: a peer's edit sent under this producer's id became
        // what this producer's `Ctrl+Z` reversed, and their own change could no
        // longer be undone — across a reopen too, because `from_log` replays
        // the log. ⚠ Somebody else's operation under an id that is taken is
        // held nowhere and on nobody's stack: undo never reaches it.
        if let Some(held) = self.by_id.get_mut(&operation.id) {
            if held.author == operation.author {
                held.clone_from(operation);
                // ⚠ A drag going on stands from its newest frame.
                if let Some(since) = self.since.get_mut(&operation.id) {
                    *since = (*since).max(operation.lamport);
                }
            }
            return;
        }
        self.by_id.insert(operation.id, operation.clone());

        let Some(reversed) = operation.undoes else {
            self.standing
                .entry(operation.author)
                .or_default()
                .push(operation.id);
            self.since.insert(operation.id, operation.lamport);
            return;
        };

        let reversed_was_an_undo = self
            .by_id
            .get(&reversed)
            .is_some_and(|earlier| earlier.undoes.is_some());

        if reversed_was_an_undo {
            // A redo. The undo is spent, and whatever it had reversed stands.
            drop_last(self.undone.entry(operation.author).or_default(), reversed);
            if let Some(original) = self.by_id.get(&reversed).and_then(|undo| undo.undoes) {
                self.standing
                    .entry(operation.author)
                    .or_default()
                    .push(original);
                // ⛔ S1, item 10: it stands again from THIS moment.
                self.since.insert(original, operation.lamport);
            }
        } else {
            // An undo. The edit stops standing and this becomes redoable.
            drop_last(self.standing.entry(operation.author).or_default(), reversed);
            self.undone
                .entry(operation.author)
                .or_default()
                .push(operation.id);
        }
    }

    /// Whether this author has anything to undo.
    #[must_use]
    pub fn can_undo(&self, author: AuthorId) -> bool {
        self.standing
            .get(&author)
            .is_some_and(|ids| !ids.is_empty())
    }

    /// Whether this author has anything to redo.
    #[must_use]
    pub fn can_redo(&self, author: AuthorId) -> bool {
        self.undone.get(&author).is_some_and(|ids| !ids.is_empty())
    }

    /// How deep this author's undo stack is. ⚠ Unlimited — FR-012.
    #[must_use]
    pub fn undo_depth(&self, author: AuthorId) -> usize {
        self.standing.get(&author).map_or(0, Vec::len)
    }

    /// How deep this author's redo stack is.
    #[must_use]
    pub fn redo_depth(&self, author: AuthorId) -> usize {
        self.undone.get(&author).map_or(0, Vec::len)
    }

    /// The operation the next undo would reverse, without doing it.
    ///
    /// ⚠ What the *Edit* menu reads to show *"Undo Move notes"*.
    #[must_use]
    pub fn peek_undo(&self, author: AuthorId) -> Option<&Operation> {
        let id = self.standing.get(&author)?.last()?;
        self.by_id.get(id)
    }

    /// ⛔ **The stamp an operation last began to stand at** — S1, review of
    /// 2026-09-25 (item 10). ▶ For one that was undone and then redone, the
    /// REDO's stamp — the moment it came back — not its own older one. ⚠ What
    /// *"Undo to here"* must compare against the moment; `None` for an id this
    /// history does not hold as standing work.
    #[must_use]
    pub fn stood_since(&self, id: OpId) -> Option<u64> {
        self.since.get(&id).copied()
    }

    /// The operation the next redo would restore, without doing it.
    #[must_use]
    pub fn peek_redo(&self, author: AuthorId) -> Option<&Operation> {
        let id = self.undone.get(&author)?.last()?;
        self.by_id.get(id)
    }

    /// ⛔ **Undoes this author's last operation. Never anybody else's.**
    ///
    /// The inverse is applied and recorded as a new operation naming what it
    /// reversed, so the log stays a record of what happened.
    pub fn undo(
        &mut self,
        project: &mut Project,
        author: AuthorId,
        timestamp: i64,
    ) -> Result<Option<Step>, ApplyError> {
        let Some(target) = self.peek_undo(author).cloned() else {
            return Ok(None);
        };
        self.reverse(project, &target, author, timestamp).map(Some)
    }

    /// ⛔ **Redoes this author's last undo — by undoing the undo.**
    ///
    /// ⚠ The same code path as [`Self::undo`], which is the point of the
    /// [`crate::op::Operation::undoes`] field: there is no separate redo
    /// mechanism to keep in step.
    pub fn redo(
        &mut self,
        project: &mut Project,
        author: AuthorId,
        timestamp: i64,
    ) -> Result<Option<Step>, ApplyError> {
        let Some(target) = self.peek_redo(author).cloned() else {
            return Ok(None);
        };
        self.reverse(project, &target, author, timestamp).map(Some)
    }

    fn reverse(
        &mut self,
        project: &mut Project,
        target: &Operation,
        author: AuthorId,
        timestamp: i64,
    ) -> Result<Step, ApplyError> {
        let lamport = project.next_stamp();
        let inverse = target.undoing(author, lamport, timestamp);
        // ⛔ Applied before it is observed. If `apply` refuses — a peer removed
        // the track this undo would have renamed — the history must not have
        // moved, or the next undo would reverse the wrong operation.
        //
        // ⛔⛔ R1: this machine's own undo or redo, so a track's lock IS asked
        // of it — never reaching into a locked track's notes or clips.
        let applied = project.apply_owned(inverse, crate::project::LockRule::Enforced)?;
        project.record(applied.clone());
        self.observe(&applied);
        Ok(Step {
            operation: applied,
            reversed: target.id,
        })
    }
}

/// Removes the last occurrence of an id from a stack.
///
/// ⚠ **The last, not the first.** An id appears more than once only after a
/// redo puts an operation back on the standing stack; taking the earliest
/// occurrence would then leave the stack in an order the next undo reads wrong.
fn drop_last(stack: &mut Vec<OpId>, id: OpId) {
    if let Some(index) = stack.iter().rposition(|other| *other == id) {
        stack.remove(index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops;
    use crate::track::TrackKind;

    fn project() -> (Project, AuthorId) {
        let author = AuthorId::new();
        (Project::new(author, "Test", 0), author)
    }

    #[test]
    fn one_change_undone_leaves_the_project_where_it_started() {
        let (mut project, author) = project();
        let mut history = History::new();

        let track = crate::track::Track::new(TrackKind::Audio, "Vocal");
        let id = track.id;
        let op = project.commit(ops::add_track(track), 1).unwrap().unwrap();
        history.observe(&op);
        assert_eq!(project.track_count(), 1);

        history.undo(&mut project, author, 2).unwrap();
        assert_eq!(project.track_count(), 0);
        assert!(project.track(id).is_none());
    }

    #[test]
    fn five_hundred_changes_undo_and_redo_back_to_exactly_where_they_were() {
        // ⛔ Phase 3's demoable outcome, stated as a test: make changes, undo
        // 500 of them, redo them, and everything is exactly where it was.
        let (mut project, author) = project();
        let mut history = History::new();

        let track = crate::track::Track::new(TrackKind::Midi, "Keys");
        let id = track.id;
        let op = project.commit(ops::add_track(track), 0).unwrap().unwrap();
        history.observe(&op);

        for n in 1..=500_i64 {
            let op = project
                .commit(ops::rename_track(id, format!("Keys {n}")), n)
                .unwrap()
                .unwrap();
            history.observe(&op);
        }
        assert_eq!(project.track(id).unwrap().name, "Keys 500");

        for _ in 0..500 {
            history.undo(&mut project, author, 0).unwrap();
        }
        assert_eq!(project.track(id).unwrap().name, "Keys");

        for _ in 0..500 {
            history.redo(&mut project, author, 0).unwrap();
        }
        assert_eq!(project.track(id).unwrap().name, "Keys 500");
    }

    #[test]
    fn undo_reverses_only_this_authors_work() {
        // ⛔ The rule that cannot be retrofitted. `Ctrl+Z` undoes YOUR last
        // operation, never somebody else's.
        let me = AuthorId::new();
        let them = AuthorId::new();
        let mut project = Project::new(me, "Room", 0);
        let mut history = History::new();

        let track = crate::track::Track::new(TrackKind::Audio, "Drums");
        let id = track.id;
        let mine = project.commit(ops::add_track(track), 1).unwrap().unwrap();
        history.observe(&mine);

        // Their rename arrives from the room, stamped by them.
        let stamp = project.next_stamp();
        let (kind, edits) = ops::rename_track(id, "Their drums");
        let theirs = Operation::new(them, stamp, kind, edits, 2);
        let theirs = project.accept(&theirs).unwrap();
        history.observe(&theirs);
        assert_eq!(project.track(id).unwrap().name, "Their drums");

        // ⛔ My undo must not touch their rename — it reverses MY add, which is
        // the only operation of mine standing.
        assert_eq!(history.undo_depth(me), 1);
        assert_eq!(history.undo_depth(them), 1);
        let step = history.undo(&mut project, me, 3).unwrap().unwrap();
        assert_eq!(step.reversed, mine.id);
        assert!(project.track(id).is_none());
    }

    #[test]
    fn a_redo_is_an_undo_of_an_undo() {
        // ⚠ The whole reason `Operation::undoes` exists: one mechanism, and the
        // log stays a record of what happened rather than of what stands.
        let (mut project, author) = project();
        let mut history = History::new();

        let track = crate::track::Track::new(TrackKind::Audio, "Bass");
        let op = project.commit(ops::add_track(track), 1).unwrap().unwrap();
        history.observe(&op);

        let undo = history.undo(&mut project, author, 2).unwrap().unwrap();
        assert_eq!(undo.operation.undoes, Some(op.id));

        let redo = history.redo(&mut project, author, 3).unwrap().unwrap();
        assert_eq!(redo.operation.undoes, Some(undo.operation.id));
        assert_eq!(project.track_count(), 1);
        // ⛔ Every step is in the log. Session Rewind scrubs through all four.
        assert_eq!(project.log().len(), 3);
    }

    #[test]
    fn a_new_change_after_an_undo_clears_nothing_it_should_not() {
        let (mut project, author) = project();
        let mut history = History::new();

        let track = crate::track::Track::new(TrackKind::Audio, "A");
        let id = track.id;
        history.observe(&project.commit(ops::add_track(track), 1).unwrap().unwrap());
        history.observe(
            &project
                .commit(ops::rename_track(id, "B"), 2)
                .unwrap()
                .unwrap(),
        );

        history.undo(&mut project, author, 3).unwrap();
        assert_eq!(project.track(id).unwrap().name, "A");
        assert!(history.can_redo(author));

        // ⚠ Undo of the add is still available underneath the rename's undo.
        assert_eq!(history.undo_depth(author), 1);
        history.undo(&mut project, author, 4).unwrap();
        assert!(project.track(id).is_none());
        assert_eq!(history.redo_depth(author), 2);
    }

    #[test]
    fn nothing_to_undo_is_not_an_error() {
        let (mut project, author) = project();
        let mut history = History::new();
        assert!(!history.can_undo(author));
        assert_eq!(history.undo(&mut project, author, 1).unwrap(), None);
        assert_eq!(history.redo(&mut project, author, 1).unwrap(), None);
    }

    #[test]
    fn the_history_rebuilds_itself_from_the_log_alone() {
        // ⛔ Save, quit, reopen — the undo stack has to come back, and it comes
        // back because nothing about it was stored separately to go stale.
        let (mut project, author) = project();
        let mut history = History::new();

        let track = crate::track::Track::new(TrackKind::Audio, "A");
        let id = track.id;
        history.observe(&project.commit(ops::add_track(track), 1).unwrap().unwrap());
        history.observe(
            &project
                .commit(ops::rename_track(id, "B"), 2)
                .unwrap()
                .unwrap(),
        );
        history.undo(&mut project, author, 3).unwrap();

        let rebuilt = History::from_log(project.log().operations());
        assert_eq!(rebuilt.undo_depth(author), history.undo_depth(author));
        assert_eq!(rebuilt.redo_depth(author), history.redo_depth(author));
        assert_eq!(
            rebuilt.peek_undo(author).map(|op| op.id),
            history.peek_undo(author).map(|op| op.id)
        );
    }

    /// ⛔⛔ **A PEER REUSING MY OPERATION ID CANNOT TAKE MY `Ctrl+Z`** — S1,
    /// review of 2026-09-25 (item 2).
    ///
    /// ▶ `observe` treated a repeated id as a drag going on and REPLACED the
    /// held entry, whoever sent it. A peer's edit sent under this producer's id
    /// became what this producer's undo reversed, and their own change could no
    /// longer be undone — and the log kept it that way across a reopen.
    #[test]
    fn a_peer_reusing_my_operation_id_cannot_take_my_undo() {
        let (mut project, me) = project();
        let mut history = History::new();
        let track = crate::track::Track::new(TrackKind::Audio, "Drums");
        let id = track.id;
        let mine = project.commit(ops::add_track(track), 1).unwrap().unwrap();
        history.observe(&mine);

        let them = AuthorId::new();
        let stamp = project.next_stamp();
        let (kind, edits) = ops::rename_track(id, "Theirs");
        let mut theirs = Operation::new(them, stamp, kind, edits, 2);
        theirs.id = mine.id;
        let theirs = project.accept(&theirs).unwrap();
        history.observe(&theirs);

        let peeked = |history: &History| {
            history
                .peek_undo(me)
                .map(|operation| (operation.author, operation.kind))
        };
        assert_eq!(
            peeked(&history),
            Some((me, crate::op::OpKind::AddTrack)),
            "⛔⛔ this producer's Ctrl+Z now reverses a change somebody else made"
        );
        let rebuilt = History::from_log(project.log().operations());
        assert_eq!(
            peeked(&rebuilt),
            Some((me, crate::op::OpKind::AddTrack)),
            "⛔⛔ and the log carries the hijack across a reopen"
        );
    }

    #[test]
    fn the_undo_label_names_the_gesture_it_would_reverse() {
        // ⚠ "Undo Move notes", not "Undo". The key is stable and the front end
        // translates it — Rust has no locale here.
        let (mut project, author) = project();
        let mut history = History::new();
        let track = crate::track::Track::new(TrackKind::Audio, "A");
        history.observe(&project.commit(ops::add_track(track), 1).unwrap().unwrap());

        let peeked = history.peek_undo(author).unwrap();
        assert_eq!(peeked.kind.label_key(), "op.addTrack");
    }
}
