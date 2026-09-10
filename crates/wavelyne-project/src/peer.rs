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
//! ⛔ **What it does NOT stop, stated plainly rather than discovered later:** an
//! `AuthorId` that has **never** been seen may be claimed by whichever channel
//! speaks for it first. ⚠ With no accounts and no signatures there is nothing
//! better available — the first message from anybody has to be believed by
//! something — and pretending otherwise would be worse than the limit.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::id::AuthorId;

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
                Claim::Learned
            }
        }
    }

    /// Who this channel belongs to, if it has ever said.
    #[must_use]
    pub fn author_of(&self, peer: &PeerId) -> Option<AuthorId> {
        self.by_peer.get(peer).copied()
    }

    /// ⛔ **A peer who has gone takes their binding with them.**
    ///
    /// ⚠ Called from the same place a grant is released. ▶ Keeping it would mean
    /// a peer id the sidecar later re-mints for somebody else inherits a
    /// stranger's identity — and peer ids are per session, so that is a real
    /// sequence rather than a hypothetical one.
    pub fn forget(&mut self, peer: &PeerId) {
        if let Some(author) = self.by_peer.remove(peer) {
            self.by_author.remove(&author);
        }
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
