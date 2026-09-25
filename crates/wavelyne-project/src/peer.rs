//! ⛔⛔ **WHO SENT IT — THE ONLY IDENTITY A ROOM HAS** — TASK-112A.
//!
//! # ⛔⛔ THE VALIDATOR COULD NOT SEE WHO SENT AN OPERATION
//!
//! ▶ Until this module existed, `Sync::admit` had nothing to key a permission on
//! but `operation.author` — **a JSON field the sender chose**. `SyncError::
//! Impersonation` refused only `operation.author == me`; it did **not** stop a
//! peer stamping a *third party's* `AuthorId` on an operation.
//!
//! ⛔ So a Takeover grant keyed on `AuthorId` would have been forgeable in one
//! line, a Kumite turn likewise, and a Split Sheet would attribute the work to
//! whoever the sender said. ⚠ Three tasks whose security is silently void, and
//! nothing in the tree would have gone red.
//!
//! # ▶ THE CHANNEL IS THE IDENTITY, AND THAT IS THE WHOLE MODEL
//!
//! `Kind::Op` is **non-relayable**, so `Envelope::route` already guarantees that
//! the `from` on an operation is the peer whose data channel it arrived on. ⚠
//! There will never be a signature to check, because **a room has no accounts**:
//! there is no server, no registration and nothing that could sign. The channel
//! a message physically came down is the only thing this product can know.
//!
//! # ⛔⛔ FIRST-WRITER-WINS, AND IT BINDS BOTH WAYS
//!
//! [`Binding`] learns a `PeerId ↔ AuthorId` **pair** from the first operation a
//! channel carries, and never lets **either half** change. ▶ It is the same rule
//! `relay.ts` already applies to the roster: *a relayed hello may introduce a
//! stranger, but it may never rename a peer this machine already holds.*
//!
//! ⚠ **Both directions, and the second one was found by a test.** A one-way map
//! stops a channel renaming itself — and leaves a **fresh** channel free to
//! claim an `AuthorId` that another channel is already using. ⛔ That is grant
//! theft in one line: open a second connection, stamp the holder's author on an
//! operation, and write inside their scope. The gate
//! `a_grant_cannot_be_stolen_by_restamping_the_author` is that attack.
//!
//! ✅ **What it stops:** a peer speaking as anybody this machine has already
//! heard from, on any channel; a peer changing who they claim to be; a grant, a
//! turn or a credit being taken by re-stamping an `AuthorId`.
//!
//! ⚠ **A rejoin is not a theft, and it is not struck** — S1, review of
//! 2026-09-25. ▶ A producer who reconnects opens a new channel and introduces
//! themselves before this machine has noticed the old one die. The claim is
//! still refused while the old channel holds the author, but it is remembered
//! (`Binding::wait`), and the moment the old channel is released
//! ([`Binding::forget`]) it is bound — ⛔ F1, final review of 2026-09-25: only
//! when it is the ONE channel waiting for that author. The newest waiter used
//! to win, and a hostile member who kept re-claiming stayed the newest and
//! took over a producer whose link dropped. ⚠ A second claim from a channel
//! already waiting is a strike (`SyncError::WrongAuthor`): an honest page
//! introduces itself once per link.
//!
//! ⛔ **What it does NOT stop, stated plainly rather than discovered later:** an
//! `AuthorId` that has **never** been seen may be claimed by whichever channel
//! speaks for it first. ⚠ With no accounts and no signatures there is nothing
//! better available — the first message from anybody has to be believed by
//! something — and pretending otherwise would be worse than the limit.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::id::AuthorId;

/// ⚠ How many unbound channels may be waiting for an author at once — S1. A
/// room is a handful of people; this is a bound on a stranger's input.
const MAX_WAITING: usize = 64;

/// ⛔ **The longest a peer id may be.** ⚠ Sixteen hex characters is what the
/// sidecar mints; the bound exists because this arrives from a stranger and is
/// used as a map key.
pub const MAX_PEER_ID_CHARS: usize = 64;

/// ⛔⛔ **A PEER, AS THE CHANNEL KNOWS THEM — NOT AN [`AuthorId`].**
///
/// ⚠ **A newtype rather than a `String`, and this is not decoration.** A
/// `PeerId` is sixteen hex characters minted per *session*; an `AuthorId` is a
/// stable UUID that lives in the project file. ▶ Nothing at a call site
/// distinguishes them by shape, so passing one where the other belongs is a
/// mistake the compiler can catch and a reader cannot.
/// ⚠ **`TS` as well**, because a `Grant` carries one to the panel and the page
/// hands one back to `takeover_grant`. ▶ It lands in TypeScript as the `string`
/// the roster already holds, so nothing on that side has to learn a new shape.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, ts_rs::TS)]
#[serde(transparent)]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PeerId(String);

impl PeerId {
    /// ⚠ Takes whatever the transport says, bounded. ⛔ Never validated into
    /// "real" or "fake": the sidecar's `check_address` already refuses anything
    /// that is neither `*` nor sixteen hex, and a second, looser opinion here
    /// would be a rule that disagrees with the one that is enforced.
    #[must_use]
    pub fn new(said: &str) -> Self {
        Self(said.chars().take(MAX_PEER_ID_CHARS).collect())
    }

    /// The characters, for a map key or a message.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PeerId {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

/// ⛔⛔ **WHICH AUTHOR EACH CHANNEL BELONGS TO.**
///
/// See this module's header for what first-writer-wins does and does not buy.
#[derive(Debug, Clone, Default)]
pub struct Binding {
    by_peer: BTreeMap<PeerId, AuthorId>,
    /// ⛔ **The other direction, and it is not redundant.** ⚠ Without it a peer
    /// opening a *second* channel could claim an author the first channel is
    /// already using — see the module header.
    by_author: BTreeMap<AuthorId, PeerId>,
    /// ⛔ **Channels that claimed an author another channel still holds**,
    /// oldest first — S1, review of 2026-09-25 (item 13). See the module note.
    waiting: Vec<(PeerId, AuthorId)>,
}

/// What [`Binding::check`] made of an operation's claimed author.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Claim {
    /// ✅ This channel had no author yet, and now it has this one.
    Learned,
    /// ✅ The claim matches what this channel said the first time.
    Agrees,
    /// ⛔ **The channel is already bound to somebody else.**
    Contradicts,
}

impl Binding {
    /// ⛔⛔ **CHECK AND LEARN, IN ONE STEP, BECAUSE TWO WOULD RACE.**
    ///
    /// ⚠ A `check` followed by a separate `learn` is two chances for a caller to
    /// do one and not the other — and the one that gets forgotten is always the
    /// check. ▶ This returns what it decided *and* records it.
    pub fn check(&mut self, peer: &PeerId, claimed: AuthorId) -> Claim {
        match (self.by_peer.get(peer), self.by_author.get(&claimed)) {
            // ✅ The pair this machine already holds, saying the same thing.
            (Some(known), Some(channel)) if *known == claimed && channel == peer => Claim::Agrees,
            // ⛔ This channel is somebody else's, or this author is somebody
            // else's channel. Either half disagreeing is a contradiction.
            (Some(_), _) | (_, Some(_)) => Claim::Contradicts,
            (None, None) => {
                self.by_peer.insert(peer.clone(), claimed);
                self.by_author.insert(claimed, peer.clone());
                // ⚠ Bound now, so nothing it waited for is owed to it.
                self.waiting.retain(|(waiting, _)| waiting != peer);
                Claim::Learned
            }
        }
    }

    /// Who this channel belongs to, if it has ever said.
    #[must_use]
    pub fn author_of(&self, peer: &PeerId) -> Option<AuthorId> {
        self.by_peer.get(peer).copied()
    }

    /// ⚠ The author an unbound channel is waiting to be — S1, item 13.
    #[must_use]
    pub fn waiting_as(&self, peer: &PeerId) -> Option<AuthorId> {
        self.waiting
            .iter()
            .find(|(waiting, _)| waiting == peer)
            .map(|(_, author)| *author)
    }

    /// ⛔ **An unbound channel claimed an author another channel holds** — S1,
    /// review of 2026-09-25 (item 13). ▶ Remembered, NOT bound: see
    /// [`Self::forget`]. ⚠ One claim per channel, the newest, and a bounded
    /// list — it is a stranger's input.
    pub(crate) fn wait(&mut self, peer: &PeerId, author: AuthorId) {
        self.waiting.retain(|(waiting, _)| waiting != peer);
        if self.waiting.len() >= MAX_WAITING {
            self.waiting.remove(0);
        }
        self.waiting.push((peer.clone(), author));
    }

    /// ⛔ **A peer who has gone takes their binding with them.**
    ///
    /// ⚠ Called from the same place a grant is released. ▶ Keeping it would mean
    /// a peer id the sidecar later re-mints for somebody else inherits a
    /// stranger's identity — and peer ids are per session, so that is a real
    /// sequence rather than a hypothetical one.
    ///
    /// ⛔⛔ **AND A CHANNEL THAT REJOINED AS THIS AUTHOR TAKES IT NOW — BUT
    /// ONLY THE ONE** — S1, review of 2026-09-25 (item 13), narrowed by F1,
    /// final review of 2026-09-25 (B #4).
    ///
    /// ▶ The NEWEST channel waiting for the author used to be bound in its
    /// place. ⚠ A hostile member introduced themselves as a producer still in
    /// the room, re-claimed to stay the newest, and when that producer's old
    /// link dropped they WERE that producer — and the producer's own rejoin was
    /// parked for good. ✅ Now a waiter is bound only when it is the ONE channel
    /// waiting for that author, which is the honest rejoin. ⛔ Two or more is a
    /// contest this machine cannot judge: none is bound, every one of them is
    /// forgotten, and the author goes to whichever speaks for it first — the
    /// limit this module's header already states for an author nobody holds.
    ///
    /// Answers the channel bound in the departed one's place, if any.
    pub fn forget(&mut self, peer: &PeerId) -> Option<PeerId> {
        self.waiting.retain(|(waiting, _)| waiting != peer);
        let author = self.by_peer.remove(peer)?;
        self.by_author.remove(&author);
        let claimants: Vec<PeerId> = self
            .waiting
            .iter()
            .filter(|(_, claimed)| *claimed == author)
            .map(|(waiting, _)| waiting.clone())
            .collect();
        // ⚠ Every claim for this author is spent here, bound or not.
        self.waiting.retain(|(_, claimed)| *claimed != author);
        let [next] = <[PeerId; 1]>::try_from(claimants).ok()?;
        if self.by_peer.contains_key(&next) {
            return None;
        }
        self.by_peer.insert(next.clone(), author);
        self.by_author.insert(author, next.clone());
        Some(next)
    }

    /// ⚠ Every pair, for the Split Sheet's labels — see `Sync::channels`.
    #[must_use]
    pub fn channels(&self) -> Vec<(AuthorId, PeerId)> {
        self.by_author
            .iter()
            .map(|(author, peer)| (*author, peer.clone()))
            .collect()
    }

    /// How many channels are bound. ⚠ For a gate, not for a decision.
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_peer.len()
    }

    /// Whether nothing has been learned yet.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_peer.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_channel_is_learned_once_and_then_held() {
        let mut binding = Binding::default();
        let ada = AuthorId::new();
        let peer = PeerId::new("aaaaaaaaaaaaaaaa");

        assert_eq!(binding.check(&peer, ada), Claim::Learned);
        assert_eq!(binding.check(&peer, ada), Claim::Agrees);
        assert_eq!(binding.author_of(&peer), Some(ada));
    }

    /// ⛔⛔ **THE WHOLE POINT: A CHANNEL CANNOT CHANGE WHO IT IS.**
    #[test]
    fn a_channel_cannot_rename_itself() {
        let mut binding = Binding::default();
        let ada = AuthorId::new();
        let kai = AuthorId::new();
        let peer = PeerId::new("aaaaaaaaaaaaaaaa");

        assert_eq!(binding.check(&peer, ada), Claim::Learned);
        assert_eq!(
            binding.check(&peer, kai),
            Claim::Contradicts,
            "⛔⛔ a peer that can restamp its AuthorId can steal a grant, a turn \
             and a credit, in one line"
        );
        // ⚠ And the contradiction does not overwrite: a refused claim must not
        // leave the table in the state the attacker wanted.
        assert_eq!(binding.author_of(&peer), Some(ada));
    }

    /// ⛔⛔ **AND AN AUTHOR CANNOT MOVE TO A NEW CHANNEL.**
    ///
    /// ▶ The half a one-way map misses. ⚠ Without it a peer opens a second
    /// connection, stamps the holder's `AuthorId` on an operation, and writes
    /// inside somebody else's grant — the channel is fresh, so nothing objects.
    #[test]
    fn an_author_cannot_move_to_a_second_channel() {
        let mut binding = Binding::default();
        let ada = AuthorId::new();

        assert_eq!(binding.check(&PeerId::new("first"), ada), Claim::Learned);
        assert_eq!(
            binding.check(&PeerId::new("second"), ada),
            Claim::Contradicts,
            "⛔⛔ a fresh channel claimed an author another channel already holds \
             — that is grant theft in one line"
        );
        // ⚠ And the refusal did not move the binding.
        assert_eq!(binding.author_of(&PeerId::new("first")), Some(ada));
        assert_eq!(binding.author_of(&PeerId::new("second")), None);
    }

    /// ⚠ **THE NEGATIVE CONTROL.** Two channels are two identities — a rule that
    /// refused every second author would also pass the tests above.
    #[test]
    fn two_channels_are_two_people() {
        let mut binding = Binding::default();
        let ada = AuthorId::new();
        let kai = AuthorId::new();

        assert_eq!(binding.check(&PeerId::new("aaaa"), ada), Claim::Learned);
        assert_eq!(
            binding.check(&PeerId::new("bbbb"), kai),
            Claim::Learned,
            "⛔ a second peer must be able to introduce themselves"
        );
        assert_eq!(binding.len(), 2);
    }

    /// ⛔⛔ **F1, final review of 2026-09-25 (B #4) — A SECOND CLAIMANT MEANS
    /// NOBODY IS BOUND.** ▶ The newest waiter was bound when the holder left, so
    /// a hostile member who claimed a present producer's author (and re-claimed
    /// to stay the newest) became that producer the moment their link dropped,
    /// and the producer's own rejoin was parked for good.
    #[test]
    fn a_contested_author_is_bound_to_nobody_when_its_holder_leaves() {
        let mut binding = Binding::default();
        let ada = AuthorId::new();
        let (old, hostile, rejoin) = (
            PeerId::new("old"),
            PeerId::new("hostile"),
            PeerId::new("rejoin"),
        );
        assert_eq!(binding.check(&old, ada), Claim::Learned);
        binding.wait(&hostile, ada);
        binding.wait(&rejoin, ada);
        binding.wait(&hostile, ada);

        assert_eq!(
            binding.forget(&old),
            None,
            "⛔⛔ a contested author was handed over"
        );
        assert_eq!(binding.author_of(&hostile), None);
        assert_eq!(binding.author_of(&rejoin), None);
        // ⚠ Every claim is spent: the author goes to whoever speaks first now.
        assert_eq!(binding.waiting_as(&hostile), None);
        assert_eq!(binding.check(&rejoin, ada), Claim::Learned);
    }

    /// ⚠ The negative control: the honest rejoin — ONE channel waiting — is
    /// still bound the moment the old link goes.
    #[test]
    fn the_one_channel_waiting_is_bound_when_the_holder_leaves() {
        let mut binding = Binding::default();
        let ada = AuthorId::new();
        let (old, rejoin) = (PeerId::new("old"), PeerId::new("rejoin"));
        assert_eq!(binding.check(&old, ada), Claim::Learned);
        binding.wait(&rejoin, ada);
        assert_eq!(binding.forget(&old), Some(rejoin.clone()));
        assert_eq!(binding.author_of(&rejoin), Some(ada));
    }

    #[test]
    fn a_peer_who_leaves_is_forgotten() {
        let mut binding = Binding::default();
        let peer = PeerId::new("aaaa");
        binding.check(&peer, AuthorId::new());
        binding.forget(&peer);
        assert!(binding.is_empty());
        // ⚠ And the id can be learned again — peer ids are per session and the
        // sidecar may hand the same one to somebody else.
        assert_eq!(binding.check(&peer, AuthorId::new()), Claim::Learned);
    }

    /// ⚠ It is a stranger's string. It does not get to be unbounded.
    #[test]
    fn a_peer_id_is_bounded() {
        let long = "f".repeat(MAX_PEER_ID_CHARS * 4);
        assert_eq!(PeerId::new(&long).as_str().len(), MAX_PEER_ID_CHARS);
    }
}
