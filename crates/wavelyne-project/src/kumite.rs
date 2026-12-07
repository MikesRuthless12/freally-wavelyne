//! ⛔⛔ **KUMITE — A BATTLE IS A SET OF DISJOINT WINDOWS** — TASK-114, § F-01.
//!
//! # ⛔⛔ THE CLOCK IS NOT THE ENFORCEMENT BOUNDARY, AND IT NEVER CAN BE
//!
//! ⚠ § F-01 models `turnStartedAtTick` / `turnEndsAtTick` and says *"the host's
//! clock is the clock"*. ⛔ **That cannot be built, and not for want of effort:**
//!
//! 1. **There is no shared clock in this codebase.** No RTT measurement anywhere
//!    in `src/lib/room/`, no transport sync between peers; `Date.now()` is used
//!    for chat stamps and the 50 ms cursor throttle and nothing else.
//! 2. ⛔⛔ **More decisively, a wall clock makes [`Sync::admit`] impure.** Two
//!    machines asked about the same bytes at different instants reach **opposite
//!    verdicts**, one applies the operation and the other does not, and the
//!    projects diverge **silently, with no error anywhere** — the single failure
//!    this crate's whole design exists to prevent.
//!
//! ▶ **So every turn gets its own disjoint window, fixed at Start.** *"Whose
//! turn it is"* and *"inside their range"* become the **same predicate**, and
//! the clock is demoted to a countdown on screen.
//!
//! ⚠ **The properties that fall out are worth stating**, because each one is an
//! attack that simply has nowhere to land: stalling the clock buys nothing,
//! because the clock never gates a write. Never yielding is unreachable, because
//! there is nothing to yield. Claiming the turn is impossible, because nothing
//! is claimed. ✅ Clock disagreement costs a countdown that reads wrong by the
//! one-way latency, and loses no edit.
//!
//! # ⛔⛔ THE WINDOW IS IN **TICKS**, NOT IN BARS, AND THAT IS LOAD-BEARING
//!
//! ⚠ A bar is not a fixed number of ticks: `TimeSigMark` can change the metre
//! anywhere on the timeline, so *"bar 9"* is a function of the whole metre map —
//! **mutable project state**. ⛔ A predicate that read it would be exactly the
//! impurity this design exists to remove: one machine applies a metre change,
//! the other has not yet, and the same clip is inside somebody's turn on one
//! machine and outside it on the other.
//!
//! ▶ [`Battle::start`] converts *bars per turn* to ticks **once**, against the
//! metre as it stands at that moment, and stores the result. The arithmetic
//! afterwards is on `u64` and consults nothing. ⚠ A metre change mid-battle
//! therefore moves nobody's window — which is also the right answer: the windows
//! were agreed when the battle began.
//!
//! # ⚠ WHAT IS GATED, SAID PLAINLY
//!
//! ⛔ **Clip placement only.** ▶ A clip carries `start_tick` and `length_ticks`
//! **in the operation's own bytes**, so its window is decidable from the message
//! alone. ⚠ Patterns, tracks, automation lanes, CC lanes and drum lanes are
//! parameter-grained and span the whole timeline by construction — `Target::Note`
//! names a `MidiSourceId`, and a source is deliberately shared across placements,
//! so there is no tick to test.
//!
//! ⛔ **Those are left to the mechanisms that already govern them** — last-writer
//! -wins by Lamport stamp, and [`crate::takeover`] when a producer wants an
//! exclusive scope. ▶ Freezing them for the duration would stop a producer
//! editing the notes of the clip they just legitimately placed, which is the
//! battle's whole gesture. ⚠ Entity ownership by first-writer stamp is the
//! extension that would close this, and it is **not** built here.
//!
//! # ⛔⛔ A BATTLE IS AN OPERATION NOW — CRB5, RC review of 2026-09-24
//!
//! ⚠ **This header used to say the opposite**: *"a battle, like a grant, binds
//! only the machine that holds it … their own [`Battle`] is started by their
//! own machine agreeing to it."* ▶ Nothing ever did the agreeing. The battle
//! existed on the ONE machine that pressed Start: there, a peer's clip in
//! somebody else's bars was refused; everywhere else it landed — so the room
//! disagreed about the arrangement for good — and every machine that did build
//! a turn order built it from its own roster, in its own order.
//!
//! ⛔ **So the battle is project state, written by an operation like every other
//! change** — [`Arena`], through `Target::Battle` and `ops::open_battle` — and
//! it reaches every machine the way a fader move does. The turn order is the one
//! the operation carries, so it is the same everywhere by construction. ▶ It is
//! keyed by [`AuthorId`] rather than by [`PeerId`] because a channel id is this
//! machine's name for a peer and an author is everybody's: `Sync::admit` has
//! already bound the operation's author to the channel it arrived on (see
//! `crate::peer`), so comparing authors is comparing channels.
//!
//! ⚠ **An arena names its own writer as host** — `Project::apply` refuses one
//! opened *as* somebody else.
//!
//! ⛔⛔ **AND ANYBODY MAY CLOSE IT** — S1, review of 2026-09-25. ▶ Only the host
//! could, and only by an explicit Leave: a host who quit or crashed left every
//! later room on that project refusing everybody else's clips in those bars,
//! and nobody could end it or start another. ⚠ Closing only removes a
//! restriction. Two opens at once are two writes to one target and resolve by
//! stamp; the arena never judges what was made before it opened — an
//! operation stamped below the open's Lamport value (`Sync::admit`); and a
//! file never keeps one
//! (`Project::without_battle`) — a battle belongs to a room.
//!
//! ⚠ [`Battle`] — the per-machine, channel-keyed table — is kept for the callers
//! that still build one; `Sync::admit` consults both, and a machine that never
//! starts a local one pays nothing for it.

use serde::{Deserialize, Serialize};

use crate::id::{AuthorId, ClipId};
use crate::op::{ClipField, Edit, Operation, Target, Value};
use crate::peer::PeerId;

/// ⛔ **The most turns a battle may have**, so a hostile or fat-fingered
/// `rounds` cannot make [`Battle::holder_of`] index a huge product.
///
/// ⚠ § F-01's battle is 4 rounds of 4 producers. This is two orders of magnitude
/// above that and still small enough that every window fits in a `u64` of ticks.
pub const MAX_TURNS: u64 = 512;

/// ⛔ **One window of the timeline, and who owns it.** For the panel and the ruler.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Turn {
    /// Which turn this is, counting from zero.
    #[ts(type = "number")]
    pub index: u64,
    /// ⛔ Who may place clips here — a channel, exactly as a grant's holder is.
    pub holder: PeerId,
    /// Where the window begins, in ticks. Inclusive.
    #[ts(type = "number")]
    pub from_tick: u64,
    /// Where it ends, in ticks. ⚠ **Exclusive** — see [`Battle::holder_of`].
    #[ts(type = "number")]
    pub to_tick: u64,
}

/// What [`Battle::verdict`] made of an operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// ✅ No battle, or nothing in this operation is inside the arena.
    Free,
    /// ✅ Every placement in it is inside a window this channel owns.
    Yours,
    /// ⛔ A placement inside somebody else's turn.
    NotYourBars,
    /// ⛔⛔ A clip edit whose window cannot be decided from the operation.
    Unplaceable,
}

/// ⛔⛔ **A BATTLE, OR THE ABSENCE OF ONE.**
///
/// ⚠ `Default` is *no battle running*, so a project that has never heard of
/// Kumite behaves exactly as it did before this module existed.
#[derive(Debug, Clone, Default)]
pub struct Battle {
    /// ⛔ **Immutable once the battle starts**, which is what makes the whole
    /// design convergent: the turn order is not negotiated, claimed or yielded.
    order: Vec<PeerId>,
    /// Where the first turn begins, in ticks.
    origin: u64,
    /// ⚠ Converted from bars **once**, at [`Battle::start`]. See the header.
    ticks_per_turn: u64,
    /// How many times the order repeats.
    rounds: u32,
}

impl Battle {
    /// ⛔⛔ **BEGIN, WITH THE WINDOWS FIXED HERE AND NOWHERE ELSE.**
    ///
    /// `ticks_per_turn` is the caller's *bars per turn* already resolved against
    /// the metre — see the header for why that conversion happens once, up here,
    /// and never inside the predicate.
    ///
    /// ⚠ **Answers `false` and starts nothing** when the order is empty, a turn
    /// would be zero ticks long, or the battle would exceed [`MAX_TURNS`]. ▶ Each
    /// of those makes [`holder_of`](Self::holder_of) meaningless rather than
    /// merely odd: a zero-length turn divides by zero, and an empty order takes
    /// a modulus of zero.
    pub fn start(
        &mut self,
        order: Vec<PeerId>,
        origin: u64,
        ticks_per_turn: u64,
        rounds: u32,
    ) -> bool {
        let turns = u64::from(rounds).saturating_mul(order.len() as u64);
        if order.is_empty() || ticks_per_turn == 0 || turns == 0 || turns > MAX_TURNS {
            return false;
        }
        // ⚠ And the arena has to fit in the timeline's own unit.
        //
        // ⛔ **`checked_mul`, not `saturating_mul`.** ▶ A saturating product
        // inside a `checked_add` defeats the proof it is written to make: the
        // product becomes `u64::MAX`, `origin` is 0, the add succeeds, and the
        // battle starts — after which `schedule()` and `touched()` evaluate
        // exactly the sums this line exists to rule out.
        if turns
            .checked_mul(ticks_per_turn)
            .and_then(|span| origin.checked_add(span))
            .is_none()
        {
            return false;
        }
        self.order = order;
        self.origin = origin;
        self.ticks_per_turn = ticks_per_turn;
        self.rounds = rounds;
        true
    }

    /// ⛔ **Over.** ⚠ Everything written during it stays written — a battle is a
    /// permission, not a container.
    pub fn stop(&mut self) {
        self.order.clear();
        self.origin = 0;
        self.ticks_per_turn = 0;
        self.rounds = 0;
    }

    /// Whether one is running.
    #[must_use]
    pub fn running(&self) -> bool {
        !self.order.is_empty()
    }

    /// How many turns in total.
    #[must_use]
    pub fn turns(&self) -> u64 {
        u64::from(self.rounds).saturating_mul(self.order.len() as u64)
    }

    /// ⛔⛔ **WHO OWNS THE WINDOW THIS TICK FALLS IN.**
    ///
    /// ⚠ `None` means *outside the arena* — before the origin or after the last
    /// turn — which is **free for everybody**, not forbidden to everybody. ▶ A
    /// battle claims a stretch of the timeline; it does not claim the song.
    ///
    /// ⚠ The upper bound is exclusive, so the tick that begins turn 2 belongs to
    /// turn 2 and not to both.
    #[must_use]
    pub fn holder_of(&self, tick: u64) -> Option<&PeerId> {
        if !self.running() || tick < self.origin {
            return None;
        }
        let turn = (tick - self.origin) / self.ticks_per_turn;
        if turn >= self.turns() {
            return None;
        }
        // ⚠ `order` is non-empty here — `running()` is what guarantees it, and
        // it is checked above rather than assumed.
        self.order.get((turn % self.order.len() as u64) as usize)
    }

    /// ⛔ Every window, in order, for the ruler and the panel.
    #[must_use]
    pub fn schedule(&self) -> Vec<Turn> {
        (0..self.turns())
            .filter_map(|index| {
                let from_tick = self.origin + index * self.ticks_per_turn;
                self.order
                    .get((index % self.order.len() as u64) as usize)
                    .map(|holder| Turn {
                        index,
                        holder: holder.clone(),
                        from_tick,
                        to_tick: from_tick + self.ticks_per_turn,
                    })
            })
            .collect()
    }

    /// ⛔⛔ **THE ONE QUESTION THE VALIDATOR ASKS.**
    ///
    /// `from` is the channel the operation arrived on — the only identity a room
    /// has, and the same key a grant uses.
    ///
    /// ⚠ **Whole-operation, never edit-by-edit.** An operation is one gesture and
    /// one undo step; applying half of it would leave a project in a state no
    /// single action produced.
    #[must_use]
    pub fn verdict(&self, operation: &Operation, from: &PeerId, clips: &dyn ClipSpans) -> Verdict {
        if !self.running() {
            return Verdict::Free;
        }
        verdict_over(&operation.edits, clips, |from_tick, to_tick| {
            touched(
                self.origin,
                self.ticks_per_turn,
                self.turns(),
                from_tick,
                to_tick,
                |tick| self.holder_of(tick).map(|holder| holder == from),
            )
        })
    }
}

/// ⛔ **The whole-operation walk both kinds of battle share.**
///
/// ⚠ One loop, so the channel-keyed [`Battle`] and the synced [`Arena`] cannot
/// disagree about which windows an edit touches — the defect two copies of it
/// would have waiting for them.
fn verdict_over(
    edits: &[Edit],
    clips: &dyn ClipSpans,
    touched: impl Fn(u64, u64) -> Verdict,
) -> Verdict {
    let mut seen = Verdict::Free;
    for edit in edits {
        // ⛔ **Both sides of the edit.** ▶ Dragging a clip *out of* somebody
        // else's window is as much a write to that window as dropping one in,
        // and an operation that only checked `after` would let a peer delete
        // every clip in a turn that is not theirs.
        for span in spans_of(edit, clips) {
            let (from_tick, to_tick) = match span {
                Some(span) => span,
                // ⛔⛔ **A CLIP EDIT WITH NO DECIDABLE WINDOW.** ⚠ Refused **and
                // named** rather than silently allowed — the same choice
                // `takeover::Verdict::Unscopable` makes, for the same reason: a
                // permission that fails open is not a permission.
                None => return Verdict::Unplaceable,
            };
            match touched(from_tick, to_tick) {
                Verdict::Free => {}
                Verdict::Yours => seen = Verdict::Yours,
                refused => return refused,
            }
        }
    }
    seen
}

/// ⛔ Whether every window this span overlaps belongs to the writer.
///
/// `mine(tick)` answers for the window that begins at `tick`: `None` for a tick
/// nobody owns, `Some(true)` for the writer's own, `Some(false)` for somebody
/// else's.
///
/// ⚠ **A clip may straddle a boundary**, so this walks the windows rather than
/// testing the start tick. ▶ Testing only the start would let a peer place one
/// very long clip in their own first bar and cover the whole battle with it,
/// which is the obvious way to win and is not a feature.
fn touched(
    origin: u64,
    ticks_per_turn: u64,
    turns: u64,
    from_tick: u64,
    to_tick: u64,
    mine: impl Fn(u64) -> Option<bool>,
) -> Verdict {
    if ticks_per_turn == 0 || turns == 0 {
        return Verdict::Free;
    }
    // ⚠ A zero-length clip still sits somewhere, so the range is at least the
    // tick it starts on.
    let last = to_tick.max(from_tick.saturating_add(1)) - 1;
    let first_turn = from_tick.saturating_sub(origin) / ticks_per_turn;
    let last_turn = last.saturating_sub(origin) / ticks_per_turn;

    let mut seen = Verdict::Free;
    // ⛔ `turns` is a COUNT; the last valid index is one below it. ⚠ An inclusive
    // range to `turns` ran one iteration past the arena — and the guard below
    // then evaluated `origin + (turns + 1) * ticks_per_turn`, the one sum
    // `start()` deliberately did **not** prove fits in a `u64`. ▶ A peer's clip
    // with a far-future `start_tick` reaches exactly there.
    for turn in first_turn..=last_turn.min(turns.saturating_sub(1)) {
        let tick = origin + turn.saturating_mul(ticks_per_turn);
        // ⚠ Skip windows the span does not actually reach — the first turn
        // index is a floor, so a span starting before the origin lands on turn
        // 0 without touching it.
        if tick + ticks_per_turn <= from_tick || tick > last {
            continue;
        }
        match mine(tick) {
            None => {}
            Some(true) => seen = Verdict::Yours,
            Some(false) => return Verdict::NotYourBars,
        }
    }
    seen
}

/// ⛔⛔ **A BATTLE AS PROJECT STATE — THE ONE EVERY MACHINE IN THE ROOM HOLDS** —
/// CRB5.
///
/// ▶ Written by `ops::open_battle` through `Target::Battle`, applied by
/// `Project::apply` like any other edit, so it reaches every peer, the journal,
/// the file and a joiner's snapshot by the doors everything else already uses.
/// See the module header for why it is keyed by [`AuthorId`].
///
/// ⚠ **The windows are in TICKS, resolved once by whoever opened the battle** —
/// the same rule [`Battle::start`] follows and for the same reason: a metre
/// change mid-battle must move nobody's window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Arena {
    /// ⛔ **Who opened it.** `Project::apply` refuses an arena that names
    /// anybody but its own writer. ⚠ S1: anybody may close it.
    #[ts(type = "string")]
    pub host: AuthorId,
    /// ⛔ **The turn order, exactly as the host gave it.** ▶ Canonical because it
    /// travels inside the operation: every machine reads the same list, so
    /// nothing is sorted, negotiated or rebuilt from a local roster.
    #[ts(type = "string[]")]
    pub order: Vec<AuthorId>,
    /// Where the first turn begins, in ticks.
    #[ts(type = "number")]
    pub origin: u64,
    /// How long one turn is, in ticks.
    #[ts(type = "number")]
    pub ticks_per_turn: u64,
    /// How many times the order repeats.
    pub rounds: u32,
}

/// ⛔ **One window of an [`Arena`]**, for the ruler and the panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Seat {
    /// Which turn this is, counting from zero.
    #[ts(type = "number")]
    pub index: u64,
    /// ⛔ Who may place clips here.
    #[ts(type = "string")]
    pub holder: AuthorId,
    /// Where the window begins, in ticks. Inclusive.
    #[ts(type = "number")]
    pub from_tick: u64,
    /// Where it ends, in ticks. ⚠ Exclusive.
    #[ts(type = "number")]
    pub to_tick: u64,
}

impl Arena {
    /// ⛔ **Whether this arena could work** — the rule [`Battle::start`] applies,
    /// applied to a value that arrives from a peer or a file.
    ///
    /// ⚠ An empty order, a zero-length turn, zero rounds, more than
    /// [`MAX_TURNS`], an author named twice, or an arena whose last tick does
    /// not fit a `u64` — each makes [`Self::holder_of`] meaningless rather than
    /// merely odd.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        let turns = self.turns();
        if self.order.is_empty()
            || self.ticks_per_turn == 0
            || turns == 0
            || turns > MAX_TURNS
            || self.order.len() as u64 > MAX_TURNS
        {
            return false;
        }
        // ⛔ One seat per author: a name twice in the order is two answers to
        // "which turn is theirs" that the panel would draw as one person.
        let mut seen = std::collections::BTreeSet::new();
        if !self.order.iter().all(|author| seen.insert(*author)) {
            return false;
        }
        turns
            .checked_mul(self.ticks_per_turn)
            .and_then(|span| self.origin.checked_add(span))
            .is_some()
    }

    /// How many turns in total.
    #[must_use]
    pub fn turns(&self) -> u64 {
        u64::from(self.rounds).saturating_mul(self.order.len() as u64)
    }

    /// ⛔ **Who owns the window this tick falls in** — `None` outside the arena,
    /// which is free for everybody, as it is for [`Battle::holder_of`].
    #[must_use]
    pub fn holder_of(&self, tick: u64) -> Option<AuthorId> {
        if self.order.is_empty() || self.ticks_per_turn == 0 || tick < self.origin {
            return None;
        }
        let turn = (tick - self.origin) / self.ticks_per_turn;
        if turn >= self.turns() {
            return None;
        }
        self.order
            .get((turn % self.order.len() as u64) as usize)
            .copied()
    }

    /// ⛔ Every window, in order, for the ruler and the panel.
    #[must_use]
    pub fn schedule(&self) -> Vec<Seat> {
        if !self.is_valid() {
            return Vec::new();
        }
        (0..self.turns())
            .filter_map(|index| {
                let from_tick = self.origin + index * self.ticks_per_turn;
                self.order
                    .get((index % self.order.len() as u64) as usize)
                    .map(|holder| Seat {
                        index,
                        holder: *holder,
                        from_tick,
                        to_tick: from_tick + self.ticks_per_turn,
                    })
            })
            .collect()
    }

    /// ⛔⛔ **MAY THIS AUTHOR MAKE THESE EDITS?** — the question `Sync::admit`
    /// asks of a peer, and the one the application must ask of its OWN gesture
    /// before committing it, or the gesture lands here and is refused on every
    /// other machine.
    ///
    /// ⚠ Takes the edits rather than an `Operation`, because a local gesture is
    /// checked before it has been stamped — minting a Lamport value to ask
    /// permission would spend one on something that may never happen.
    #[must_use]
    pub fn verdict_for(&self, author: AuthorId, edits: &[Edit], clips: &dyn ClipSpans) -> Verdict {
        if !self.is_valid() {
            return Verdict::Free;
        }
        verdict_over(edits, clips, |from_tick, to_tick| {
            touched(
                self.origin,
                self.ticks_per_turn,
                self.turns(),
                from_tick,
                to_tick,
                |tick| self.holder_of(tick).map(|holder| holder == author),
            )
        })
    }

    /// ⛔ [`Self::verdict_for`] of an operation, by the author it carries.
    ///
    /// ⚠ The author is trustworthy HERE only because `Sync::admit` has already
    /// bound it to the channel the operation arrived on.
    #[must_use]
    pub fn verdict(&self, operation: &Operation, clips: &dyn ClipSpans) -> Verdict {
        self.verdict_for(operation.author, &operation.edits, clips)
    }
}

/// ⛔ **Something that can say where a clip sits.**
///
/// ⚠ A trait rather than `&Project` so `Sync` keeps knowing nothing about the
/// project model — the same shape, and the same reason, as
/// [`crate::takeover::TrackLookup`].
pub trait ClipSpans {
    /// Where a clip starts and ends, in ticks, or `None` if this machine has
    /// never seen it.
    fn span_of_clip(&self, clip: ClipId) -> Option<(u64, u64)>;

    /// ⛔⛔ **The battle every machine in the room holds, if one is open** —
    /// CRB5.
    ///
    /// ⚠ **A provided method on this trait, and that is deliberate.**
    /// `sync::Permissions` is built by struct literal in the application, so a
    /// new field there would break the seam; the project is ALREADY handed in
    /// as `clips`, so the synced battle rides the reference that is already
    /// there, and `Sync::admit` reads it with no change at the call site. ▶ A
    /// lookup that knows no project — a two-line map in a gate — answers `None`,
    /// which is *no battle*.
    fn arena(&self) -> Option<&Arena> {
        None
    }
}

/// ⛔⛔ **THE WINDOWS ONE EDIT TOUCHES, PREFERRING THE OPERATION'S OWN BYTES.**
///
/// ▶ An `Option<(u64, u64)>` per side: `Some` is a decidable span, `None` is *a
/// clip edit nothing can place*. ⚠ An edit that is not about a clip at all
/// yields **nothing** rather than `None` — free, not unplaceable. Those are
/// opposite verdicts and collapsing them would freeze the whole project.
fn spans_of(edit: &crate::op::Edit, clips: &dyn ClipSpans) -> Vec<Option<(u64, u64)>> {
    match &edit.target {
        // ⛔⛔ **`edit.before` IS A FORGERY AND MUST NEVER NAME A WINDOW.**
        //
        // ⚠ **This arm used to read the span out of `before`**, on the reasoning
        // that the bytes carry the clip so the check needs no local state. ▶ That
        // is sound for `after`, which is exactly what `Project::apply` writes.
        // ⛔ It is **false for `before`**: `Project::check` validates only
        // `after`, `Project::apply` writes only `after`, and nothing anywhere
        // cross-checks `before` against the project. It is attacker fiction.
        //
        // ⛔⛔ **THE ATTACK IT ALLOWED, IN ONE MESSAGE.** A peer holding turn
        // `[100,200)` sends `{target: Clip(C), before: Clip{startTick: 100,
        // lengthTicks: 1}, after: Absent}` for a victim's clip `C` sitting at
        // tick 250 inside somebody else's turn. The span came from `before` and
        // read `(100,101)` — inside the sender's own window — so the delete was
        // `Yours`, and `C` was removed. Every clip in every turn was deletable
        // from any channel, with no strike and no error anywhere.
        //
        // ▶ **So the removal side is asked of THIS MACHINE.** An unknown clip is
        // `Unplaceable`, which fails closed and costs the sender nothing.
        Target::Clip { id } => {
            let mut spans = Vec::new();
            // ⚠ A clip is being removed or replaced: where it *actually* is
            // matters, and only this machine knows that.
            //
            // ⛔⛔ **Asked whenever this machine knows the clip, whatever
            // `before` says** (Gemini's review, S-1). It was asked only when
            // `before` named a clip, so `before: Absent` with the victim's clip,
            // moved into the sender's own bar, as `after` named only the
            // sender's window, and `apply` took the clip. A clip this machine
            // has never seen is an add; one `before` names and this machine
            // does not know stays unplaceable.
            match clips.span_of_clip(*id) {
                Some(here) => spans.push(Some(here)),
                None if !matches!(edit.before, Value::Absent) => spans.push(None),
                None => {}
            }
            match &edit.after {
                // ⚠ `saturating_add`: both fields are raw `u64` off the wire, and
                // this runs INSIDE `Sync::admit` — the one function a hostile
                // peer reaches, which must never panic. Every other end-of-clip
                // sum in this crate saturates for the same reason.
                Value::Clip(clip) => spans.push(Some((
                    clip.start_tick,
                    clip.start_tick.saturating_add(clip.length_ticks),
                ))),
                // ⚠ The other half of an add or a delete. It names no window.
                Value::Absent => {}
                // ⛔ A shape this code has not been taught, on a clip target.
                // Refused rather than guessed at.
                _ => spans.push(clips.span_of_clip(*id)),
            }
            spans
        }

        // ⛔⛔ **A MOVE OR A RESIZE, AND BOTH ENDS MATTER.** ▶ `StartTick` and
        // `LengthTicks` arrive as `Value::Ticks`, and the clip's other dimension
        // has to come from this machine — so a clip it has never seen is
        // unplaceable rather than free.
        Target::ClipField { id, field } => {
            let here = clips.span_of_clip(*id);
            match field {
                ClipField::StartTick | ClipField::LengthTicks => {
                    // ⚠ `saturating_*` throughout: every one of these is a raw
                    // `u64` a peer chose, evaluated inside `Sync::admit`.
                    let moved = |value: &Value| match (value, here) {
                        (Value::Ticks(tick), Some((start, end))) => match field {
                            ClipField::StartTick => {
                                Some((*tick, tick.saturating_add(end.saturating_sub(start))))
                            }
                            _ => Some((start, start.saturating_add(*tick))),
                        },
                        _ => None,
                    };
                    vec![here, moved(&edit.before), moved(&edit.after)]
                }
                // ⚠ Gain, mute, name, loop: they do not move the clip, so the
                // only window they touch is the one it already sits in.
                _ => vec![here],
            }
        }

        // ✅ Everything else is not a placement — see the module header on what
        // this deliberately does not gate.
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn battle() -> Battle {
        let mut battle = Battle::default();
        // ▶ Two producers, two rounds, 100 ticks a turn, starting at 0.
        //   Turn 0: ada 0..100   Turn 1: kai 100..200
        //   Turn 2: ada 200..300 Turn 3: kai 300..400
        assert!(battle.start(vec![PeerId::new("ada"), PeerId::new("kai")], 0, 100, 2));
        battle
    }

    #[test]
    fn the_windows_alternate_and_repeat() {
        let battle = battle();
        assert_eq!(battle.holder_of(0), Some(&PeerId::new("ada")));
        assert_eq!(battle.holder_of(99), Some(&PeerId::new("ada")));
        // ⚠ The boundary belongs to the NEXT turn, not to both.
        assert_eq!(battle.holder_of(100), Some(&PeerId::new("kai")));
        assert_eq!(battle.holder_of(250), Some(&PeerId::new("ada")));
        assert_eq!(battle.holder_of(399), Some(&PeerId::new("kai")));
    }

    /// ⛔⛔ **OUTSIDE THE ARENA IS FREE, NOT FORBIDDEN.**
    ///
    /// ⚠ A battle claims a stretch of the timeline. A predicate that answered
    /// "nobody owns this, so nobody may write it" would freeze the rest of the
    /// song for everybody the moment a battle started.
    #[test]
    fn past_the_last_turn_belongs_to_nobody() {
        let battle = battle();
        assert_eq!(battle.holder_of(400), None);
        assert_eq!(battle.holder_of(100_000), None);
    }

    #[test]
    fn a_battle_that_could_not_work_does_not_start() {
        let mut battle = Battle::default();
        assert!(
            !battle.start(vec![], 0, 100, 2),
            "⛔ an empty order divides by zero"
        );
        assert!(
            !battle.start(vec![PeerId::new("ada")], 0, 0, 2),
            "⛔ a zero-length turn divides by zero"
        );
        assert!(
            !battle.start(vec![PeerId::new("ada")], 0, 100, 0),
            "⛔ zero rounds is no battle"
        );
        assert!(
            !battle.start(vec![PeerId::new("ada")], 0, 100, u32::MAX),
            "⛔ a hostile round count must not build a huge schedule"
        );
        assert!(!battle.running(), "⛔⛔ a refused start left state behind");
    }

    #[test]
    fn the_schedule_names_every_window_once() {
        let battle = battle();
        let schedule = battle.schedule();
        assert_eq!(schedule.len(), 4);
        assert_eq!(schedule[0].from_tick, 0);
        assert_eq!(schedule[0].to_tick, 100);
        assert_eq!(schedule[3].holder, PeerId::new("kai"));
        // ⚠ Disjoint: every window begins where the last one ended.
        for pair in schedule.windows(2) {
            assert_eq!(pair[0].to_tick, pair[1].from_tick);
        }
    }

    #[test]
    fn stopping_frees_the_timeline() {
        let mut battle = battle();
        battle.stop();
        assert!(!battle.running());
        assert_eq!(battle.holder_of(0), None);
    }
}
