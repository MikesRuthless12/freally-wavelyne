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
//! # ⚠ A peer is not trusted
//!
//! Everything on the wire is bounded before it is parsed and checked after —
//! [`MAX_MESSAGE_BYTES`], [`MAX_EDITS`], and the author check above. ▶ Three
//! refusals disconnects a peer, and that count is kept by the caller because the
//! caller is what owns the connection; what this module owes is that a refusal
//! is **distinguishable** and never a panic.

use std::collections::{BTreeMap, HashMap};

use crate::id::AuthorId;
use crate::kumite::{Battle, ClipSpans, Verdict as TurnVerdict};
use crate::op::{Operation, Target};
use crate::peer::{Binding, Claim, PeerId};
use crate::takeover::{Grants, TrackLookup, Verdict as GrantVerdict};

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
    /// ⛔ More than [`MAX_EDITS`] in one gesture.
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
            | Self::FromTheFuture { .. } => true,

            // ✅ **A NO, NOT A FORGERY.** ▶ The write is refused and the peer
            // stays. Every one of these is reachable by an honest peer: a grant
            // revoked a moment ago, a turn boundary crossed by the length of a
            // network hop, a note edit inside a source that cannot be placed.
            Self::OutsideYourScope | Self::Unscopable | Self::NotYourBars | Self::Unplaceable => {
                false
            }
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
    pub fn wrote(&mut self, operation: &Operation) {
        let stamp = Stamp::of(operation);
        for edit in &operation.edits {
            let slot = self.written.entry(edit.target).or_insert(stamp);
            if *slot < stamp {
                *slot = stamp;
            }
        }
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
    pub fn forget(&mut self, peer: &PeerId) {
        self.binding.forget(peer);
        // ⚠ And the clock they had spent. ▶ Peer ids are minted per session, so a
        // recycled id must not inherit a stranger's high-water mark and find
        // every one of its own stamps refused.
        self.spent.remove(peer);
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

        if operation.target_count() > MAX_EDITS {
            return Err(SyncError::TooManyEdits {
                got: operation.target_count(),
                limit: MAX_EDITS,
            });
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

        // ⛔⛔ **WHO ACTUALLY SENT THIS** — TASK-112A, and every permission below
        // is worthless without it.
        //
        // ▶ `operation.author` is a JSON field the sender chose. `from` is the
        // channel it physically arrived on, and `Kind::Op` is non-relayable, so
        // `Envelope::route` already guarantees the two describe the same hop.
        // ⚠ First-writer-wins: a channel may introduce itself once and may never
        // rename itself. See `crate::peer` for the exact bound.
        if self.binding.check(from, operation.author) == Claim::Contradicts {
            return Err(SyncError::WrongAuthor);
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
        // there to prevent.
        match permissions
            .grants
            .verdict(&operation, from, operation.lamport, permissions.tracks)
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
            .verdict(&operation, from, permissions.clips)
        {
            TurnVerdict::Free | TurnVerdict::Yours => {}
            TurnVerdict::NotYourBars => return Err(SyncError::NotYourBars),
            TurnVerdict::Unplaceable => return Err(SyncError::Unplaceable),
        }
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
        // ⛔⛔ **ANY TARGET WITH A NEWER WRITER SUPERSEDES THE WHOLE OPERATION.**
        //
        // ⚠ **Whole, not edit by edit, and that is a real trade-off written
        // down.** An operation is one gesture and `Project::apply` is
        // all-or-nothing, so applying half of one would leave the model in a
        // state no gesture produced — *Make unique* adds a pattern and then
        // points a clip at it, and the second edit alone is a dangling
        // reference. ▶ The cost is that a two-target gesture can be dropped
        // because one of its targets moved; the alternative is a project that
        // can be internally inconsistent, which is worse and unrecoverable.
        let superseded = operation.edits.iter().any(|edit| {
            self.written
                .get(&edit.target)
                .is_some_and(|seen| *seen > stamp)
        });
        if superseded {
            // ⚠ The operation goes back so the caller can move the clock on —
            // see `Verdict::Superseded`.
            return Ok(Verdict::Superseded(Box::new(operation)));
        }

        // ⚠ **The channel has now spent this stamp**, whatever the verdict below
        // makes of the operation: a refused operation still proves the sender's
        // clock has passed that point.
        self.spent.insert(from.clone(), operation.lamport);
        self.wrote(&operation);
        Ok(Verdict::Apply(Box::new(operation)))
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
        let text = serde_json::to_string(&operation.shared()).map_err(|_| SyncError::Malformed)?;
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
        fat.edits = vec![
            Edit::new(
                Target::TrackField {
                    id: TrackId::nil(),
                    field: TrackField::Muted,
                },
                Value::Bool(false),
                Value::Bool(true),
            );
            MAX_EDITS + 1
        ];

        let text = Sync::publish(&fat).expect("publishes");
        assert!(
            text.len() < MAX_MESSAGE_BYTES,
            "the byte bound fired first, so the count bound was never tested"
        );
        assert!(matches!(
            admit_from_anybody(&mut sync, &text, me, 0),
            Err(SyncError::TooManyEdits { .. })
        ));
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
}
