//! ⛔⛔ **OPERATION SYNC AND PER-AUTHOR UNDO — TASK-106.**
//!
//! ▶ **Roadmap TASK-106:** *"Operations broadcast on the data channel, applied
//! in Lamport order, last-writer-wins per target. ⛔ **`Ctrl/Cmd+Z` undoes
//! *your* last operation, never somebody else's** — this is the payoff for
//! building the log in Phase 3. ⚠ Every inbound message is schema-validated and
//! bounds-checked before it touches project state; a peer is not trusted. Three
//! malformed messages disconnects them."*
//!
//! # ⛔ Per-author undo is already built, and that is the point
//!
//! ⚠ **This module adds nothing to undo.** [`crate::history::History`] has been
//! keyed by [`AuthorId`] since Phase 3 — *"per author before there is anybody
//! else to share a session with, and that is deliberate: retrofitting authorship
//! into undo is the same trap as retrofitting the log"*. ▶ So the payoff this
//! task claims is collected by **doing nothing special**: an operation that
//! arrives from a peer carries their `author`, is appended like any other, and
//! `Ctrl+Z` still walks this machine's own stack.
//!
//! ⚠ **The clock is not this module's to move.** [`Verdict::Superseded`] hands
//! the dropped operation's stamp back so the caller can observe it; an applied
//! one moves the clock when `Project::accept` appends it. ▶ Owning a `&mut
//! OperationLog` here would have made `Sync` a second thing that can write to
//! the log, which is the one thing Phase 3 built the log to prevent.
//!
//! ⛔ **The one thing that would break it is minting a local author id for an
//! inbound operation**, which is the obvious way to make the types line up and
//! would silently make every peer's edit undoable by everybody. [`admit`]
//! refuses an operation whose author is this machine's own — see
//! [`SyncError::Impersonation`].
//!
//! # ⛔⛔ WHY LAST-WRITER-WINS NEEDS NO BUFFER
//!
//! ⚠ *"Applied in Lamport order"* reads like it needs a reorder buffer, and it
//! does not — which matters, because a buffer waiting for an operation that will
//! never arrive is a room that stops responding.
//!
//! ▶ **Ordering is used to decide, not to sequence.** Every target remembers the
//! [`Stamp`] of the last operation that wrote to it. An arrival with a lower
//! stamp is *superseded* and dropped; a higher one is applied. Two peers that
//! receive the same two operations in opposite orders therefore end up at the
//! same value:
//!
//! | | receives | applies | ends at |
//! |---|---|---|---|
//! | Peer A | 5 then 7 | 5, then 7 | **7** |
//! | Peer B | 7 then 5 | 7, then 5 is superseded | **7** |
//!
//! ⛔ **The tie-break is the author id, and it is not decoration.** Two peers can
//! legitimately mint the same Lamport value; without a second key the table
//! above has a coin toss in it and the two machines diverge silently. See
//! [`Stamp`].
//!
//! ⛔⛔ **"A target" covers every entity it sits inside** — CRPA8. A fader move
//! (`TrackField`) and a bypass (a whole `Track`) are two targets on one track;
//! compared only exactly, they never met and the room kept whichever each
//! machine applied last. ▶ Every leaf value now takes the newest write that
//! covers it — see `Target::parent` and [`Sync::admit`].
//!
//! ⛔⛔ **AND IT IS DECIDED PER EDIT, NOT PER OPERATION** — S1, review of
//! 2026-09-25. ▶ One covered edit used to drop the WHOLE operation, but only
//! on the machines where the newer write had already arrived: a two-clip move
//! lost its second clip on one machine and kept it on another, for good. ⚠
//! Only the covered edits go now, and the rest land on every machine alike —
//! `tests/every_arrival_order_converges.rs` replays three machines through
//! every arrival order to hold that.
//!
//! ⛔⛔ **AND A REMOVAL BEATS A CHANGE TO WHAT IT REMOVED** — F1, final review
//! of 2026-09-25. ▶ Whether a track, clip, source or pattern exists is decided
//! by the newest edit that added or removed it, never by one that only changed
//! it (`Sync::lands`): a recolour newer than a track's removal no longer keeps
//! the track's clip — and so the track — alive on some machines only.
//!
//! ⚠ **What still differs, said plainly.** A NEW child written into an entity a
//! concurrent operation removes — a clip placed on a track somebody deleted in
//! the same instant — lands where the track still stood and is refused where
//! it had gone. Closing that needs tombstones for every entity, which this
//! table does not keep. ⚠ Nor is there causal delivery across channels: an
//! edit that depends on another peer's — a knob past a device's list, turned
//! after that list was completed — is refused by a machine that hears it
//! before the edit it depends on.
//!
//! # ⚠ A peer is not trusted
//!
//! Everything on the wire is bounded before it is parsed and checked after —
//! [`MAX_MESSAGE_BYTES`], [`MAX_EDITS`], and the author check above. ▶ Three
//! refusals disconnects a peer, and that count is kept by the caller because the
//! caller is what owns the connection; what this module owes is that a refusal
//! is **distinguishable** and never a panic.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::id::{AuthorId, OpId};
use crate::kumite::{Battle, ClipSpans, Verdict as TurnVerdict};
use crate::op::{Operation, Target};
use crate::peer::{Binding, Claim, PeerId};
use crate::project::ApplyError;
use crate::takeover::{Grants, Mend, TrackLookup, Verdict as GrantVerdict};

/// ⛔ **The largest operation this will accept from a peer, or send to one.**
///
/// ⚠ **Sized for a real gesture with room to spare.** A marquee drag moving four
/// hundred notes is one operation with four hundred edits, and 256 KiB carries
/// that. ▶ It is bounded **before** `serde_json` sees the string, because the
/// parser is the thing being defended, not the thing doing the defending.
///
/// ⛔⛔ **IT MUST EQUAL `wavelyne_link::relay::MAX_BODY_BYTES`.** ⚠ They disagreed
/// once — 256 KiB here against 64 KiB there — and the gap was a *silent*
/// divergence: an operation between the two was published, queued, carried
/// across two IPC hops, and only then refused by `Envelope::write`. The edit
/// stood on this machine, reached nobody, and nothing anywhere said so.
///
/// ⚠ **The number is written down twice on purpose and cannot be shared.**
/// `wavelyne-project` must not depend on `wavelyne-link` — that crate carries an MP3
/// encoder and an Opus codec, and the application links this one — so this is
/// the same mirrored-constant arrangement `src-tauri/src/room.rs` uses for the
/// frame kinds, and the relay's own header says so from its side.
pub const MAX_MESSAGE_BYTES: usize = 256 * 1024;

/// ⛔ **The most edits one operation may carry.**
///
/// ⚠ **A second, independent bound**, for the same reason `code.rs` has two: the
/// byte length is a number a hostile peer chooses how to spend, and a quarter of
/// a megabyte of compact edits inside the size limit is still thousands of
/// changes applied to a project in a single gesture.
///
/// ⛔⛔ **AND IT IS DELIBERATELY LOW ENOUGH TO ACTUALLY FIRE.** ⚠ The first draft
/// said 4 096, and `an_operation_with_too_many_edits_is_refused` failed on its
/// first run — not because the check was wrong, but because
/// [`MAX_MESSAGE_BYTES`] is reached first at that count. A bound that cannot be
/// reached is a gate that can never go red, which this project has been bitten
/// by before. ▶ A thousand edits is still more than twice the largest real
/// gesture (a marquee drag over four hundred notes) and is comfortably inside
/// the byte budget, so both bounds are live.
pub const MAX_EDITS: usize = 1_024;

/// ⛔⛔ **HOW FAR AHEAD OF THIS MACHINE'S CLOCK A PEER'S STAMP MAY BE.**
///
/// ⛔⛔ **WITHOUT IT ONE OPERATION POISONS THE ROOM PERMANENTLY, AND THE POISON
/// IS SAVED TO DISK** — found by the Phase 9 security review.
///
/// ⚠ `Lamport::observe` is a `max`, and the clock advances for **every**
/// well-formed arrival including a superseded one. So a single operation
/// stamped `u64::MAX` pins the clock at the ceiling: `tick` saturates from then
/// on, every stamp this machine mints is `(u64::MAX, author)`, and
/// last-writer-wins collapses into *"the highest author id always wins"* — one
/// peer silently and permanently beats every honest edit, with no error
/// anywhere. ▶ And `clock` is a serialised field of `OperationLog`, which is a
/// serialised field of `Project`, so the poisoned value is written into the
/// `.wavelyne` and survives every future session.
///
/// ⚠ **`saturating_add` was already right** — it stops the wrap that would
/// reorder the whole log. What it cannot do is notice that the number came from
/// a stranger, which is what this bound is for.
///
/// ▶ **A million.** A peer legitimately runs ahead by the operations they have
/// made since this machine last heard from them; a knob drag coalesces, and even
/// uncoalesced nothing reaches six figures in a session. A leap larger than this
/// is not a busy collaborator.
pub const MAX_LAMPORT_LEAP: u64 = 1 << 20;

/// ⛔⛔ **THE MOST FIELDS ONE ENTITY'S TABLE REMEMBERS** — S1, review of
/// 2026-09-25 (item 8).
///
/// ▶ An older whole-entity write is rebased onto every field a newer write has
/// decided, and finding those means walking the entity's children. ⚠ Unbounded,
/// a peer filled one pattern's list with a million note ids and then made every
/// whole-pattern write walk them all under the session lock — the audio thread
/// starved and the window froze. ▶ Sixty-five thousand is a dense pattern
/// edited for hours; past it, the oldest-decided fields are no longer rebased
/// onto (see [`Sync::wrote`]).
pub const MAX_WITHIN: usize = 1 << 16;

/// ⛔⛔ **THE MOST FIELDS ONE ADMISSION MAY RECONCILE** — F1, final review of
/// 2026-09-25 (B #8).
///
/// ▶ [`MAX_WITHIN`] bounds one entity; an operation names up to [`MAX_EDITS`]
/// of them, so the rebase was bounded only by their product. ⚠ Four entities'
/// worth: an honest operation rebases one whole write, or a few, and the
/// fields a newer write decided inside each are a handful — only a pattern
/// or a track edited for hours comes near one entity's worth.
pub const MAX_REBASE_WALK: usize = 4 * MAX_WITHIN;

/// ⚠ **The most bytes of operations held for ONE channel waiting to be bound**
/// — F1, final review of 2026-09-25 (B #4). See `Sync::parked`.
///
/// ⛔ **Per channel, not across them** — final review of F1, the same day. ▶ A
/// budget shared by every waiting channel let any one of them — a stranger
/// claiming somebody still present costs no strike — fill it, and an honest
/// rejoin's edits were then dropped in silence. ⚠ Waiting channels are capped
/// by `peer::MAX_WAITING`, so the whole table stays bounded.
const MAX_PARKED_BYTES: usize = 4 * MAX_MESSAGE_BYTES;

/// ⛔⛔ **THE TOTAL ORDER TWO PEERS AGREE ON WITHOUT TALKING.**
///
/// ⚠ **Private, and it has to be**: `crate::kata::Stamp` is a live, unrelated
/// public type, and two `Stamp`s exported from one crate is the shape that
/// produced two constants called `MAX_BLOCK_NOTES`.
///
/// ⚠ **Lamport first, then the author id.** The clock alone is a *partial*
/// order: two peers that have seen the same history mint the same next value,
/// so a fader moved by both at once produces two operations stamped 7. ▶ Without
/// the tie-break each machine would keep whichever it happened to apply second
/// and the two would diverge — a divergence with no error anywhere, which is the
/// worst kind. The author id is random, agreed, and never equal for two peers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Stamp {
    /// The Lamport value. ⛔ Compared first.
    lamport: u64,
    /// ⚠ The tie-break, and only ever the tie-break.
    author: AuthorId,
}

impl Stamp {
    /// The stamp an operation carries.
    const fn of(operation: &Operation) -> Self {
        Self {
            lamport: operation.lamport,
            author: operation.author,
        }
    }
}

/// ⛔ **The fields inside one entity that have been written** — CRPA8, bounded
/// by S1 (review of 2026-09-25, item 8).
///
/// ▶ `newest` is the newest stamp among them, so an incoming whole-entity write
/// newer than every one of them — the ordinary case — walks nothing at all.
#[derive(Debug, Default)]
struct Within {
    /// ⚠ At most [`MAX_WITHIN`] — see there for what happens past it.
    children: HashSet<Target>,
    /// The newest stamp any of them was written at.
    newest: Option<Stamp>,
}

impl Within {
    /// How many fields are held.
    #[cfg(test)]
    fn len(&self) -> usize {
        self.children.len()
    }
}

/// How many entities a target sits inside — the rebase patches shallowest
/// first. See `Target::parent`.
fn depth(target: &Target) -> usize {
    std::iter::successors(target.parent(), Target::parent).count()
}

/// ⛔ **Why an inbound operation was refused.**
///
/// ⚠ Every variant is a *peer* being wrong rather than this machine, so each is
/// a strike — see this module's note. ▶ They are separate variants because a
/// message that is 300 KiB and one that claims to be from you need different
/// things said about them, and because `three malformed messages disconnects
/// them` cannot be counted against something that is not distinguishable.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SyncError {
    /// ⛔ Longer than [`MAX_MESSAGE_BYTES`], refused before it is parsed.
    #[error("that operation is {got} bytes and the most one carries is {limit}")]
    TooLarge {
        /// What arrived.
        got: usize,
        /// What is allowed.
        limit: usize,
    },
    /// ⚠ It is not the JSON an operation serialises to.
    #[error("that is not an operation")]
    Malformed,
    /// ⛔ More than [`MAX_EDITS`] in one gesture, as it ARRIVED.
    ///
    /// ⚠ Never asked again of what this machine's mend made of it — R5A-2:
    /// that depends on what this machine holds, and refusing it split the
    /// room by arrival order. See `Sync::admit`.
    #[error("that operation carries {got} edits and the most one carries is {limit}")]
    TooManyEdits {
        /// What arrived.
        got: usize,
        /// What is allowed.
        limit: usize,
    },
    /// ⛔⛔ **A peer claiming to be this machine.**
    ///
    /// ⚠ Accepting one would put somebody else's edit on this producer's undo
    /// stack, so `Ctrl+Z` would take back a change they never made — the exact
    /// promise TASK-106 exists to keep.
    #[error("an operation cannot arrive claiming to be from this machine")]
    Impersonation,
    /// ⛔⛔ **A CHANNEL CLAIMING TO BE SOMEBODY IT ALREADY SAID IT WAS NOT.**
    ///
    /// ▶ TASK-112A. `Impersonation` above refuses only a peer claiming to be
    /// *this machine*; it never stopped one stamping a **third party's**
    /// `AuthorId` on an operation. ⚠ Without this, a Takeover grant, a Kumite
    /// turn and a Split Sheet credit are all forgeable in one line, because the
    /// only thing they can be keyed on is a JSON field the sender chose.
    ///
    /// ▶ The channel a message arrived on is the only identity a room has — see
    /// `crate::peer` for what first-writer-wins does and does not buy.
    #[error("that channel already belongs to somebody else")]
    WrongAuthor,
    /// ⛔⛔ **THIS TRACK IS HELD BY SOMEBODY ELSE** — TASK-112, § F-02.
    ///
    /// ⚠ *"While held, they are the only writer for that scope"* — **including
    /// the owner, who sees their own edits refused.**
    #[error("that track is handed over and somebody else is holding it")]
    OutsideYourScope,
    /// ⛔⛔ **AN EDIT THAT CANNOT BE PLACED ON A TRACK, WHILE A GRANT IS LIVE.**
    ///
    /// ▶ A `MidiSource` is shared across placements, so a note edit inside a
    /// track grant could reach a track nobody granted. ⚠ § F-02: *"never let a
    /// grant span more than its scope."* Refused, and named, rather than
    /// silently allowed — owner's decision, 2026-09-09.
    #[error("that edit could be on a handed-over track and there is no way to tell")]
    Unscopable,
    /// ⛔⛔ **THE BARS BELONG TO SOMEBODY ELSE'S TURN** — TASK-114, § F-01.
    ///
    /// ⚠ Not a strike-worthy forgery and not a bug: a peer whose clock says the
    /// buzzer has not gone yet will send this, and the answer is that the write
    /// is refused, not that they are hostile. ▶ The countdown is display; the
    /// window is the rule.
    #[error("those bars are not this turn's")]
    NotYourBars,
    /// ⛔ **A clip edit whose window cannot be decided.**
    ///
    /// ⚠ Named rather than silently allowed, for the reason
    /// [`Self::Unscopable`] is: a permission that fails open is not one.
    #[error("that clip cannot be placed in a turn")]
    Unplaceable,
    /// ⚠ An operation with nothing in it. ⛔ Not harmless: it would take a slot
    /// on an undo stack and undo nothing, which reads as a broken `Ctrl+Z`.
    #[error("that operation changes nothing")]
    Empty,
    /// ⛔⛔ **THE SENDER'S OWN CLOCK WENT BACKWARDS.**
    ///
    /// ⚠ Impossible for an honest peer — a Lamport clock strictly increases for
    /// one node, and the channel is ordered. ▶ Reusing a stamp is how a revoked
    /// holder kept writing a track they no longer held.
    #[error("that operation reuses stamp {stamp}; this channel has already spent {spent}")]
    StampReused {
        /// What the operation claimed.
        stamp: u64,
        /// The highest this channel has already used.
        spent: u64,
    },
    /// ⛔⛔ **A stamp impossibly far ahead of this machine's clock.** See
    /// [`MAX_LAMPORT_LEAP`] for what accepting one does, and for how long.
    #[error("that operation is stamped {stamp}, and this room has only reached {clock}")]
    FromTheFuture {
        /// What the operation claimed.
        stamp: u64,
        /// Where this machine's clock actually is.
        clock: u64,
    },
    /// ⛔⛔ **AN OPERATION ID THIS MACHINE ALREADY HOLDS UNDER SOMEBODY ELSE** —
    /// S1, review of 2026-09-25 (item 2).
    ///
    /// ▶ `Operation.id` is a field the sender chose. ⚠ An id copied off this
    /// producer's broadcast and put on a peer's own edit made `History` treat
    /// that edit as this producer's: `Ctrl+Z` here reverted the PEER's change,
    /// and the producer's own could no longer be undone — across a reopen too,
    /// because the log kept it. ⛔ An id is a UUID its author minted; no honest
    /// build ever sends somebody else's.
    #[error("that operation carries an id that belongs to somebody else's operation")]
    IdTaken,
    /// ⚠ **This machine's project cannot take it** — S1, review of 2026-09-25
    /// (items 1 and 8).
    ///
    /// ▶ Asked BEFORE the operation is recorded as written: an operation the
    /// project refused used to win last-writer-wins on every target it named
    /// anyway, so a hostile write stamped far ahead silently beat every honest
    /// edit to those targets, on this machine only, at no cost. ✅ Not a
    /// strike: a peer whose project differs for a moment — a removal still in
    /// flight — sends these in good faith.
    #[error("this project cannot take that operation: {0}")]
    Refused(ApplyError),
    /// ⚠ **An author another channel still holds, claimed by a channel that
    /// has not said who it is yet** — S1, review of 2026-09-25 (item 13).
    ///
    /// ▶ The shape of a producer rejoining on a new link before this machine
    /// has noticed the old one die. It used to be `WrongAuthor` — a strike —
    /// and the new channel stayed unbound. ⛔ Refused all the same (a second
    /// channel never takes an author the first still holds), but remembered:
    /// the moment the old channel is released this one is bound — see
    /// `Binding::forget`. ✅ Not a strike.
    #[error("that producer is still connected on another link")]
    AuthorElsewhere,
    /// ⛔⛔ **ONE OPERATION WRITING ONE PLACE TWICE** — F1, final review of
    /// 2026-09-25 (B #8).
    ///
    /// ▶ The rebase below walks, for every whole-entity edit, the fields a newer
    /// write has decided inside it — bounded per entity, not per operation. ⚠
    /// A thousand copies of one whole-pattern write made one message walk the
    /// same sixty-five thousand fields a thousand times, under the session lock.
    /// ⛔ Refused before the walk; `Sync::publish` refuses to send one, so no
    /// honest build does.
    #[error("that operation writes the same place twice")]
    DuplicateTarget,
    /// ⛔ **More reconciling than any honest operation needs** — F1, final
    /// review of 2026-09-25 (B #8). See [`MAX_REBASE_WALK`].
    #[error("that operation would reconcile {walked} fields, and the most one may is {limit}")]
    TooMuchToReconcile {
        /// How many fields it had reached.
        walked: usize,
        /// What is allowed.
        limit: usize,
    },
    /// ⛔⛔ **A REMOVAL OF A SAMPLE A DEVICE HERE PLAYS, AND THAT DEVICE WRITTEN
    /// AGAIN AFTER IT** — R6A-1, the M3 closeout's sixth review round (387.2,
    /// 2026-10-31).
    ///
    /// ▶ The one refusal only the mend's walk of the project can find
    /// (`takeover::Mend::LeftForALaterWrite`): mended, the device would be
    /// written twice in one operation. As a plain refusal it was free to send
    /// again, each time at the cost of that walk. ⛔ No gesture of this build
    /// sends the shape — an assignment's undo writes the slots back BEFORE the
    /// sample goes, and `delete_take` removes no slot — so it is a strike.
    #[error("that operation removes a sample a device plays, then writes that device again")]
    RewritesWhatItEmpties,
}

/// What [`Sync::admit`] decided.
///
/// ⚠ **`PartialEq` and not `Eq`**, because `Operation` carries `f64` values
/// — a fader position is a real number and `NaN` is not equal to itself.
#[derive(Clone, Debug, PartialEq)]
pub enum Verdict {
    /// ⛔ Apply it, then record it in the log.
    Apply(Box<Operation>),
    /// ⚠ **Older than what already stands at one of its targets.** Dropped, and
    /// this is normal traffic rather than a fault — see the module's table.
    ///
    /// ⛔⛔ **THE OPERATION COMES BACK ANYWAY, AND BOTH ARMS CARRY ONE.** ⚠ The
    /// first version returned only the dropped stamp and a comment saying the
    /// caller *"MUST"* observe it — an obligation in prose, which nothing fails
    /// for forgetting. ▶ With the operation in both arms the caller advances the
    /// clock **above** the match, once, for every well-formed message, and there
    /// is no arm left to forget. This project's own rule: make the type system
    /// the gate.
    Superseded(Box<Operation>),
}

impl Verdict {
    /// ⛔ **The operation, whichever arm this is.**
    ///
    /// ⚠ **This is what makes the clock advance structural.** A caller writes
    /// `project.observe(verdict.operation().lamport)` once, above the match, and
    /// cannot reach an arm that skipped it.
    #[must_use]
    pub fn operation(&self) -> &Operation {
        match self {
            Self::Apply(operation) | Self::Superseded(operation) => operation,
        }
    }
}

/// ⛔⛔ **WHAT THIS MACHINE HAS SEEN, PER TARGET.**
///
/// ⚠ **A table of stamps, not a copy of the project.** The question it answers
/// is only *"has something newer already written here?"*, and holding values
/// would make it a second model that could disagree with the first.
#[derive(Debug, Default)]
pub struct Sync {
    /// The last stamp applied at each target.
    written: HashMap<Target, Stamp>,
    /// ⛔⛔ **FOR EACH WHOLE ENTITY, THE TARGETS INSIDE IT THAT HAVE BEEN
    /// WRITTEN** — CRPA8, RC review of 2026-09-24.
    ///
    /// ▶ `written` alone keyed last-writer-wins on the exact target, so a
    /// whole-track write and a fader move on that track never met, and each
    /// machine kept whichever it applied last. ⚠ This is what lets an incoming
    /// whole-entity write find the fields a newer write has already decided —
    /// see [`Sync::admit`] for the rule. ▶ Filled by [`Sync::wrote`] from
    /// `Target::parent`, so it holds exactly the targets `written` does, once
    /// per ancestor — and at most [`MAX_WITHIN`] per entity (S1, item 8).
    within: HashMap<Target, Within>,
    /// ⛔⛔ **WHOSE EACH OPERATION ID IS** — S1, review of 2026-09-25 (item 2).
    ///
    /// ▶ Learned from every operation this table records — this machine's own,
    /// every one admitted, and the whole log when a room opens — so a peer
    /// cannot put their edit under an id this log already holds for somebody
    /// else. See [`SyncError::IdTaken`].
    owners: HashMap<OpId, AuthorId>,
    /// ⛔⛔ **WHICH AUTHOR EACH CHANNEL BELONGS TO** — TASK-112A.
    ///
    /// ⚠ **Here rather than in `Session`** because it is learned from the
    /// traffic this type already reads, and a copy kept beside it would be a
    /// second opinion about identity that could disagree with the one enforcing
    /// it. ▶ `Sync::new()` on every room change takes it with them, which is
    /// correct: peer ids are per session.
    binding: Binding,
    /// ⛔⛔ **THE HIGHEST STAMP EACH CHANNEL HAS SPENT** — the cleanup pass.
    ///
    /// ▶ **A Lamport stamp is a number the sender chose**, and every permission
    /// in this crate is decided against it: `Grant::live_at` asks *"is this at or
    /// below the revoke?"*, and `Battle` windows are read at it. ⚠ So a revoked
    /// holder simply kept stamping every operation at `revoked_at` and went on
    /// writing the track for ever — and could **binary-search** the revoke stamp
    /// with unlimited probes, because a scope refusal is deliberately not a
    /// strike.
    ///
    /// ⛔ **A Lamport clock never goes backwards for one node.** A peer's own
    /// stamps strictly increase, and `Kind::Op` arrives on an ordered data
    /// channel — so this costs an honest peer nothing and closes the whole
    /// choose-your-own-stamp class at once, rather than one permission at a time.
    ///
    /// ⚠ Keyed by channel, not by author: peer ids are per session, so a
    /// reconnect starts clean.
    spent: BTreeMap<PeerId, u64>,
    /// ⛔⛔ **WHEN EACH ENTITY LAST CAME OR WENT** — F1, final review of
    /// 2026-09-25 (B #1). See [`is_identity`] and [`Sync::admit`].
    ///
    /// ▶ The stamp of the newest edit that ADDED or REMOVED a track, clip,
    /// source or pattern — not of one that only changed it. ⚠ A removal used to
    /// be covered by any newer whole write of what it removed: a recolour
    /// (a whole-clip write) dropped the clip's removal out of a track's removal
    /// wherever it arrived first, so the track was refused as not empty there
    /// and removed everywhere else.
    existence: HashMap<Target, Stamp>,
    /// ⛔⛔ **WHAT A CHANNEL WAITING TO BE BOUND SENT MEANWHILE** — F1, final
    /// review of 2026-09-25 (B #4). ▶ A rejoining producer's edits were refused
    /// until their old link was released, and never seen again: this machine
    /// kept a project the rest of the room did not. ⚠ Held, oldest first, and
    /// replayed when the channel is bound (`Sync::forget`); dropped with it
    /// when it is not. Bounded by [`MAX_PARKED_BYTES`] per channel.
    parked: BTreeMap<PeerId, Vec<String>>,
}

/// ⛔⛔ **AN ENTITY WITH AN IDENTITY OF ITS OWN** — F1, final review of
/// 2026-09-25 (B #1).
///
/// ▶ A track, a clip, a source or a pattern is minted with a new id, removed
/// whole, and comes back only through an undo or a redo. ⚠ Not a keyed slot —
/// an automation lane, a drum lane, a device's list, the battle — which a later
/// write may simply fill again: for those a removal stays last-writer-wins.
const fn is_identity(target: &Target) -> bool {
    matches!(
        target,
        Target::Track { .. }
            | Target::Clip { .. }
            | Target::MidiSource { .. }
            | Target::AudioSource { .. }
            | Target::Pattern { .. }
            // ⛔ TASK-437S: an arrangement is minted, deleted whole, and comes
            // back only through an undo — a parking switch rewrites it, which
            // must never cover a peer's delete of it.
            | Target::Arrangement { .. }
    )
}

/// ⚠ Whether an edit adds or removes what it names, rather than changing it.
fn comes_or_goes(edit: &crate::op::Edit) -> bool {
    edit.before.is_absent() != edit.after.is_absent()
}

/// ⛔ Whether two edits of one operation name the same place — F1 (B #8). See
/// [`SyncError::DuplicateTarget`].
///
/// ⚠ **Public so a gesture can be refused before it is committed** — final
/// review of F1, 2026-09-25: [`Sync::publish`] refuses to send such an
/// operation, so one committed in a room would apply here and reach nobody.
#[must_use]
pub fn writes_a_place_twice(edits: &[crate::op::Edit]) -> bool {
    let mut seen = HashSet::with_capacity(edits.len());
    !edits.iter().all(|edit| seen.insert(edit.target))
}

/// ⛔⛔ **EVERYTHING THE VALIDATOR NEEDS BESIDES THE OPERATION ITSELF.**
///
/// ▶ **One value, shaped once, deliberately.** `Sync::admit` has exactly one
/// production caller, so adding a parameter is a compile error at one site — but
/// TASK-114's turn table is coming to the same check, and changing this
/// function's signature twice would mean threading a second parameter through
/// the whole seam a second time. ⚠ A field added to this struct is a one-file
/// change; a parameter added to `admit` is not.
pub struct Permissions<'a> {
    /// ⛔ What this machine has handed to whom — TASK-112.
    pub grants: &'a Grants,
    /// ⚠ How a clip is resolved to its track. See `takeover::TrackLookup`.
    pub tracks: &'a dyn TrackLookup,
    /// ⛔ Whose bars are whose — TASK-114. ⚠ `Battle::default()` is *no battle*,
    /// so a room that has never opened one is unaffected.
    pub battle: &'a Battle,
    /// ⚠ Where a clip sits, for the windows an edit touches that its own bytes
    /// do not carry. See `kumite::ClipSpans`.
    pub clips: &'a dyn ClipSpans,
}

impl SyncError {
    /// ⛔⛔ **IS THIS THE PEER'S FAULT, OR JUST A NO?**
    ///
    /// ▶ **Three strikes disconnects a peer**, and until this existed *every*
    /// `SyncError` was a strike. ⚠ That is right for a forgery and wrong for a
    /// permission: a peer whose countdown says the buzzer has not gone yet will
    /// send a write outside their bars — the clock is deliberately **not**
    /// synchronised, so that is the expected case, not misbehaviour — and they
    /// were disconnected on the third one.
    ///
    /// ⛔ **This is the same defect one layer up, wearing a different coat.**
    /// `main.rs` and `seam.ts` both carry long comments about having stopped
    /// treating `ApplyError` as a strike, for exactly this reason: *"the peer was
    /// dropped on their third edit, silently, and the roster just lost a
    /// member."* ▶ Five permission outcomes were then added on the strike side of
    /// that very split.
    ///
    /// ⚠ **Exhaustive on purpose, with no `_` arm.** A sixth refusal added later
    /// does not compile until somebody has decided which of these two things it
    /// is — which is the only way this stays right.
    #[must_use]
    pub const fn is_hostile(&self) -> bool {
        match self {
            // ⛔ Malformed, oversized, or claiming to be somebody else. ▶ None of
            // these is reachable by a peer running this build in good faith.
            Self::TooLarge { .. }
            | Self::Malformed
            | Self::TooManyEdits { .. }
            | Self::Impersonation
            | Self::WrongAuthor
            | Self::Empty
            | Self::StampReused { .. }
            | Self::FromTheFuture { .. }
            | Self::IdTaken
            // ⛔ F1 (B #8): `publish` never sends the first, and no honest
            // operation comes near the second.
            | Self::DuplicateTarget
            | Self::TooMuchToReconcile { .. }
            // ⛔ R6A-1: no gesture of this build sends it.
            | Self::RewritesWhatItEmpties => true,

            // ✅ **A NO, NOT A FORGERY.** ▶ The write is refused and the peer
            // stays. Every one of these is reachable by an honest peer: a grant
            // revoked a moment ago, a turn boundary crossed by the length of a
            // network hop, a note edit inside a source that cannot be placed.
            Self::OutsideYourScope
            | Self::Unscopable
            | Self::NotYourBars
            | Self::Unplaceable
            // ⚠ S1: this machine's own project saying no, and a rejoin racing
            // its own departure — both reachable in good faith.
            | Self::Refused(_)
            | Self::AuthorElsewhere => false,
        }
    }
}

impl Sync {
    /// A fresh table.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// ⛔ **Records that this machine wrote to an operation's targets.**
    ///
    /// ⚠ **Called for LOCAL operations too, and it has to be.** A table that
    /// only knew about inbound operations would let a peer's stale edit
    /// overwrite something this producer had just done — the local write would
    /// not be in the table to supersede it.
    ///
    /// ⛔ **Only an operation that LANDED belongs here** — S1, item 1. `admit`
    /// records one only after the project has said it can take it.
    ///
    /// ⛔⛔ **AND NOT THE EDITS A MEND ADDED** — R5A-3, the M3 closeout's
    /// fifth review round (387.2, 2026-10-31). ▶ The mend's write emptying a
    /// pad was recorded at the stamp of the removal it followed from — on the
    /// machines where a pad played the sample when the removal arrived, and
    /// nowhere else — so a newer assignment to that pad was dropped there and
    /// kept everywhere else. ⚠ What decides last-writer-wins is what the
    /// sender wrote ([`Operation::mended`] names the rest); and the same here
    /// for a log relearned by [`Self::rebuilt`], or a newcomer's table would
    /// disagree with the room's.
    pub fn wrote(&mut self, operation: &Operation) {
        let stamp = Stamp::of(operation);
        // ⛔ S1, item 2: the first author an id is seen with is its owner.
        self.owners.entry(operation.id).or_insert(operation.author);
        for (at, edit) in operation.edits.iter().enumerate() {
            if u32::try_from(at).is_ok_and(|at| operation.mended.binary_search(&at).is_ok()) {
                continue;
            }
            let slot = self.written.entry(edit.target).or_insert(stamp);
            if *slot < stamp {
                *slot = stamp;
            }
            // ⛔ F1 (B #1): and when it came or went, for an entity that can.
            if is_identity(&edit.target) && comes_or_goes(edit) {
                let slot = self.existence.entry(edit.target).or_insert(stamp);
                if *slot < stamp {
                    *slot = stamp;
                }
            }
            // ⛔ CRPA8: and every entity it sits inside learns it was written.
            let mut above = edit.target.parent();
            while let Some(parent) = above {
                let inside = self.within.entry(parent).or_default();
                if inside.newest.is_none_or(|newest| newest < stamp) {
                    inside.newest = Some(stamp);
                }
                // ⛔⛔ S1, item 8: BOUNDED. ⚠ Past the bound a newly written
                // field is not remembered here, so an OLDER whole write of this
                // entity arriving later is not rebased onto it — the one cost,
                // and only in an entity with sixty-five thousand written fields.
                if inside.children.len() < MAX_WITHIN {
                    inside.children.insert(edit.target);
                }
                above = parent.parent();
            }
        }
    }

    /// ⛔⛔ **THE SAME TABLE, REBUILT FROM A LOG** — S1, review of 2026-09-25
    /// (item 11).
    ///
    /// ▶ Opening a file or adopting a snapshot inside a room replaced this
    /// table with an EMPTY one: a peer's edit stamped below something the new
    /// log already held overwrote it on this machine only, and every channel's
    /// spent stamps were forgotten, so each could be replayed. ⚠ Every stamp
    /// is relearned from `log`; who each channel is, and what each has spent,
    /// stay — the room has not changed, only the song.
    ///
    /// ⚠ Spent stamps are NOT raised from `log`: a peer whose own copy is older
    /// than the file this machine opened would be struck for stamps it never
    /// sent. Last-writer-wins already refuses anything older than the log.
    ///
    /// ⚠ **KNOWN LIMIT — F1, final review of 2026-09-25.** A drag is ONE entry
    /// in the log, carrying its newest frame's stamp, so relearned from it every
    /// edit of the drag is stamped there — a knob's completed list included,
    /// which the live table stamped once, at the first frame (see
    /// `crate::project::Committed`). ▶ It matters only for a peer's edit to
    /// another control of that device, stamped between the drag's first and
    /// last frame and arriving after this rebuild: here it is covered, on a
    /// machine that did not rebuild it lands. A log keeps one stamp per
    /// operation; closing it would need one per edit.
    #[must_use]
    pub fn rebuilt(&self, log: &[Operation]) -> Self {
        let mut fresh = Self {
            binding: self.binding.clone(),
            spent: self.spent.clone(),
            // ⚠ F1 (B #4): the room has not changed, so neither has what a
            // waiting channel sent.
            parked: self.parked.clone(),
            ..Self::default()
        };
        for operation in log {
            fresh.wrote(operation);
        }
        fresh
    }

    /// ⛔ **Whether an entity this target sits inside has been REMOVED** — S1,
    /// item 1.
    ///
    /// ▶ Recorded as written here and absent now: a removal this machine has
    /// applied. ⚠ A field write into it — a fader on a track somebody deleted,
    /// a note in a pattern somebody deleted — cannot land here and has already
    /// been swept away wherever the removal arrived second, so it is dropped
    /// like a superseded edit: a removal wins over a write to what it removed,
    /// on every machine alike. ⚠ Never-written-and-absent is NOT this — that is
    /// a target this machine has never seen, which the project refuses.
    ///
    /// ⛔ R5A-4, the M3 closeout's fifth review round (387.2, 2026-10-31):
    /// **asked with `TrackLookup::holds`, which copies nothing.** It asked
    /// `current`, so every note edit copied its whole part and every knob
    /// edit its whole track — plugin blobs and all — once per edit.
    fn removed_around(&self, target: Target, here: &dyn TrackLookup) -> bool {
        std::iter::successors(target.parent(), Target::parent)
            .any(|entity| self.written.contains_key(&entity) && here.holds(&entity) == Some(false))
    }

    /// ⛔ **Whether a write newer than `stamp` already covers this target** —
    /// the target itself, or any entity it sits inside. CRPA8.
    fn covered(&self, target: Target, stamp: Stamp) -> bool {
        std::iter::successors(Some(target), Target::parent)
            .any(|at| self.written.get(&at).is_some_and(|seen| *seen > stamp))
    }

    /// ⛔⛔ **WHETHER ONE EDIT LANDS HERE** — per edit (S1, item 1), with F1's
    /// rule for an entity that comes and goes (final review of 2026-09-25,
    /// B #1).
    ///
    /// ▶ For a track, a clip, a source or a pattern, whether it EXISTS is
    /// decided by the newest edit that added or removed it — a removal, an
    /// add, or an undo or redo bringing it back — and never by a write that
    /// only changed it. ⚠ So a removal lands unless something newer brought it
    /// back or took it away; a change to one that has been removed here is
    /// dropped, like a field write inside it (`removed_around`); and a change
    /// to one that stands is last-writer-wins as ever. ⛔ The removal-wins rule
    /// the header states for a field, made true for the entity itself.
    ///
    /// ▶ Found by the final review: a track's removal carries its clips'
    /// removals, and a recolour — a whole-clip write — newer than it covered
    /// the clip's, wherever it arrived first. The track was then refused as not
    /// empty there, and the recolour refused (no track) everywhere else.
    fn lands(&self, edit: &crate::op::Edit, stamp: Stamp, here: &dyn TrackLookup) -> bool {
        if !is_identity(&edit.target) {
            return !self.covered(edit.target, stamp) && !self.removed_around(edit.target, here);
        }
        if comes_or_goes(edit) {
            let decided_later = self
                .existence
                .get(&edit.target)
                .is_some_and(|decided| *decided > stamp);
            // ⚠ A removal is never covered by a newer change. An add is only
            // where the entity is HERE — a change that reached here first
            // already made it.
            //
            // ⛔⛔ **And not where it is gone** — final review of F1,
            // 2026-09-25. ▶ Ana removes a clip and undoes it; Ben, who saw
            // neither, recolours it at a newer stamp. Where the recolour arrived
            // first, the removal landed, and the undo's re-add was covered by
            // the recolour and dropped: the clip was gone there and present
            // everywhere else. Existence is decided by the newest add or
            // removal, and here that is the undo. ⚠ A lookup that knows no
            // project answers `None`, which keeps the old rule.
            //
            // ⚠ **KNOWN LIMIT.** The recolour itself is lost where the removal
            // came between it and the undo — the removal took the clip's value
            // with it, and nothing keeps a removed entity's newer fields. The
            // clip exists on every machine; its colour can differ.
            // ⛔ R5A-4: `holds`, never `current` — see `removed_around`.
            let present_here = here.holds(&edit.target) != Some(false);
            return !decided_later
                && (edit.after.is_absent() || !(present_here && self.covered(edit.target, stamp)));
        }
        let removed_here =
            self.existence.contains_key(&edit.target) && here.holds(&edit.target) == Some(false);
        !removed_here && !self.covered(edit.target, stamp)
    }

    /// ⛔ **The highest stamp a channel has spent** — F1, final review of
    /// 2026-09-25 (B #9). ▶ What `Session::admit` observes for an operation
    /// this project refused: refused or not, it proves how far the room's
    /// clock has got, and a local stamp minted below it is one a peer has
    /// already used.
    #[must_use]
    pub fn spent(&self, from: &PeerId) -> Option<u64> {
        self.spent.get(from).copied()
    }

    /// ⛔⛔ **WHICH CHANNEL EACH AUTHOR SPEAKS ON** — TASK-115.
    ///
    /// ▶ **The mapping the Split Sheet needed and could not have.** The log is
    /// keyed by `AuthorId`; the roster, the colours and the handles are keyed by
    /// `PeerId`, and until TASK-112A nothing in this product joined the two — so
    /// a sheet derived from the log could only ever have printed raw UUIDs.
    ///
    /// ⚠ **This is for a LABEL, never for a permission.** A handle is typed by
    /// the person it names and nothing can verify it; the roster says so on
    /// screen and the sheet inherits that caveat. ⛔ Every rule in this crate
    /// keys on the channel directly — see `takeover` — precisely so that no
    /// decision ever passes through a name.
    #[must_use]
    pub fn channels(&self) -> Vec<(AuthorId, PeerId)> {
        self.binding.channels()
    }

    /// ⛔⛔ **A PEER WHO HAS GONE TAKES THEIR IDENTITY WITH THEM** — TASK-112A.
    ///
    /// ⚠ **Peer ids are minted per session**, so keeping the row would let an id
    /// the sidecar later hands to somebody else inherit a stranger's `AuthorId`.
    ///
    /// ⚠ **It used to answer who they were and nothing read it.** ▶ That was
    /// written when a grant was keyed on an `AuthorId` and releasing one needed
    /// the lookup; grants are keyed on the channel now, so the answer had no
    /// consumer — and a return value nobody reads is a claim about a caller that
    /// does not exist.
    ///
    /// ⛔⛔ **AND ANSWERS WHO WAS BOUND IN THEIR PLACE, WITH WHAT THEY SENT
    /// WHILE WAITING** — F1, final review of 2026-09-25 (B #4). ▶ The caller
    /// admits those operations now, in order; a waiting channel NOT bound
    /// (see `Binding::forget`: only the one channel waiting is) loses its with
    /// its claim.
    pub fn forget(&mut self, peer: &PeerId) -> Option<(PeerId, Vec<String>)> {
        let bound = self.binding.forget(peer);
        // ⚠ And the clock they had spent. ▶ Peer ids are minted per session, so a
        // recycled id must not inherit a stranger's high-water mark and find
        // every one of its own stamps refused.
        self.spent.remove(peer);
        self.unpark(peer);
        // ⚠ A channel still waiting keeps what it sent; one that no longer is —
        // bound, or turned away with a contested claim — takes it out now.
        let done: Vec<PeerId> = self
            .parked
            .keys()
            .filter(|waiting| self.binding.waiting_as(waiting).is_none())
            .cloned()
            .collect();
        let mut replay = Vec::new();
        for waiting in done {
            let held = self.unpark(&waiting);
            if bound.as_ref() == Some(&waiting) {
                replay = held;
            }
        }
        bound.map(|next| (next, replay))
    }

    /// ⚠ Keeps an operation a waiting channel sent — F1 (B #4). Past
    /// [`MAX_PARKED_BYTES`] for that channel it is dropped: a stranger's input,
    /// and a rejoin is seconds long.
    fn park(&mut self, from: &PeerId, raw: &str) {
        let held = self.parked.entry(from.clone()).or_default();
        let bytes: usize = held.iter().map(String::len).sum();
        if bytes.saturating_add(raw.len()) > MAX_PARKED_BYTES {
            return;
        }
        held.push(raw.to_owned());
    }

    /// Takes out what a channel had parked.
    fn unpark(&mut self, peer: &PeerId) -> Vec<String> {
        self.parked.remove(peer).unwrap_or_default()
    }

    /// ⛔⛔ **A PEER SAYS WHICH AUTHOR THEY ARE, BEFORE THEY HAVE WRITTEN
    /// ANYTHING** — CRB5, RC review of 2026-09-24.
    ///
    /// ▶ A Kumite battle seats AUTHORS — it is project state every machine
    /// holds, and a channel id is only this machine's name for somebody — and
    /// the only way a channel's author was ever learned was its first operation.
    /// ⚠ So a host could not seat a producer who had joined and not yet edited,
    /// which is everybody at the moment a battle is started.
    ///
    /// ⛔ **Exactly the trust of a first operation, and no more.** The same
    /// [`Binding::check`] an operation's author goes through, so a channel may
    /// introduce itself once and never rename itself, and a second channel may
    /// never claim an author the first is already using. ▶ See `crate::peer` for
    /// what first-writer-wins does not stop — that limit is unchanged.
    ///
    /// ⚠ The caller must only hand this an introduction that arrived on the
    /// channel it names — `from` is trusted here for the reason it is trusted in
    /// [`Self::admit`], and the `author` relay kind is non-relayable so the
    /// sidecar refuses one that claims another sender.
    ///
    /// # Errors
    /// [`SyncError::Impersonation`] for this machine's own author,
    /// [`SyncError::Malformed`] for the nil author (template scaffolding, which
    /// is nobody), and [`SyncError::WrongAuthor`] when either half of the pair
    /// is already bound to somebody else. ⚠ All three are strikes.
    pub fn introduce(
        &mut self,
        from: &PeerId,
        author: AuthorId,
        me: AuthorId,
    ) -> Result<(), SyncError> {
        if author == me {
            return Err(SyncError::Impersonation);
        }
        if author == AuthorId::nil() {
            return Err(SyncError::Malformed);
        }
        if self.binding.check(from, author) == Claim::Contradicts {
            // ⛔⛔ S1, item 13: an UNBOUND channel claiming an author another
            // channel still holds is a rejoin racing its own departure. ⚠ Still
            // refused — a second channel never takes an author the first holds —
            // but remembered, and bound the moment the first is released.
            //
            // ⛔ F1, final review of 2026-09-25 (B #4), as revised by the
            // review of F1 the same day. ▶ A channel already waiting as this
            // author that claims it AGAIN changes nothing: since only a lone
            // waiter is ever bound (`peer::Binding::forget`), refreshing a claim
            // no longer wins anything — and the page re-greets on every link-up
            // (`relay.ts` `greetOne`), so striking it struck an honest rejoin.
            // ⛔ A waiting channel that claims a DIFFERENT author is struck: no
            // honest page changes who it is.
            if self.binding.author_of(from).is_none() {
                match self.binding.waiting_as(from) {
                    None => {
                        self.binding.wait(from, author);
                        return Err(SyncError::AuthorElsewhere);
                    }
                    Some(waiting) if waiting == author => {
                        return Err(SyncError::AuthorElsewhere);
                    }
                    Some(_) => {}
                }
            }
            return Err(SyncError::WrongAuthor);
        }
        Ok(())
    }

    /// ⛔⛔ **A RUN OF BYTES FROM A PEER BECOMES AN OPERATION, OR A REFUSAL.**
    ///
    /// `me` is this machine's author id. The log's clock is moved on by whatever
    /// arrives, which is what keeps the next local stamp above every peer's.
    ///
    /// # Errors
    /// [`SyncError`], one variant per reason. ⚠ Never a panic: this is the
    /// function a hostile peer reaches.
    pub fn admit(
        &mut self,
        raw: &str,
        from: &PeerId,
        me: AuthorId,
        clock: u64,
        permissions: Permissions<'_>,
    ) -> Result<Verdict, SyncError> {
        // ⛔ **Length first, before the parser is handed anything.**
        if raw.len() > MAX_MESSAGE_BYTES {
            return Err(SyncError::TooLarge {
                got: raw.len(),
                limit: MAX_MESSAGE_BYTES,
            });
        }
        let operation: Operation = serde_json::from_str(raw).map_err(|_| SyncError::Malformed)?;
        // ⛔⛔ **STRIPPED ON THE WAY IN, BEFORE ANYTHING ELSE READS IT** — SEC-R1,
        // RC review of 2026-09-24.
        //
        // ▶ `publish` strips on the way OUT, and that only binds a peer running
        // this build honestly. ⚠ This function handed the parsed operation back
        // untouched, so a modified client planted, in one message: an
        // `AudioSource.path` naming a file on THIS disk (the peak scan, playback
        // and the audio editor all opened it), `recorded: true` (this machine
        // then listed the file as one of its own takes and offered it onward),
        // `embedded` and `peaks_chunk` promising chunks no room carries, and a
        // hosted plugin's opaque `Device.state`, handed to the plugin on reload.
        //
        // ⛔ **Here, immediately after the parse** — before the permission
        // checks, before `wrote`, and so before the log, the journal, the
        // history and `apply` ever see a byte of it. `Operation::shared` is the
        // same transform the snapshot door uses, so the two cannot disagree
        // about what a stranger may hand this machine.
        let mut operation = operation.shared();
        // ⛔ R5A-3: which edits a mend added is this machine's word — a peer
        // naming its own would take them out of last-writer-wins here.
        operation.mended.clear();

        if operation.target_count() > MAX_EDITS {
            return Err(SyncError::TooManyEdits {
                got: operation.target_count(),
                limit: MAX_EDITS,
            });
        }
        // ⛔ F1 (B #8): one place, once — before anything walks it.
        if writes_a_place_twice(&operation.edits) {
            return Err(SyncError::DuplicateTarget);
        }
        // ⛔ **`Operation::is_empty`, not `edits.is_empty()`.** The crate's own
        // test is the one `Project::commit_as` uses, and it is stricter: it is
        // also true when every edit has `before == after`. ⚠ Without it a peer's
        // gesture of all-no-op edits took a slot on an undo stack and undid
        // nothing — which is exactly what `SyncError::Empty` exists to stop —
        // while the identical operation committed locally was discarded. Two
        // paths disagreeing about what "changes nothing" means.
        if operation.is_empty() {
            return Err(SyncError::Empty);
        }
        if operation.author == me {
            return Err(SyncError::Impersonation);
        }
        // ⛔ F1, final review of 2026-09-25 (B #14): nor as nobody. ▶ The nil
        // author is template scaffolding, in nobody's undo stack; `introduce`
        // already refused it and an operation did not. No build sends one live.
        if operation.author == AuthorId::nil() {
            return Err(SyncError::Malformed);
        }

        // ⛔⛔ **WHO ACTUALLY SENT THIS** — TASK-112A, and every permission below
        // is worthless without it.
        //
        // ▶ `operation.author` is a JSON field the sender chose. `from` is the
        // channel it physically arrived on, and `Kind::Op` is non-relayable, so
        // `Envelope::route` already guarantees the two describe the same hop.
        // ⚠ First-writer-wins: a channel may introduce itself once and may never
        // rename itself. See `crate::peer` for the exact bound.
        if self.binding.check(from, operation.author) == Claim::Contradicts {
            // ⚠ S1, item 13: the channel introduced itself as this author and
            // is waiting for the old link to go — a rejoin, not a forgery.
            if self.binding.waiting_as(from) == Some(operation.author) {
                // ⛔ F1 (B #4): and what it sends meanwhile is kept for when it
                // is bound, not thrown away — see [`Sync::forget`].
                self.park(from, raw);
                return Err(SyncError::AuthorElsewhere);
            }
            return Err(SyncError::WrongAuthor);
        }

        // ⛔⛔ **AN ID THIS MACHINE ALREADY HOLDS BELONGS TO ITS AUTHOR** — S1,
        // review of 2026-09-25 (item 2). ▶ See [`SyncError::IdTaken`]. ⚠ The
        // SAME author repeating an id is a drag going on (IPA2) and lands.
        if self
            .owners
            .get(&operation.id)
            .is_some_and(|owner| *owner != operation.author)
        {
            return Err(SyncError::IdTaken);
        }

        // ⛔⛔ **AND THE SENDER'S OWN CLOCK MAY NOT GO BACKWARDS.**
        //
        // ⚠ **Every permission below is decided against `operation.lamport`**,
        // which is a number the sender chose. ▶ Without this, a holder whose
        // grant was revoked at stamp N keeps stamping N and keeps writing — and
        // probes for N at no cost, because a scope refusal is not a strike.
        //
        // ⛔ **Hostile, not a permission refusal.** A peer's own Lamport clock
        // strictly increases by construction and the channel is ordered, so no
        // honest build can produce this.
        match self.spent.get(from) {
            Some(spent) if operation.lamport <= *spent => {
                return Err(SyncError::StampReused {
                    stamp: operation.lamport,
                    spent: *spent,
                });
            }
            _ => {}
        }

        // ⛔⛔ **THE SCOPE CHECK, HERE AND NOT LOWER DOWN** — TASK-112, § F-02.
        //
        // ⚠ **Before the clock block below**, for the reason that block's own
        // comment gives: the caller advances the clock from the verdict, so a
        // check that ran afterwards would have already done the damage it was
        // there to prevent. ⛔ F3-1: and asked again of whatever the mend below
        // adds — see `Self::permitted`.
        self.permitted(&operation, from, &permissions)?;
        // ⛔⛔ **A STAMP FROM THE FUTURE IS REFUSED BEFORE THE CLOCK SEES IT.**
        // ⚠ Before, because the caller advances the clock from the verdict — so
        // a check that ran afterwards would have already done the damage it was
        // there to prevent. See [`MAX_LAMPORT_LEAP`].
        if operation.lamport > clock.saturating_add(MAX_LAMPORT_LEAP) {
            return Err(SyncError::FromTheFuture {
                stamp: operation.lamport,
                clock,
            });
        }

        let stamp = Stamp::of(&operation);
        // ⛔⛔ **EACH EDIT IS DECIDED ON ITS OWN** — S1, review of 2026-09-25
        // (item 1).
        //
        // ▶ **This was "any target with a newer writer supersedes the whole
        // operation"**, justified as *"applying half of one would leave the
        // model in a state no gesture produced"*. ⚠ But the whole operation was
        // dropped only on the machines where the newer write had ALREADY
        // arrived: everywhere else it landed whole. A two-clip move lost its
        // second clip on one machine and kept it on another; a track removal
        // carrying a pattern edit survived as a track on one machine only. ⛔ So
        // the half-a-gesture state was produced anyway — on some machines, for
        // good. Per edit, every machine drops the SAME edits, whatever order
        // they arrive in.
        //
        // ⚠ **The dangling reference that rule feared cannot follow.** An edit
        // is dropped only when a newer write covers it, or when what it sits
        // inside has been removed (`removed_around`); what remains still has to
        // pass `Project::check_operation` as one gesture below, so an edit that
        // names something a dropped edit would have made is refused, not landed.
        //
        // ⛔⛔ **"A TARGET" INCLUDES EVERY ENTITY IT SITS INSIDE** — CRPA8, RC
        // review of 2026-09-24. ▶ Keyed on the exact target, a whole-track write
        // and a fader move on that track never met: two peers each kept
        // whichever they applied last, and the room diverged for good with no
        // error anywhere. The rule is now stated per LEAF value — every field
        // takes the newest write that covers it, a write to the field itself or
        // to any entity it sits inside, by `(lamport, author)`:
        //
        // - **A field write older than a later whole-entity write loses
        //   outright** — `covered` walks the target's ancestors.
        // - **A whole-entity write older than a later field write still lands,
        //   but that field keeps its value** — see the rebase below.
        //
        // ▶ Both halves are needed. Dropping the older whole write instead would
        // lose, on one machine, every OTHER field it carried — the bypass a peer
        // pressed while somebody else was dragging the fader.
        //
        // ⛔⛔ **AND AN ENTITY'S EXISTENCE IS DECIDED BY WHAT ADDED OR REMOVED
        // IT** — F1, final review of 2026-09-25 (B #1). See [`Self::lands`].
        let keep: Vec<bool> = operation
            .edits
            .iter()
            .map(|edit| self.lands(edit, stamp, permissions.tracks))
            .collect();

        // ⚠ **The channel has now spent this stamp**, whatever becomes of the
        // operation below: a dropped or refused one still proves the sender's
        // clock has passed that point.
        self.spent.insert(from.clone(), operation.lamport);

        if !keep.contains(&true) {
            // ⚠ The operation goes back so the caller can move the clock on —
            // see `Verdict::Superseded`.
            return Ok(Verdict::Superseded(Box::new(operation)));
        }
        if keep.contains(&false) {
            let mut kept = keep.iter();
            operation
                .edits
                .retain(|_| kept.next().copied().unwrap_or(false));
        }

        // ⛔⛔ **THE REBASE: AN OLDER WHOLE WRITE KEEPS EVERY NEWER FIELD.**
        //
        // ▶ For each field inside this edit's entity that a NEWER write has
        // already decided, the incoming whole value takes what this machine
        // holds for that field now — which, by induction over this very rule, is
        // the newest value for it. ⚠ Shallowest first, so a note inside a
        // pattern is patched before a field inside that note. ⚠ A removal is
        // not rebased: a whole entity going away takes its fields with it on
        // every machine alike. ⚠ An entity no field of which is newer than this
        // write — the ordinary case — is not walked at all (S1, item 8).
        //
        // ⛔ F1, final review of 2026-09-25 (B #8): and at most
        // [`MAX_REBASE_WALK`] fields for the whole operation, not per entity.
        let mut walked = 0_usize;
        for edit in &mut operation.edits {
            if edit.after.is_absent() {
                continue;
            }
            let Some(inside) = self.within.get(&edit.target) else {
                continue;
            };
            if inside.newest.is_none_or(|newest| newest <= stamp) {
                continue;
            }
            walked = walked.saturating_add(inside.children.len());
            if walked > MAX_REBASE_WALK {
                return Err(SyncError::TooMuchToReconcile {
                    walked,
                    limit: MAX_REBASE_WALK,
                });
            }
            let mut newer: Vec<Target> = inside
                .children
                .iter()
                .filter(|child| self.written.get(child).is_some_and(|seen| *seen > stamp))
                .copied()
                .collect();
            newer.sort_by_key(depth);
            for child in newer {
                if let Some(current) = permissions.tracks.current(&child) {
                    crate::project::patch_value(&mut edit.after, &child, &current);
                }
            }
        }

        // ⛔⛔ **AND MENDED TO WHAT THIS MACHINE CAN HOLD** — F2-6, the M3
        // review's second round (2026-10-31). ▶ R3-5 refuses the removal of a
        // sample a pad still plays and R3-6 a slot naming a sample that is not
        // here: right for a producer's own gesture, and an arrival order for a
        // room's — one producer's undo took a pad's sample out while another's
        // whole-track write still named it, and each machine refused the
        // other's, for good. ⚠ After the rebase, which can only bring this
        // machine's own values in; before the project is asked, so what is
        // recorded and applied below is the mended operation, and the log, the
        // journal and a replay all hold exactly what landed. See
        // `TrackLookup::mend`.
        let carried = operation.edits.len();
        // ⛔⛔ **AND WHAT THE MEND ADDED IS PERMITTED AS WHAT ARRIVED WAS** —
        // F3-1 and F3-2, the M3 review's third round (2026-10-31). ▶ The
        // permissions were asked of the operation as it arrived, and the mend
        // then put in writes nobody asked about: a pad on a track this machine
        // had handed to somebody else, and one edit per removed sample. ⚠ The
        // mend writes each device once, so it adds at most one edit per stock
        // device and the master chain; what it makes is permitted again
        // (`Self::permitted`). ⚠ Only when it added something: emptying a slot
        // inside an edit the sender wrote changes no scope.
        //
        // ⛔⛔ **AND NEVER REFUSED FOR ITS SIZE** — R5A-2, the M3 closeout's
        // fifth review round (387.2, 2026-10-31). ▶ F4-2 asked `MAX_EDITS`
        // again of the MENDED operation (`MendedPastTheBound`, no strike), and
        // S-1 stopped the mend there. ⚠ What a mend adds is a function of what
        // THIS machine holds: X added 960 drum machines playing a kit while Y
        // removed it with a hundred more — where X's arrived first, Y's mend
        // made 1,061 edits and was refused, and the kit stayed; where Y's
        // arrived first it landed, and the kit went. Two songs, for good, with
        // no error anywhere. ⛔ The bound is the SENDER's, asked above of what
        // arrived; the mend always finishes, and it costs one walk of the
        // project (`Project::mend_slots`).
        //
        // ⚠ **What that leaves in the log** — an operation of more than
        // `MAX_EDITS` edits, the mended one, because the journal and a replay
        // must hold exactly what landed. Nothing ever sends it again: a peer's
        // operation is never broadcast back (`Session::admit`), and a
        // newcomer ADOPTS the snapshot's log rather than admitting it — its
        // table is relearned (`Self::rebuilt`), which counts nothing.
        //
        // ⛔⛔ **AND THE PROJECT IS ASKED BEFORE THE WALK** — R6A-1, the
        // closeout's sixth review round. ▶ A removal refused by its last edit
        // was mended over every kit first — 153.8 ms at 4,096 kits, 678 ms at
        // 16,384 — and then refused, which is no strike: free to send again.
        // ⚠ The mend asks the project first, everything but the slots it
        // empties, and a refusal there walks nothing.
        //
        // ⛔⛔ **AND THE GRANTS BEFORE THE WALK TOO** — R7-1, the closeout's
        // seventh review round. ▶ A bare removal is about no track, so the
        // grants above let it in; the mend then wrote a kit playing it on a
        // track handed to somebody else, and the second ask below refused the
        // whole of it — after the walk, and no strike, so free to send again
        // (69.6 ms at 4,096 kits). ⚠ The mend is handed the tracks this
        // sender may not write (`Grants::barred`), and a removal whose mend
        // would write one of them is refused as outside their scope with
        // nothing walked — after the project's own refusal, as before. ⚠ A
        // battle bars nothing a mend writes: it judges clips alone
        // (`kumite::spans_of`), and a mend writes slots.
        let barred = permissions.grants.barred(from, operation.lamport);
        let mend = match permissions.tracks.mend(&mut operation, &barred) {
            Ok(Mend::Barred) => return Err(SyncError::OutsideYourScope),
            Ok(mend) => mend,
            Err(refusal) => return Err(SyncError::Refused(refusal)),
        };
        if operation.edits.len() != carried {
            self.permitted(&operation, from, &permissions)?;
        }

        // ⛔⛔ **ASKED BEFORE IT IS RECORDED** — S1, review of 2026-09-25 (items
        // 1 and 8). ▶ `wrote` used to run here unconditionally, and the project
        // was asked only afterwards, by the caller: an operation it then
        // refused had already won last-writer-wins on every target it named,
        // and every one of them stayed in the table. ⚠ The same check
        // `Project::apply` makes, against the same project, so the caller's
        // `accept` cannot disagree with it.
        if let Err(refusal) = permissions.tracks.admissible(&operation) {
            // ⛔ R6A-1: the one refusal only the walk finds — a strike.
            if mend == Mend::LeftForALaterWrite {
                return Err(SyncError::RewritesWhatItEmpties);
            }
            return Err(SyncError::Refused(refusal));
        }
        self.wrote(&operation);
        Ok(Verdict::Apply(Box::new(operation)))
    }

    /// ⛔⛔ **WHETHER THIS CHANNEL MAY WRITE EVERYTHING THE OPERATION WRITES** —
    /// the grants (TASK-112) and both battles (TASK-114, CRB5).
    ///
    /// ⛔⛔ **ASKED TWICE: OF WHAT ARRIVED, AND OF WHAT THE MEND MADE OF IT** —
    /// F3-1, the M3 review's third round (2026-10-31). ▶ A bare removal of a
    /// sample is about no track, so it is free under every grant — and
    /// `TrackLookup::mend` then put in a write to the pad playing it, on a track
    /// this machine had handed to somebody else, and nobody asked again: a peer
    /// holding nothing emptied the holder's pad. SECURITY.md: *"While somebody
    /// holds a track they are the only writer for it."* ⚠ Refused rather than
    /// mended around, because the mend is a function of the project alone — the
    /// same on every machine, which is what lets the room converge — and a grant
    /// is this machine's alone: it never decides what lands, only whether.
    /// ⚠ Not a strike either way: an honest peer can race the holder's own
    /// assignment. ⛔ R7-1: the second ask is now the last word, not the
    /// first — a mend that would write a track `Grants::barred` names is
    /// refused before it walks the project, with the same answer.
    fn permitted(
        &self,
        operation: &Operation,
        from: &PeerId,
        permissions: &Permissions<'_>,
    ) -> Result<(), SyncError> {
        match permissions
            .grants
            .verdict(operation, from, operation.lamport, permissions.tracks)
        {
            GrantVerdict::Free | GrantVerdict::Held => {}
            GrantVerdict::Outside => return Err(SyncError::OutsideYourScope),
            GrantVerdict::Unscopable => return Err(SyncError::Unscopable),
        }

        // ⛔⛔ **AND WHOSE BARS THESE ARE** — TASK-114, § F-01.
        //
        // ⚠ **Beside the scope check, not folded into it**, because they answer
        // different questions and can both be running: a producer may hold a
        // Takeover grant on a track *and* be inside a battle. ▶ Both are pure
        // functions of the operation and the tables — see `kumite`'s header for
        // why the clock is not consulted and never can be.
        match permissions
            .battle
            .verdict(operation, from, permissions.clips)
        {
            TurnVerdict::Free | TurnVerdict::Yours => {}
            TurnVerdict::NotYourBars => return Err(SyncError::NotYourBars),
            TurnVerdict::Unplaceable => return Err(SyncError::Unplaceable),
        }
        // ⛔⛔ **AND THE BATTLE EVERY MACHINE HOLDS** — CRB5, RC review of
        // 2026-09-24.
        //
        // ▶ The table above is this machine's own, keyed by channel, and it
        // existed only on the machine that pressed Start — so the room disagreed
        // about which clips landed. ⚠ The synced arena is project state, read
        // through the project already handed in as `clips` (see
        // `ClipSpans::arena`), and keyed by author — which the binding check
        // above has just tied to the channel this arrived on.
        //
        // ⛔⛔ **ONLY WHAT WAS WRITTEN AFTER IT OPENED** — S1, review of
        // 2026-09-25 (item 4). ▶ A clip placed a moment BEFORE the host pressed
        // Start was refused on every machine the arena had already reached, and
        // kept on the others. ⚠ The open is the newest write to `Target::Battle`
        // this table holds. An operation whose Lamport value is BELOW the
        // open's cannot have seen it — seeing it would have carried the
        // sender's clock past it — so it was made before the battle and is not
        // the battle's to judge. ⚠ From the open's value on it is judged: a tie
        // is concurrent and judged alike on every machine, and one above it
        // from a peer who had not yet SEEN the open is judged too — Lamport
        // order cannot tell that apart, and it is one network hop wide.
        //
        // ⚠ **KNOWN LIMIT — final review of 2026-09-25 (B #5), owner's
        // decision.** That last case still diverges: an operation stamped at
        // or above the open but made before its sender saw it is judged here
        // only where the arena has already landed — refused as not its bars on
        // a machine that holds the battle, kept on one where the open is still
        // in flight. Closing it needs the sender to say which battle it saw
        // (an arena id on every clip write), which the wire does not carry.
        let opened = self.written.get(&Target::Battle).map(|at| at.lamport);
        if let Some(arena) = permissions
            .clips
            .arena()
            .filter(|_| opened.is_none_or(|at| operation.lamport >= at))
        {
            match arena.verdict(operation, permissions.clips) {
                TurnVerdict::Free | TurnVerdict::Yours => {}
                TurnVerdict::NotYourBars => return Err(SyncError::NotYourBars),
                TurnVerdict::Unplaceable => return Err(SyncError::Unplaceable),
            }
        }
        Ok(())
    }

    /// ⛔ **An operation, ready to broadcast.**
    ///
    /// # Errors
    /// [`SyncError::TooLarge`] when the gesture is larger than a peer will
    /// accept. ⚠ Checked here so that a message this build refuses to read is
    /// one it refuses to send — the same symmetry `relay.rs` keeps.
    pub fn publish(operation: &Operation) -> Result<String, SyncError> {
        // ⛔⛔ **`shared()` HERE, BECAUSE THIS IS THE ONE DOOR** — TASK-106B,
        // owner's rule of 2026-09-07: *this is not a sample pack trading app*.
        //
        // ⚠ **The snapshot is not the only way a sample's path leaves.** A
        // producer who drags a sample onto a track while a room is open
        // broadcasts that gesture, and the gesture *is* the `AudioSource` —
        // path, pack folder and all. Stripping only the snapshot would have left
        // every live drag leaking it, and the gate on the snapshot would have
        // stayed green over that.
        //
        // ▶ Putting it at the door rather than at the callers is deliberate:
        // this project's most-recorded defect is a mechanism nobody calls, and a
        // rule that has to be remembered at three call sites is that defect
        // waiting to happen.
        // ⛔ F1 (B #8): what `admit` refuses as a strike is never sent.
        if writes_a_place_twice(&operation.edits) {
            return Err(SyncError::DuplicateTarget);
        }
        // ⛔ Round 5 of 387.2: and more edits than `admit` reads, which it
        // counts a strike too. ▶ A gesture that big is applied here and kept
        // off the wire, as one past the byte bound below is.
        if operation.target_count() > MAX_EDITS {
            return Err(SyncError::TooManyEdits {
                got: operation.target_count(),
                limit: MAX_EDITS,
            });
        }
        // ⛔ F2-5: `published`, which is `shared` with a stock device's own data
        // left out of every `before` — carried twice, a 40 KiB pads block put
        // every whole-track gesture on its track past the bound below.
        let text =
            serde_json::to_string(&operation.published()).map_err(|_| SyncError::Malformed)?;
        if text.len() > MAX_MESSAGE_BYTES {
            return Err(SyncError::TooLarge {
                got: text.len(),
                limit: MAX_MESSAGE_BYTES,
            });
        }
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    /// ⛔ **THE SENDER, FOR TESTS THAT ARE NOT ABOUT SENDERS** — TASK-112A.
    ///
    /// ⚠ Every case below predates the channel being plumbed through, and none
    /// of them is about identity or permission. ▶ This keeps them measuring what
    /// they were written to measure; `takeover_identity.rs` and
    /// `takeover_scope.rs` are where the new rules are actually driven.
    ///
    /// ⛔ **A free function rather than a `Sync` method.** A test-only method on
    /// the type would be a second door into the validator, and the whole point of
    /// TASK-112A is that there is exactly one.
    fn admit_from_anybody(
        sync: &mut Sync,
        raw: &str,
        me: crate::id::AuthorId,
        clock: u64,
    ) -> Result<Verdict, SyncError> {
        struct NoClips;
        impl crate::takeover::TrackLookup for NoClips {
            fn track_of_clip(&self, _clip: crate::id::ClipId) -> Option<crate::id::TrackId> {
                None
            }
        }
        impl crate::kumite::ClipSpans for NoClips {
            fn span_of_clip(&self, _clip: crate::id::ClipId) -> Option<(u64, u64)> {
                None
            }
        }
        let grants = crate::takeover::Grants::default();
        // ⚠ No battle either: these cases are about ordering and bounds, not
        // about turns — `kumite_windows.rs` is where those are driven.
        let battle = crate::kumite::Battle::default();
        // ⛔⛔ **ONE CHANNEL PER AUTHOR, WHICH IS WHAT A REAL ROOM HAS.**
        //
        // ⚠ A single fixed channel would push two different authors down one
        // connection, and the binding would correctly refuse the second — so
        // four ordering tests would go red for a reason that has nothing to do
        // with ordering. ▶ Deriving the channel from the author models the
        // arrangement the transport actually produces.
        let channel = serde_json::from_str::<serde_json::Value>(raw)
            .ok()
            .and_then(|parsed| {
                parsed
                    .get("author")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| "unparseable".to_owned());
        sync.admit(
            raw,
            &crate::peer::PeerId::new(&channel),
            me,
            clock,
            Permissions {
                grants: &grants,
                tracks: &NoClips,
                battle: &battle,
                clips: &NoClips,
            },
        )
    }

    use super::*;
    use crate::id::TrackId;
    use crate::op::{Edit, OpKind, TrackField, Value};

    fn track() -> Target {
        Target::TrackField {
            id: TrackId::nil(),
            field: TrackField::Name,
        }
    }

    /// An operation by `author`, stamped `lamport`, setting a track's name.
    ///
    /// ⚠ The timestamp is fixed rather than `now`: it is never used for
    /// ordering — see `Operation::timestamp` — and a real clock in a test is a
    /// way to make one flaky for no gain.
    fn naming(author: AuthorId, lamport: u64, to: &str) -> Operation {
        Operation::new(
            author,
            lamport,
            OpKind::EditTrack,
            vec![Edit::new(
                track(),
                Value::Text("before".to_owned()),
                Value::Text(to.to_owned()),
            )],
            0,
        )
    }

    fn applied(verdict: &Verdict) -> Option<&Operation> {
        match verdict {
            Verdict::Apply(operation) => Some(operation),
            Verdict::Superseded(_) => None,
        }
    }

    #[test]
    fn an_operation_round_trips_through_the_wire() {
        let them = AuthorId::new();
        let me = AuthorId::new();
        let sent = naming(them, 7, "Drums");
        let text = Sync::publish(&sent).expect("publishes");

        let mut sync = Sync::new();
        let verdict = admit_from_anybody(&mut sync, &text, me, 0).expect("admits");
        assert_eq!(applied(&verdict), Some(&sent));
    }

    /// ⛔⛔ **THE CONVERGENCE CLAIM, AS THE MODULE'S OWN TABLE.**
    #[test]
    fn two_peers_receiving_in_opposite_orders_end_at_the_same_value() {
        let me = AuthorId::new();
        let early = naming(AuthorId::new(), 5, "five");
        let late = naming(AuthorId::new(), 7, "seven");

        // Peer A hears them in order.
        let mut a = Sync::new();
        let first = admit_from_anybody(
            &mut a,
            &Sync::publish(&early).expect("publishes"),
            me,
            u64::MAX / 2,
        )
        .expect("admits");
        let second = admit_from_anybody(
            &mut a,
            &Sync::publish(&late).expect("publishes"),
            me,
            u64::MAX / 2,
        )
        .expect("admits");
        assert!(applied(&first).is_some());
        assert_eq!(applied(&second).map(|op| op.lamport), Some(7));

        // ⛔ Peer B hears them backwards, and the older one is dropped.
        let mut b = Sync::new();
        let first = admit_from_anybody(
            &mut b,
            &Sync::publish(&late).expect("publishes"),
            me,
            u64::MAX / 2,
        )
        .expect("admits");
        let second = admit_from_anybody(
            &mut b,
            &Sync::publish(&early).expect("publishes"),
            me,
            u64::MAX / 2,
        )
        .expect("admits");
        assert_eq!(applied(&first).map(|op| op.lamport), Some(7));
        assert!(
            matches!(second, Verdict::Superseded(_)),
            "the older write must not win"
        );
    }

    /// ⛔⛔ **THE TIE-BREAK.** Two peers, one Lamport value, one agreed winner.
    #[test]
    fn two_operations_at_the_same_lamport_resolve_the_same_way_on_both_machines() {
        let me = AuthorId::new();
        let (low, high) = {
            let one = AuthorId::new();
            let two = AuthorId::new();
            if one < two {
                (one, two)
            } else {
                (two, one)
            }
        };
        let from_low = naming(low, 7, "low");
        let from_high = naming(high, 7, "high");

        // Whichever order they arrive in, the higher author id stands.
        for order in [[&from_low, &from_high], [&from_high, &from_low]] {
            let mut sync = Sync::new();
            let mut standing = None;
            for operation in order {
                let verdict = admit_from_anybody(
                    &mut sync,
                    &Sync::publish(operation).expect("publishes"),
                    me,
                    u64::MAX / 2,
                )
                .expect("admits");
                if let Some(applied) = applied(&verdict) {
                    standing = Some(applied.author);
                }
            }
            assert_eq!(standing, Some(high), "the two machines disagreed");
        }
    }

    /// ⚠ Two peers editing different things never conflict.
    #[test]
    fn operations_on_different_targets_do_not_supersede_each_other() {
        let me = AuthorId::new();
        let mut sync = Sync::new();

        let late = naming(AuthorId::new(), 9, "nine");
        let elsewhere = {
            let mut operation = naming(AuthorId::new(), 2, "two");
            operation.edits[0].target = Target::TrackField {
                id: TrackId::new(),
                field: TrackField::GainDb,
            };
            operation
        };

        admit_from_anybody(
            &mut sync,
            &Sync::publish(&late).expect("publishes"),
            me,
            u64::MAX / 2,
        )
        .expect("admits");
        let verdict = admit_from_anybody(
            &mut sync,
            &Sync::publish(&elsewhere).expect("publishes"),
            me,
            u64::MAX / 2,
        )
        .expect("admits");
        assert!(
            applied(&verdict).is_some(),
            "a different target is not a conflict"
        );
    }

    /// ⛔⛔ **A LOCAL WRITE SUPERSEDES A PEER'S STALE ONE.**
    ///
    /// ⚠ The case a table that only tracked inbound operations would get wrong.
    #[test]
    fn a_peers_older_edit_cannot_overwrite_what_this_machine_just_did() {
        let me = AuthorId::new();
        let mut sync = Sync::new();

        let mine = naming(me, 9, "mine");
        sync.wrote(&mine);

        let theirs = naming(AuthorId::new(), 4, "theirs");
        let verdict = admit_from_anybody(
            &mut sync,
            &Sync::publish(&theirs).expect("publishes"),
            me,
            u64::MAX / 2,
        )
        .expect("admits");
        assert!(matches!(verdict, Verdict::Superseded(_)));
    }

    /// ⛔⛔ **A SUPERSEDED OPERATION STILL HANDS ITS STAMP BACK.**
    ///
    /// ⚠ **The caller is what moves the clock**, so what this module owes is
    /// that a dropped operation does not take its stamp with it. ▶ Without the
    /// value coming back, the next local operation could be minted at a Lamport
    /// a peer has already used and the tie-break would decide an ordering
    /// neither machine intended.
    #[test]
    fn a_superseded_operation_still_reports_its_stamp() {
        let me = AuthorId::new();
        let mut sync = Sync::new();
        sync.wrote(&naming(me, 20, "mine"));

        let stale = naming(AuthorId::new(), 12, "stale");
        let verdict = admit_from_anybody(
            &mut sync,
            &Sync::publish(&stale).expect("publishes"),
            me,
            u64::MAX / 2,
        )
        .expect("admits");
        assert!(matches!(verdict, Verdict::Superseded(_)));

        // ⛔ **Read off the verdict without matching on it**, which is what makes
        // the clock advance impossible to skip — see `Verdict::operation`.
        assert_eq!(verdict.operation().lamport, 12);

        // ⚠ And a log told about it mints above it, which is what the caller does.
        let mut log = crate::log::OperationLog::new(me);
        log.observe(verdict.operation().lamport);
        assert!(log.next_stamp() > 12);
    }

    /// ⛔ **Both arms carry the operation**, so no caller can reach one that
    /// skipped the clock. ⚠ The gate on the shape of the rule, not on one case.
    #[test]
    fn every_well_formed_arrival_reports_its_operation() {
        let me = AuthorId::new();
        let mut sync = Sync::new();

        let first = naming(AuthorId::new(), 4, "first");
        let applied = admit_from_anybody(
            &mut sync,
            &Sync::publish(&first).expect("publishes"),
            me,
            u64::MAX / 2,
        )
        .expect("admits");
        assert!(matches!(applied, Verdict::Apply(_)));
        assert_eq!(applied.operation().lamport, 4);

        let stale = naming(AuthorId::new(), 2, "stale");
        let dropped = admit_from_anybody(
            &mut sync,
            &Sync::publish(&stale).expect("publishes"),
            me,
            u64::MAX / 2,
        )
        .expect("admits");
        assert!(matches!(dropped, Verdict::Superseded(_)));
        assert_eq!(dropped.operation().lamport, 2);
    }

    /// ⛔⛔ **PER-AUTHOR UNDO SURVIVES A PEER'S OPERATIONS.**
    ///
    /// ▶ TASK-106: *"`Ctrl/Cmd+Z` undoes **your** last operation, never somebody
    /// else's."*
    #[test]
    fn ctrl_z_never_reaches_a_peers_operation() {
        use crate::history::History;

        let me = AuthorId::new();
        let them = AuthorId::new();
        let mut log = crate::log::OperationLog::new(me);

        log.append(naming(me, 1, "mine"));
        log.append(naming(them, 2, "theirs"));
        log.append(naming(them, 3, "theirs again"));

        let history = History::from_log(log.operations());
        assert_eq!(history.undo_depth(me), 1, "one of mine stands");
        assert_eq!(history.undo_depth(them), 2);
        assert_eq!(
            history.peek_undo(me).map(|operation| operation.author),
            Some(me),
            "Ctrl+Z reached somebody else's operation"
        );
    }

    // ── What a hostile peer can put in front of this ──────────────────────

    #[test]
    fn an_oversized_message_is_refused_before_it_is_parsed() {
        let me = AuthorId::new();
        let mut sync = Sync::new();
        let huge = "x".repeat(MAX_MESSAGE_BYTES + 1);
        assert!(matches!(
            admit_from_anybody(&mut sync, &huge, me, 0),
            Err(SyncError::TooLarge { .. })
        ));
    }

    #[test]
    fn an_operation_claiming_to_be_from_this_machine_is_refused() {
        let me = AuthorId::new();
        let mut sync = Sync::new();
        let forged = Sync::publish(&naming(me, 3, "forged")).expect("publishes");
        assert_eq!(
            admit_from_anybody(&mut sync, &forged, me, 0),
            Err(SyncError::Impersonation)
        );
    }

    #[test]
    fn an_operation_with_no_edits_is_refused() {
        let me = AuthorId::new();
        let mut sync = Sync::new();
        let mut empty = naming(AuthorId::new(), 3, "nothing");
        empty.edits.clear();
        let text = Sync::publish(&empty).expect("publishes");
        assert_eq!(
            admit_from_anybody(&mut sync, &text, me, 0),
            Err(SyncError::Empty)
        );
    }

    /// ⛔⛔ **BOTH BOUNDS ARE LIVE, AND THIS IS THE ONE THAT PROVES IT.**
    ///
    /// ⚠ **The edits are deliberately compact** — a boolean rather than two
    /// strings — so the message stays inside [`MAX_MESSAGE_BYTES`] and the count
    /// is what refuses it. ▶ With fat edits the size limit fires first and this
    /// test passes for the wrong reason, which is exactly what happened when
    /// `MAX_EDITS` was 4 096.
    #[test]
    fn an_operation_with_too_many_edits_is_refused() {
        let me = AuthorId::new();
        let mut sync = Sync::new();

        let mut fat = naming(AuthorId::new(), 3, "fat");
        // ⚠ F1 (B #8): each on a track of its own — one place written twice is
        // refused on its own (`DuplicateTarget`), and this is about the count.
        fat.edits = (0..=MAX_EDITS)
            .map(|_| {
                Edit::new(
                    Target::TrackField {
                        id: TrackId::new(),
                        field: TrackField::Muted,
                    },
                    Value::Bool(false),
                    Value::Bool(true),
                )
            })
            .collect();

        // ⚠ Straight from the serialiser: `publish` refuses to send this.
        let text = serde_json::to_string(&fat.published()).expect("serialises");
        assert!(
            text.len() < MAX_MESSAGE_BYTES,
            "the byte bound fired first, so the count bound was never tested"
        );
        assert!(matches!(
            admit_from_anybody(&mut sync, &text, me, 0),
            Err(SyncError::TooManyEdits { .. })
        ));
    }

    /// ⛔⛔ **MORE EDITS THAN A PEER READS ARE NEVER SENT** — round 5 of 387.2.
    /// ▶ Every peer refuses one as a strike, so an honest producer's own big
    /// gesture — or a mend past the bound that a rejoin put on their undo
    /// stack — was a strike against them in every room it reached.
    #[test]
    fn an_operation_with_too_many_edits_is_never_sent() {
        let mut fat = naming(AuthorId::new(), 3, "fat");
        fat.edits = (0..=MAX_EDITS)
            .map(|_| {
                Edit::new(
                    Target::TrackField {
                        id: TrackId::new(),
                        field: TrackField::Muted,
                    },
                    Value::Bool(false),
                    Value::Bool(true),
                )
            })
            .collect();
        assert_eq!(
            Sync::publish(&fat).err(),
            Some(SyncError::TooManyEdits {
                got: MAX_EDITS + 1,
                limit: MAX_EDITS,
            }),
            "⛔⛔ this build sent {} edits, which every peer refuses as a strike",
            MAX_EDITS + 1
        );
        fat.edits.truncate(MAX_EDITS);
        assert!(
            Sync::publish(&fat).is_ok(),
            "⛔⛔ {MAX_EDITS} edits are within the bound and were not sent"
        );
    }

    /// ⛔⛔ **NOTHING A PEER CAN SEND PANICS THIS.**
    #[test]
    fn nothing_a_peer_can_send_panics_the_parser() {
        let me = AuthorId::new();
        let mut sync = Sync::new();
        let real = Sync::publish(&naming(AuthorId::new(), 3, "real")).expect("publishes");

        let seeds = [
            String::new(),
            "null".to_owned(),
            "[]".to_owned(),
            "{}".to_owned(),
            "{\"author\":null}".to_owned(),
            "\u{feff}{}".to_owned(),
            "\u{1F600}".to_owned(),
            real.clone(),
        ];
        for seed in &seeds {
            let _ = admit_from_anybody(&mut sync, seed, me, 0);
            // ⚠ And every prefix, which is what a half-arrived message is.
            for end in 0..seed.len() {
                if seed.is_char_boundary(end) {
                    let _ = admit_from_anybody(&mut sync, &seed[..end], me, 0);
                }
            }
        }
    }

    /// ⚠ Every refusal says something, and no two say the same thing.
    #[test]
    fn every_refusal_has_its_own_sentence() {
        let said = [
            SyncError::TooLarge { got: 1, limit: 2 }.to_string(),
            SyncError::Malformed.to_string(),
            SyncError::TooManyEdits { got: 1, limit: 2 }.to_string(),
            SyncError::Impersonation.to_string(),
            SyncError::Empty.to_string(),
        ];
        let mut seen: Vec<&str> = Vec::new();
        for sentence in &said {
            assert!(!sentence.is_empty());
            assert!(
                !seen.contains(&sentence.as_str()),
                "two refusals read alike"
            );
            seen.push(sentence);
        }
    }

    // ── CRB5: an introduction binds a channel exactly as a first op does ────

    /// ⚠ An admit on a NAMED channel — the introduction tests are about which
    /// channel a thing arrived on, so they cannot use [`admit_from_anybody`].
    fn admit_on(
        sync: &mut Sync,
        channel: &PeerId,
        operation: &Operation,
        me: AuthorId,
    ) -> Result<Verdict, SyncError> {
        struct NoClips;
        impl crate::takeover::TrackLookup for NoClips {
            fn track_of_clip(&self, _clip: crate::id::ClipId) -> Option<crate::id::TrackId> {
                None
            }
        }
        impl crate::kumite::ClipSpans for NoClips {
            fn span_of_clip(&self, _clip: crate::id::ClipId) -> Option<(u64, u64)> {
                None
            }
        }
        let raw = Sync::publish(operation).unwrap_or_default();
        sync.admit(
            &raw,
            channel,
            me,
            0,
            Permissions {
                grants: &crate::takeover::Grants::default(),
                tracks: &NoClips,
                battle: &crate::kumite::Battle::default(),
                clips: &NoClips,
            },
        )
    }

    /// ⛔⛔ **A CHANNEL THAT INTRODUCED ITSELF IS BOUND, AND ITS OPERATIONS MUST
    /// AGREE** — CRB5. ▶ The introduction is what lets a host seat a producer
    /// who has not edited yet; it must bind exactly as a first op would.
    #[test]
    fn an_introduction_binds_the_channel_like_a_first_operation() {
        let me = AuthorId::new();
        let ada = AuthorId::new();
        let channel = PeerId::new("00000000000000a1");
        let mut sync = Sync::new();

        assert_eq!(sync.introduce(&channel, ada, me), Ok(()));
        assert_eq!(sync.channels(), vec![(ada, channel.clone())]);
        // ✅ Saying the same thing again is not a contradiction.
        assert_eq!(sync.introduce(&channel, ada, me), Ok(()));
        // ✅ And Ada's own operation on her channel is hers.
        assert!(admit_on(&mut sync, &channel, &naming(ada, 1, "Ada's"), me).is_ok());
        // ⛔ Somebody else's author, on the channel Ada introduced.
        assert_eq!(
            admit_on(
                &mut sync,
                &channel,
                &naming(AuthorId::new(), 2, "forged"),
                me
            )
            .err(),
            Some(SyncError::WrongAuthor),
            "⛔ an introduced channel wrote as a stranger"
        );
    }

    /// ⛔ **A channel may not introduce itself twice as two people.**
    #[test]
    fn a_second_introduction_as_somebody_else_is_refused() {
        let me = AuthorId::new();
        let channel = PeerId::new("00000000000000a1");
        let mut sync = Sync::new();
        assert_eq!(sync.introduce(&channel, AuthorId::new(), me), Ok(()));
        assert_eq!(
            sync.introduce(&channel, AuthorId::new(), me),
            Err(SyncError::WrongAuthor),
            "⛔ a channel renamed itself"
        );
        assert_eq!(sync.channels().len(), 1);
    }

    /// ⛔ **A second channel may not claim an author the first already holds**
    /// — the grant-theft shape `crate::peer` records, by the introduction door.
    #[test]
    fn an_introduction_cannot_claim_an_author_another_channel_holds() {
        let me = AuthorId::new();
        let ada = AuthorId::new();
        let mut sync = Sync::new();
        assert_eq!(
            sync.introduce(&PeerId::new("00000000000000a1"), ada, me),
            Ok(())
        );
        // ⚠ S1, item 13: refused as `AuthorElsewhere` rather than
        // `WrongAuthor` — the shape of a rejoin, so not a strike — and still
        // NOT bound: the first channel keeps the author.
        assert_eq!(
            sync.introduce(&PeerId::new("00000000000000b2"), ada, me),
            Err(SyncError::AuthorElsewhere),
            "⛔ a second channel took over an author the first was using"
        );
        // ⛔ And an op that bound first stops a later introduction too.
        let bob = AuthorId::new();
        let bobs = PeerId::new("00000000000000c3");
        assert!(admit_on(&mut sync, &bobs, &naming(bob, 1, "Bob's"), me).is_ok());
        assert_eq!(
            sync.introduce(&PeerId::new("00000000000000d4"), bob, me),
            Err(SyncError::AuthorElsewhere)
        );
        assert_eq!(
            sync.channels(),
            vec![(ada, PeerId::new("00000000000000a1")), (bob, bobs)]
                .into_iter()
                .collect::<std::collections::BTreeMap<_, _>>()
                .into_iter()
                .collect::<Vec<_>>(),
            "⛔⛔ a refused claim moved an author to a second channel"
        );
    }

    /// ⛔ **Nobody introduces themselves as this machine, or as nobody.** Both
    /// strikes: no honest build sends either.
    #[test]
    fn an_introduction_as_this_machine_or_as_nobody_is_refused() {
        let me = AuthorId::new();
        let mut sync = Sync::new();
        let channel = PeerId::new("00000000000000a1");
        let as_me = sync.introduce(&channel, me, me);
        assert_eq!(as_me, Err(SyncError::Impersonation));
        let as_nobody = sync.introduce(&channel, AuthorId::nil(), me);
        assert_eq!(as_nobody, Err(SyncError::Malformed));
        assert!(as_me.is_err_and(|error| error.is_hostile()));
        assert!(as_nobody.is_err_and(|error| error.is_hostile()));
        assert!(
            sync.channels().is_empty(),
            "⛔ a refused introduction bound"
        );
    }

    // ── S1, review of 2026-09-25 ────────────────────────────────────────────

    /// ⛔⛔ **ONE ENTITY'S TABLE IS BOUNDED** — item 8. ▶ Every note id ever
    /// written inside one pattern was kept, and a whole-pattern write walked
    /// them all under the session lock.
    #[test]
    fn one_entitys_list_of_written_fields_is_bounded() {
        let source = crate::id::MidiSourceId::new();
        let mut sync = Sync::new();
        let author = AuthorId::new();
        let edits: Vec<Edit> = (0..MAX_EDITS)
            .map(|_| {
                Edit::new(
                    Target::Note {
                        source,
                        id: crate::id::NoteId::new(),
                    },
                    Value::Absent,
                    Value::Absent,
                )
            })
            .collect();
        for stamp in 0..(MAX_WITHIN / MAX_EDITS + 4) as u64 {
            sync.wrote(&Operation::new(
                author,
                stamp + 1,
                OpKind::AddNotes,
                edits
                    .iter()
                    .map(|edit| {
                        let mut fresh = edit.clone();
                        fresh.target = Target::Note {
                            source,
                            id: crate::id::NoteId::new(),
                        };
                        fresh
                    })
                    .collect(),
                0,
            ));
        }
        let held = sync
            .within
            .get(&Target::MidiSource { id: source })
            .map_or(0, |inside| inside.len());
        assert!(
            held <= MAX_WITHIN,
            "⛔⛔ one pattern's table holds {held} fields — a peer grows it without bound"
        );
    }

    /// ⛔⛔ **A PEER CANNOT TAKE AN OPERATION ID THIS LOG ALREADY HOLDS UNDER
    /// SOMEBODY ELSE** — item 2.
    ///
    /// ▶ `Operation.id` is chosen by the sender. A peer that copied the id of
    /// this producer's last broadcast and sent their own edit under it made
    /// `History` replace this producer's entry with theirs — so `Ctrl+Z` here
    /// reverted the PEER's edit, and the producer's own became un-undoable.
    /// ⛔ No honest build reuses another author's id: it is a strike.
    #[test]
    fn an_operation_id_already_held_by_another_author_is_a_strike() {
        let me = AuthorId::new();
        let mut sync = Sync::new();
        let mine = naming(me, 5, "mine");
        sync.wrote(&mine);

        let mut hijack = naming(AuthorId::new(), 6, "theirs");
        hijack.id = mine.id;
        let said = admit_from_anybody(
            &mut sync,
            &Sync::publish(&hijack).expect("publishes"),
            me,
            u64::MAX / 2,
        );
        assert!(
            said.as_ref().is_err_and(SyncError::is_hostile),
            "⛔⛔ a peer's edit was admitted under this producer's operation id: {said:?}"
        );
    }

    /// ⚠ **The negative control: a peer's OWN id, repeated, is a drag going
    /// on** — IPA2 — and must still land.
    #[test]
    fn a_peers_own_operation_id_repeated_is_still_admitted() {
        let me = AuthorId::new();
        let them = AuthorId::new();
        let mut sync = Sync::new();
        let first = naming(them, 5, "first frame");
        let mut later = naming(them, 6, "later frame");
        later.id = first.id;
        for frame in [&first, &later] {
            let said = admit_from_anybody(
                &mut sync,
                &Sync::publish(frame).expect("publishes"),
                me,
                u64::MAX / 2,
            );
            assert!(
                matches!(said, Ok(Verdict::Apply(_))),
                "⛔ a drag's later frame was refused: {said:?}"
            );
        }
    }

    /// ⛔⛔ **A PRODUCER WHO REJOINS ON A NEW CHANNEL IS NOT STRUCK, AND IS
    /// BOUND ONCE THE OLD CHANNEL GOES** — item 13.
    ///
    /// ▶ A rejoin opens a new link and introduces itself before this machine
    /// has noticed the old one die. ⚠ That was `WrongAuthor` — a strike — and
    /// the new channel stayed unbound, so the producer could not be seated in a
    /// battle until they happened to edit something.
    #[test]
    fn a_rejoining_author_is_not_struck_and_is_bound_when_the_old_channel_goes() {
        let me = AuthorId::new();
        let ada = AuthorId::new();
        let old = PeerId::new("00000000000000a1");
        let new = PeerId::new("00000000000000a2");
        let mut sync = Sync::new();
        assert_eq!(sync.introduce(&old, ada, me), Ok(()));

        let early = sync.introduce(&new, ada, me);
        assert!(
            !early.as_ref().is_err_and(SyncError::is_hostile),
            "⛔ a producer who rejoined before their old link was released took a \
             strike: {early:?}"
        );
        assert_eq!(
            sync.channels(),
            vec![(ada, old.clone())],
            "⛔⛔ a second channel took an author the first still holds"
        );

        let bound = sync.forget(&old);
        assert_eq!(bound.map(|(channel, _)| channel), Some(new.clone()));
        assert_eq!(
            sync.channels(),
            vec![(ada, new.clone())],
            "⛔ the rejoined channel was never bound"
        );
        assert!(admit_on(&mut sync, &new, &naming(ada, 1, "Ada again"), me).is_ok());
    }

    // ── F1, final review of 2026-09-25 ──────────────────────────────────────

    /// ⛔⛔ **B #4 — WHAT A REJOINING PRODUCER SENT WHILE PARKED IS HANDED
    /// BACK WHEN THEY ARE BOUND, AND A SECOND CLAIM IS A STRIKE.** ▶ Their
    /// edits were refused until the old link went and never seen again, so
    /// this machine kept a project the room did not; and re-claiming kept a
    /// hostile member the newest waiter.
    #[test]
    fn a_parked_channels_edits_come_back_when_it_is_bound() {
        let me = AuthorId::new();
        let ada = AuthorId::new();
        let old = PeerId::new("00000000000000a1");
        let new = PeerId::new("00000000000000a2");
        let mut sync = Sync::new();
        assert_eq!(sync.introduce(&old, ada, me), Ok(()));
        assert_eq!(
            sync.introduce(&new, ada, me),
            Err(SyncError::AuthorElsewhere)
        );
        let meanwhile = naming(ada, 3, "made while parked");
        assert_eq!(
            admit_on(&mut sync, &new, &meanwhile, me).err(),
            Some(SyncError::AuthorElsewhere)
        );
        // ⚠ Claiming the same author again, while still waiting, is the page
        // re-greeting on a renegotiated link: it changes nothing and costs
        // nothing (final review of F1, 2026-09-25).
        assert_eq!(
            sync.introduce(&new, ada, me),
            Err(SyncError::AuthorElsewhere)
        );
        // ⛔ Claiming somebody ELSE who is here, while waiting, is struck.
        let cy = AuthorId::new();
        assert_eq!(
            sync.introduce(&PeerId::new("00000000000000a3"), cy, me),
            Ok(())
        );
        let switched = sync.introduce(&new, cy, me);
        assert!(
            switched.as_ref().is_err_and(SyncError::is_hostile),
            "⛔⛔ a waiting channel changed who it claims to be at no cost: {switched:?}"
        );

        let Some((bound, parked)) = sync.forget(&old) else {
            panic!("⛔ the one channel waiting was not bound");
        };
        assert_eq!(bound, new);
        assert_eq!(parked.len(), 1, "⛔⛔ the parked edit was thrown away");
        let replayed = admit_on_raw(&mut sync, &new, &parked[0], me);
        assert!(
            matches!(replayed, Ok(Verdict::Apply(_))),
            "the parked edit did not land once bound: {replayed:?}"
        );
    }

    /// ⛔ **A STRANGER'S PARKED BYTES DO NOT CROWD OUT A REJOIN** — final
    /// review of F1, 2026-09-25. ▶ The budget was shared by every waiting
    /// channel, and a channel claiming somebody still present costs no strike —
    /// so one could fill it, and an honest rejoin's edits were then dropped in
    /// silence.
    #[test]
    fn a_strangers_parked_edits_leave_room_for_a_rejoin() {
        let me = AuthorId::new();
        let (ada, bo) = (AuthorId::new(), AuthorId::new());
        let (ada_old, ada_new) = (
            PeerId::new("00000000000000b1"),
            PeerId::new("00000000000000b2"),
        );
        let (bo_link, stranger) = (
            PeerId::new("00000000000000b3"),
            PeerId::new("00000000000000b4"),
        );
        let mut sync = Sync::new();
        assert_eq!(sync.introduce(&ada_old, ada, me), Ok(()));
        assert_eq!(sync.introduce(&bo_link, bo, me), Ok(()));
        // ⚠ A stranger claims Bo, who is still here, and sends until nothing
        // more of theirs is kept — large pieces, then small ones, so the
        // budget is full to within less than one small piece.
        assert_eq!(
            sync.introduce(&stranger, bo, me),
            Err(SyncError::AuthorElsewhere)
        );
        let held_for = |sync: &Sync, peer: &PeerId| -> usize {
            sync.parked
                .get(peer)
                .map_or(0, |held| held.iter().map(String::len).sum())
        };
        let bulk = "x".repeat(MAX_MESSAGE_BYTES / 2);
        let mut lamport = 0;
        for piece in [bulk.as_str(), "x"] {
            loop {
                lamport += 1;
                let before = held_for(&sync, &stranger);
                let _ = admit_on(&mut sync, &stranger, &naming(bo, lamport, piece), me);
                if held_for(&sync, &stranger) == before {
                    break;
                }
            }
        }
        // ▶ Ada rejoins, and edits while her old link is still up — an edit
        // larger than the stranger's last refused piece.
        assert_eq!(
            sync.introduce(&ada_new, ada, me),
            Err(SyncError::AuthorElsewhere)
        );
        let meanwhile = naming(ada, 3, &format!("made while parked {}", ".".repeat(1024)));
        let _ = admit_on(&mut sync, &ada_new, &meanwhile, me);

        let Some((bound, parked)) = sync.forget(&ada_old) else {
            panic!("⛔ Ada's new link was not bound");
        };
        assert_eq!(bound, ada_new);
        assert_eq!(
            parked.len(),
            1,
            "⛔⛔ a stranger's parked bytes crowded out Ada's edit"
        );
    }

    /// ⚠ [`admit_on`] for bytes already on the wire.
    fn admit_on_raw(
        sync: &mut Sync,
        channel: &PeerId,
        raw: &str,
        me: AuthorId,
    ) -> Result<Verdict, SyncError> {
        let Ok(operation) = serde_json::from_str::<Operation>(raw) else {
            panic!("the parked bytes are not an operation");
        };
        admit_on(sync, channel, &operation, me)
    }

    /// ⛔ **B #14 — NOBODY SENDS AN OPERATION AS NOBODY.** ▶ `introduce`
    /// refused the nil author and an operation did not.
    #[test]
    fn an_operation_authored_by_nobody_is_a_strike() {
        let me = AuthorId::new();
        let mut sync = Sync::new();
        let said = admit_from_anybody(
            &mut sync,
            &Sync::publish(&naming(AuthorId::nil(), 4, "nobody")).expect("publishes"),
            me,
            u64::MAX / 2,
        );
        assert_eq!(said.as_ref().err(), Some(&SyncError::Malformed), "{said:?}");
        assert!(said.is_err_and(|error| error.is_hostile()));
    }

    /// ⛔⛔ **B #8 — ONE PLACE WRITTEN TWICE IN ONE OPERATION IS REFUSED, AND
    /// NEVER SENT.** ▶ The rebase walked each copy of a whole write in full.
    #[test]
    fn one_place_written_twice_is_refused_and_never_sent() {
        let me = AuthorId::new();
        let mut twice = naming(AuthorId::new(), 4, "once");
        let copy = twice.edits[0].clone();
        twice.edits.push(copy);
        assert_eq!(
            Sync::publish(&twice).err(),
            Some(SyncError::DuplicateTarget),
            "⛔ this build sent what it refuses to read"
        );
        let Ok(raw) = serde_json::to_string(&twice) else {
            panic!("an operation serialises");
        };
        let said = admit_from_anybody(&mut Sync::new(), &raw, me, u64::MAX / 2);
        assert_eq!(said.as_ref().err(), Some(&SyncError::DuplicateTarget));
        assert!(said.is_err_and(|error| error.is_hostile()));
    }

    /// ⛔⛔ **B #8 — THE REBASE IS BOUNDED PER OPERATION, NOT PER ENTITY.** ▶
    /// Five sources, each with a full table of fields a newer write decided,
    /// and one message rewriting all five whole: five times the walk one entity
    /// is allowed. ⚠ The negative control: one of them alone is reconciled.
    #[test]
    fn one_operation_reconciles_a_bounded_number_of_fields() {
        let me = AuthorId::new();
        let them = AuthorId::new();
        let sources: Vec<crate::id::MidiSourceId> =
            (0..5).map(|_| crate::id::MidiSourceId::new()).collect();
        let mut sync = Sync::new();
        let author = AuthorId::new();
        let mut stamp = 100;
        for source in &sources {
            for _ in 0..(MAX_WITHIN / MAX_EDITS) {
                stamp += 1;
                sync.wrote(&Operation::new(
                    author,
                    stamp,
                    OpKind::AddNotes,
                    (0..MAX_EDITS)
                        .map(|_| {
                            Edit::new(
                                Target::Note {
                                    source: *source,
                                    id: crate::id::NoteId::new(),
                                },
                                Value::Absent,
                                Value::Absent,
                            )
                        })
                        .collect(),
                    0,
                ));
            }
        }
        let rewrite = |count: usize, lamport: u64| {
            Operation::new(
                them,
                lamport,
                OpKind::EditSource,
                sources
                    .iter()
                    .take(count)
                    .map(|source| {
                        let mut whole = crate::source::MidiSource::empty("Loop", 3840);
                        whole.id = *source;
                        Edit::new(
                            Target::MidiSource { id: *source },
                            Value::Absent,
                            Value::MidiSource(Box::new(whole)),
                        )
                    })
                    .collect(),
                0,
            )
        };
        let said = admit_from_anybody(
            &mut sync,
            &Sync::publish(&rewrite(5, 2)).expect("publishes"),
            me,
            u64::MAX / 2,
        );
        assert!(
            matches!(said, Err(SyncError::TooMuchToReconcile { .. })),
            "⛔⛔ one message reconciled five entities' worth of fields: {said:?}"
        );
        let said = admit_from_anybody(
            &mut sync,
            &Sync::publish(&rewrite(1, 3)).expect("publishes"),
            me,
            u64::MAX / 2,
        );
        assert!(
            matches!(said, Ok(Verdict::Apply(_))),
            "the negative control was refused: {said:?}"
        );
    }
}
