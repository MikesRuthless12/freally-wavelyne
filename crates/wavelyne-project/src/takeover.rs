//! ⛔⛔ **HAND A TRACK TO SOMEBODY, AND MEAN IT** — TASK-112, FR-C10, § F-02.
//!
//! ▶ § F-02: *"While held, they are the **only** writer for that scope."* ⚠ The
//! hard half of that sentence is the rest of it — *"including the owner, who
//! sees their own edits refused"* — and it is the one nobody writes a test for,
//! so it gets the first one.
//!
//! # ⛔⛔ A GRANT IS KEYED ON THE CHANNEL, NOT ON AN `AuthorId`
//!
//! [`Grant::holder`] is a [`PeerId`] — the data channel a peer is connected on
//! — and `Sync::admit` already holds the channel an operation physically
//! arrived on. ▶ So the permission check is **one comparison against something
//! the sender could not choose**, with nothing to resolve and nothing to forge.
//!
//! ⚠ **An `AuthorId` key was tried first and it is wrong twice over.** The page
//! has never held an `AuthorId` for anybody — the roster, the cursors and the
//! handles are all keyed by `PeerId` — so a grant could not be issued from the
//! panel or released on a departure without inventing a second peer→author table
//! beside the one [`crate::peer::Binding`] already keeps: two tables that can
//! disagree about who holds a track. ⛔ And an `AuthorId` outlives the session,
//! so a peer who left and rejoined on a fresh channel would **silently still
//! hold** what they were handed. A grant lasts exactly as long as a connection,
//! which is exactly what a `PeerId` names.
//!
//! ⚠ The binding in [`crate::peer`] is still load-bearing — it is what stops a
//! peer restamping a third party's author on an operation, which the Split Sheet
//! and the undo attribution both read — but **no grant depends on it**.
//!
//! # ⛔⛔ A GRANT IS ENFORCED ONLY ON THE MACHINE THAT ISSUED IT
//!
//! ▶ **That removes a denial of service and needs no agreement about who owns
//! what.** If any peer's grant bound every machine, peer C could hand peer O's
//! track to themselves and lock O out of their own project. ⚠ Because a room has
//! no accounts, nothing could tell C's claim from O's.
//!
//! ⛔⛔ **THIS IS A PROPERTY OF THE CONTAINER, NOT A COMPARISON.** [`Grants`] is
//! reached only through `Session`, which is one machine, and the only thing that
//! inserts is [`Grants::give`] — called from the one Tauri command the producer
//! drives. **Nothing decodes a grant off the wire**, so every row in the table is
//! this machine's by construction.
//!
//! ⚠ **There used to be a `Grant::owner` field compared against `me` on every
//! edit.** It could never differ, because nothing could put a foreign grant in
//! the table — a runtime check standing in for an invariant, and this project's
//! signature defect wearing a different coat. ▶ If a `grant` wire kind is ever
//! added it must be **advisory**: it tells the holder's UI they have been handed
//! something, and it must never construct an enforcing row here.
//!
//! ✅ So: **O granting O's track away locks O out** — which is the feature — and
//! **C granting O's track away changes nothing on O's machine**, which is the
//! absence of the attack.
//!
//! # ⛔ THE SCOPE, AND THE ONE IT DELIBERATELY REFUSES
//!
//! A grant names a **track**. ⛔ `Target::Note` names a `MidiSourceId`, and a
//! `MidiSource` is deliberately **shared across placements** — so a pattern
//! placed on two tracks means a note edit inside a track grant would reach a
//! track that was never granted, and § F-02 says *"never let a grant span more
//! than its scope."*
//!
//! ▶ **Owner's decision, 2026-09-09: refuse note edits under a track grant and
//! say why.** ⚠ The alternative needs a source→clips reverse index that does not
//! exist — `Project::clips_on` is by track only — and building one to widen a
//! permission is the wrong order.
//!
//! # ⚠ REVOKING IS A LAMPORT STAMP, NOT A SWITCH
//!
//! § F-02: *"in-flight operations from the holder after the revoke Lamport stamp
//! are rejected."* ▶ An operation the holder minted **before** they could have
//! known about the revoke is theirs and it lands; one minted after does not. ⛔
//! Rejecting everything in flight would punish a peer for network latency, and
//! this product counts a refusal as a strike.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::id::{ClipId, TrackId};
use crate::op::{Edit, Operation, Target, Value};
use crate::peer::PeerId;

/// ⛔ **What one peer has been handed.**
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Grant {
    /// The track that was handed over.
    pub track: TrackId,
    /// ⛔⛔ **Who holds it — the CHANNEL, not an `AuthorId`.** ⚠ `Sync::admit`
    /// compares this against the channel an operation physically arrived on, so
    /// there is nothing here a sender could choose. See the module header for
    /// why an `AuthorId` was the wrong key.
    pub holder: PeerId,
    /// ⚠ `None` while it is live. `Some(stamp)` once revoked, and operations
    /// stamped **at or before** it still land.
    ///
    /// ⚠ **`number` on the wire, not `bigint`.** ▶ Tauri IPC is JSON, so a Rust
    /// `u64` arrives as a JavaScript number whatever the binding says — and a
    /// `bigint` annotation would make the page compare a `number` against a type
    /// it can never hold. A Lamport stamp is a count of operations in one
    /// session; 2^53 of them is not a session anybody has.
    #[ts(type = "number | null")]
    pub revoked_at: Option<u64>,
}

impl Grant {
    /// ⛔⛔ **IS THIS GRANT LIVE FOR AN OPERATION STAMPED HERE?**
    ///
    /// ⚠ **At or before the revoke stamp is still the holder's.** § F-02:
    /// *"in-flight operations from the holder AFTER the revoke Lamport stamp are
    /// rejected."* ▶ An operation minted before the holder could have known about
    /// the revoke is theirs — refusing it would cost them a strike for the speed
    /// of light, and three strikes disconnects them.
    #[must_use]
    fn live_at(&self, stamp: u64) -> bool {
        match self.revoked_at {
            None => true,
            Some(at) => stamp <= at,
        }
    }
}

/// What [`Grants::verdict`] made of an operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// ✅ Nothing about this operation is inside a grant. Ordinary traffic.
    Free,
    /// ✅ Inside a grant, and this author holds it.
    Held,
    /// ⛔ Inside a grant somebody else holds.
    Outside,
    /// ⛔⛔ **A note edit under a track grant**, which cannot be resolved to a
    /// track without an index this crate does not have. See the module header.
    Unscopable,
}

/// ⛔ **Every live grant this machine knows about.**
#[derive(Debug, Clone, Default)]
pub struct Grants {
    /// ⚠ Keyed by track: a track is held by at most one person at a time, and a
    /// map that allowed two would make *"the only writer"* unrepresentable.
    by_track: BTreeMap<TrackId, Grant>,
}

impl Grants {
    /// ⛔ Hand a track over. ⚠ Replaces any existing grant on that track, which
    /// is what *"the only writer"* means.
    pub fn give(&mut self, track: TrackId, holder: PeerId) {
        self.by_track.insert(
            track,
            Grant {
                track,
                holder,
                revoked_at: None,
            },
        );
    }

    /// ⛔⛔ **REVOKE AT A STAMP, NOT AT AN INSTANT.**
    ///
    /// ⚠ The grant is **kept**, with the stamp on it, because an operation the
    /// holder minted before this point is still theirs and must still land.
    /// Deleting the row would refuse it and cost the holder a strike for the
    /// speed of light.
    pub fn revoke(&mut self, track: TrackId, at: u64) {
        if let Some(grant) = self.by_track.get_mut(&track) {
            grant.revoked_at = Some(at);
        }
    }

    /// ⛔⛔ **A PEER WHO HAS GONE HOLDS NOTHING** — § F-02: *"never leave a grant
    /// live after the holder disconnects."*
    ///
    /// ⚠ Without this, everybody leaves and the owner is locked out of their own
    /// project for the rest of the session by somebody who is not there.
    pub fn release_holder(&mut self, holder: &PeerId) {
        self.by_track.retain(|_, grant| &grant.holder != holder);
    }

    /// ⛔ Everything, for when the room closes.
    pub fn clear(&mut self) {
        self.by_track.clear();
    }

    /// What is live, for the panel and for the rail.
    #[must_use]
    pub fn live(&self) -> Vec<Grant> {
        self.by_track
            .values()
            .filter(|grant| grant.revoked_at.is_none())
            .cloned()
            .collect()
    }

    /// ⚠ Who holds this track right now, if anybody. Used to draw the rail.
    #[must_use]
    pub fn holder_of(&self, track: TrackId) -> Option<&PeerId> {
        self.by_track
            .get(&track)
            .filter(|grant| grant.revoked_at.is_none())
            .map(|grant| &grant.holder)
    }

    /// ⛔⛔ **THE ONE QUESTION THE VALIDATOR ASKS.**
    ///
    /// `from` is the channel the operation arrived on — the only identity a room
    /// has. `stamp` is its Lamport stamp, which is what decides an in-flight
    /// write against a revoke.
    ///
    /// ⚠ **Whole-operation, never edit-by-edit.** An operation is one gesture and
    /// one undo step; applying half of it would leave a project in a state no
    /// single action produced.
    #[must_use]
    pub fn verdict(
        &self,
        operation: &Operation,
        from: &PeerId,
        stamp: u64,
        tracks: &dyn TrackLookup,
    ) -> Verdict {
        // ⚠ **Nothing to enforce when this machine has never given anything
        // away.** ▶ A room with no grants must behave exactly as it did before
        // this module existed.
        //
        // ⛔ **A REVOKED GRANT STILL COUNTS.** It is not a deleted one: § F-02
        // requires the holder's later writes to be *rejected*, so the row keeps
        // its force after the stamp. Asking `live()` here would short-circuit to
        // `Free` the moment anything was revoked and hand the holder the track
        // back — the opposite of taking it away.
        if self.by_track.is_empty() {
            return Verdict::Free;
        }

        // ⛔⛔ **A GRANT IS TWO RULES AND ONLY ONE OF THEM IS OBVIOUS.**
        //
        // 1. **Exclusive** — nobody but the holder may write the granted track.
        //    That is § F-02's *"they are the only writer for that scope"*.
        // 2. ⛔ **Confining** — the holder may write **nothing else**. ▶ That is
        //    what *hand a track over* means: they are fixing your bassline, not
        //    gaining a track and keeping the run of the project. § F-02: *"never
        //    let a grant span more than its scope."*
        let confined = self.held_by(from, stamp);
        // ⚠ **Hoisted, because it does not vary across the operation.** ▶ It sat
        // inside the loop below, and `MAX_EDITS` is 1024 — a MIDI-heavy gesture
        // scanned the whole grants table a thousand times for one answer.
        let any_live = self.any_live_at(stamp);

        let mut seen = Verdict::Free;
        for edit in &operation.edits {
            // ⛔ CRPA7: every track the edit touches — for a moved clip, the one
            // it lands on AND the one it leaves. Each has to pass.
            for scope in scopes_of(edit, tracks) {
                match scope {
                    Scope::On(track) => {
                        if !confined.is_empty() {
                            // ⛔ Rule 2 — **any** track they hold, not one of them.
                            if !confined.contains(&track) {
                                return Verdict::Outside;
                            }
                            seen = Verdict::Held;
                            continue;
                        }
                        if let Some(grant) = self.by_track.get(&track) {
                            // ⛔ **TWO REASONS, ONE OUTCOME.**
                            //
                            // ▶ **Rule 1** — the grant is live and this is not
                            // its holder. ⚠ `confined` was `None`, so the
                            // comparison has already been made and cannot be
                            // forgotten here.
                            //
                            // ▶ **Or revoked, and the holder is still writing.**
                            // § F-02: *"in-flight operations from the holder
                            // AFTER the revoke Lamport stamp are rejected."* ⚠ A
                            // revoke is instant and authoritative: the owner may
                            // be editing this track right now, and a late write
                            // from the person they just took it from would
                            // clobber them.
                            if grant.live_at(stamp) || &grant.holder == from {
                                return Verdict::Outside;
                            }
                        }
                    }
                    // ⛔⛔ **AN EDIT THAT CANNOT BE PLACED ON A TRACK.** ▶ A
                    // `MidiSource` is shared across placements, so this could be
                    // inside a grant and there is no way to tell. ⚠ Refused
                    // **and named** rather than silently allowed — owner's
                    // decision, 2026-09-09.
                    //
                    // ⚠ Only while a grant is LIVE at this stamp: once
                    // everything is revoked, ordinary note editing must work
                    // again.
                    Scope::Unresolvable => {
                        if any_live {
                            return Verdict::Unscopable;
                        }
                    }
                    Scope::NotATrack => {
                        // ⚠ A confined holder does not get the project's own
                        // fields either: renaming the song is not inside a track.
                        if !confined.is_empty() {
                            return Verdict::Outside;
                        }
                    }
                }
            }
        }
        seen
    }

    /// ⛔⛔ **EVERY TRACK THIS CHANNEL HOLDS, NOT THE FIRST ONE.**
    ///
    /// ⚠ **This answered `Option<TrackId>` and took `find`** — which over a
    /// `BTreeMap` is the grant with the lowest `TrackId`, a UUID. ▶ `Grants::give`
    /// happily hands one peer two tracks, and the panel offers it: a separate
    /// select per track, every member in each. ⛔ So a holder given Bass and
    /// Drums could write **whichever of the two happened to sort lower**, and the
    /// other came back *"that track is handed over and somebody else is holding
    /// it"* — false, they were holding it. Their machine applied the edit and the
    /// owner's did not: two projects, quietly different, and which track worked
    /// changed from session to session.
    fn held_by(&self, from: &PeerId, stamp: u64) -> BTreeSet<TrackId> {
        self.by_track
            .values()
            .filter(|grant| &grant.holder == from && grant.live_at(stamp))
            .map(|grant| grant.track)
            .collect()
    }

    fn any_live_at(&self, stamp: u64) -> bool {
        self.by_track.values().any(|grant| grant.live_at(stamp))
    }

    /// ⛔⛔ **THE TRACKS A WRITE FROM `from`, STAMPED `stamp`, MAY NOT TOUCH** —
    /// R7-1, the M3 closeout's seventh review round (387.2, 2026-10-31).
    ///
    /// ▶ Every track [`Self::verdict`] answers `Outside` for, for a sender
    /// who holds none at that stamp: one held by somebody else, and one taken
    /// back from this sender. `Sync::admit` hands them to
    /// [`TrackLookup::mend`], which refuses — before it walks the project — a
    /// removal whose mend would write one of them.
    ///
    /// ⚠ **A sender who holds a track is confined**, so every other track is
    /// barred to them as well; those are not listed, because nothing such a
    /// sender sends removes a sample — a sample belongs to no track, and
    /// `verdict` refuses it as it arrives. ⛔ A track left out here is never a
    /// wrong answer, only a slower one: `Sync::admit` still asks the grants of
    /// what the mend made.
    #[must_use]
    pub fn barred(&self, from: &PeerId, stamp: u64) -> BTreeSet<TrackId> {
        self.by_track
            .values()
            // ⚠ Live and somebody else's, or taken back from this sender —
            // never one this sender holds now.
            .filter(|grant| grant.live_at(stamp) != (&grant.holder == from))
            .map(|grant| grant.track)
            .collect()
    }
}

/// ⛔ **How a target relates to a track.**
///
/// ⚠ Three answers rather than `Option<TrackId>`, because *"this is not about a
/// track"* and *"this is about a track and I cannot tell which"* are opposite
/// verdicts and an `Option` would collapse them into one.
enum Scope {
    /// ✅ This edit is about exactly this track.
    On(TrackId),
    /// ⛔ It could be about a granted track and there is no way to know.
    Unresolvable,
    /// ✅ It is not about a track at all — the project's name, a kata, a branch.
    NotATrack,
}

impl Grants {
    /// ⛔ **Which track one edit is about**, for the owner lock.
    ///
    /// ⚠ `None` when the edit is not about a track *or* cannot be resolved to
    /// one. ▶ The local guard is deliberately narrower than the peer check: a
    /// producer editing their own MIDI pattern must not be stopped because they
    /// handed a different track away, and unlike a peer's operation this one
    /// cannot be forged.
    #[must_use]
    pub fn track_of_edit(&self, target: &Target, tracks: &dyn TrackLookup) -> Option<TrackId> {
        match track_of(target, tracks) {
            Scope::On(track) => Some(track),
            Scope::Unresolvable | Scope::NotATrack => None,
        }
    }

    /// ⛔⛔ **Every track one edit touches, for the owner lock** — CRPA7.
    ///
    /// ▶ [`Self::track_of_edit`] takes a TARGET, so for a whole-clip write it can
    /// only answer the track the clip sits on now — and the owner lock had the
    /// same hole the peer check had: a producer dragging a clip INTO a track they
    /// had handed away was scoped by the track it left. ⚠ This takes the edit,
    /// and for a moved clip answers the track it lands on as well; the owner
    /// lock must refuse if ANY of them is held.
    #[must_use]
    pub fn tracks_of_edit(&self, edit: &Edit, tracks: &dyn TrackLookup) -> Vec<TrackId> {
        scopes_of(edit, tracks)
            .into_iter()
            .filter_map(|scope| match scope {
                Scope::On(track) => Some(track),
                Scope::Unresolvable | Scope::NotATrack => None,
            })
            .collect()
    }
}

/// ⛔ **Something that can say which track a clip sits on.**
///
/// ⚠ A trait rather than `&Project` so `Sync` keeps knowing nothing about the
/// project model — and so a gate can hand it a two-line map instead of building
/// an arrangement.
pub trait TrackLookup {
    /// The track a clip is on, or `None` if this machine has never seen it.
    fn track_of_clip(&self, clip: ClipId) -> Option<TrackId>;

    /// ⛔⛔ **What stands at a target on this machine now** — CRPA8.
    ///
    /// ▶ `Sync::admit` rebases an incoming whole-entity write onto the fields a
    /// newer write has already decided, and it needs this machine's values for
    /// them. ⚠ **A provided method on this trait, deliberately**:
    /// `sync::Permissions` is built by struct literal in the application, so a
    /// new field there would break the seam, while the project is already
    /// handed in here as `tracks`. ▶ A lookup that knows no project answers
    /// `None`, and the incoming write lands as it was sent.
    fn current(&self, _target: &Target) -> Option<Value> {
        None
    }

    /// ⛔⛔ **Whether something stands at a target on this machine now** —
    /// R5A-4, the M3 closeout's fifth review round (387.2, 2026-10-31).
    ///
    /// ▶ `Sync::lands` asks it of every edit: whether an entity the edit sits
    /// inside has been removed here, and whether an entity's own edit finds it.
    /// ⚠ It asked [`Self::current`], which hands the value over — so every note
    /// edit copied its whole part, and every knob, field or slots edit its
    /// whole track, plugin blobs and all, once per edit. ⛔ A question of
    /// existence copies nothing. ▶ A lookup that knows no project answers
    /// `None`, which every caller reads as [`Self::current`]'s `None`.
    fn holds(&self, _target: &Target) -> Option<bool> {
        None
    }

    /// ⛔⛔ **Whether this machine's project would take the operation** — S1,
    /// review of 2026-09-25 (items 1 and 8).
    ///
    /// ▶ `Sync::admit` asks this BEFORE it records an operation as written, so
    /// one the project will refuse decides no last-writer-wins race and grows
    /// no table. ⚠ A provided method for the reason [`Self::current`] is one;
    /// a lookup that knows no project answers yes, and the caller's own
    /// `apply` is then the only judge — exactly as before.
    ///
    /// # Errors
    /// The refusal `Project::apply` would give.
    fn admissible(&self, _operation: &Operation) -> Result<(), crate::project::ApplyError> {
        Ok(())
    }

    /// ⛔⛔ **A PEER'S OPERATION, MENDED TO WHAT THIS MACHINE CAN HOLD** —
    /// F2-6, the M3 review's second round (2026-10-31; decided: repair, don't
    /// refuse).
    ///
    /// ▶ `Sync::admit` calls this — the one door only a peer's edit comes
    /// through — after the rebase and before [`Self::admissible`]. ⚠ A
    /// provided method for the reason [`Self::current`] is one; a lookup that
    /// knows no project mends nothing. See `Project::mend_slots` for what is
    /// mended and why a producer's own gesture never is.
    ///
    /// ⛔⛔ **And never refused for its size** — R5A-2, the M3 closeout's
    /// fifth review round (387.2, 2026-10-31). ▶ S-1 stopped the mend at
    /// `MAX_EDITS`, and what a mend adds is a function of what THIS machine
    /// holds: the same removal landed where the drum machines playing it had
    /// not arrived yet, and was refused where they had — two songs, for good.
    /// ⚠ It adds at most one edit per stock device here and costs one walk of
    /// the project (`Project::mend_slots`), so it always finishes; the edits it
    /// added are named in [`Operation::mended`], which last-writer-wins skips
    /// (R5A-3).
    ///
    /// ⛔⛔ **And asked of the project BEFORE that walk** — R6A-1, the M3
    /// closeout's sixth review round. ▶ A removal refused by any other edit
    /// was mended in full first, and then refused — which is no strike, so a
    /// peer could send it again and again at the cost of a walk of the
    /// project. ⚠ An operation the project would refuse for anything the walk
    /// does not mend is refused here, with the refusal `Self::admissible` would
    /// give, and nothing walked. Answers what the mend could not mend.
    ///
    /// ⛔⛔ **And a write to a track the sender may not touch is found before
    /// it too** — R7-1, the closeout's seventh review round. ▶ A removal is
    /// about no track, so a grant let it in; the mend then wrote a device
    /// playing it on a track this machine had handed to somebody else, and
    /// `Sync::admit` refused the mended operation as outside the sender's
    /// scope — after the walk, and no strike. `barred` is
    /// [`Grants::barred`]: when a stock device on one of those tracks plays a
    /// sample the operation removes, this answers [`Mend::Barred`] and walks
    /// nothing.
    ///
    /// # Errors
    /// The refusal `Project::apply` would give, for something no mend changes.
    fn mend(
        &self,
        _operation: &mut Operation,
        _barred: &BTreeSet<TrackId>,
    ) -> Result<Mend, crate::project::ApplyError> {
        Ok(Mend::Whole)
    }
}

/// ⛔⛔ **WHAT [`TrackLookup::mend`] LEFT AS IT WAS SENT** — R6A-1, the M3
/// closeout's sixth review round (387.2, 2026-10-31).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mend {
    /// Nothing: every slot the operation leaves playing a sample it removes is
    /// emptied.
    Whole,
    /// ⚠ **A device — or the master chain — playing a sample the operation
    /// removes is written by the sender again AFTER the removal.** Mended, it
    /// would be written twice in one operation, so it is left, and the project
    /// refuses the removal. ⛔ No gesture of this build sends that shape: an
    /// assignment's undo writes the slots back BEFORE the sample goes — so
    /// `Sync::admit` counts the refusal a strike, not a no that is free to
    /// send again after a walk of the project.
    LeftForALaterWrite,
    /// ⛔ **Nothing mended: a stock device on a track the sender may not write
    /// plays a sample the operation removes** — R7-1, the closeout's seventh
    /// review round. Mended, that device's slots would be written for the
    /// sender, and `Sync::admit` would refuse the mended operation as outside
    /// their scope — after a walk of the project, and no strike, so free to
    /// send again. ⚠ Answered after the project's own check and before the
    /// walk, so the operation is refused exactly as it was: by the project
    /// first, then by the grant.
    Barred,
}

/// ⛔⛔ **EVERY TRACK ONE EDIT TOUCHES** — CRPA7, RC review of 2026-09-24.
///
/// ▶ A whole-clip write is how a clip MOVES between tracks, and the track it
/// lands on is in its own `after`. ⚠ `track_of` answered only the track the
/// clip sits on now, so a clip dragged INTO a handed-over track by somebody else
/// was scoped by the track it left; a confined holder dragging one OUT to a
/// track they do not hold was `Held`; and a holder could not place a NEW clip on
/// their own track at all — this machine had never seen it, so the edit was
/// `Unscopable`. ⛔ So a whole-clip write names both: the track in its `after`,
/// and — when this machine knows the clip — the track it sits on now.
fn scopes_of(edit: &Edit, tracks: &dyn TrackLookup) -> Vec<Scope> {
    match (&edit.target, &edit.after) {
        (Target::Clip { id }, Value::Clip(clip)) => {
            let mut scopes = vec![Scope::On(clip.track_id)];
            if let Some(here) = tracks.track_of_clip(*id) {
                if here != clip.track_id {
                    scopes.push(Scope::On(here));
                }
            }
            scopes
        }
        (target, _) => vec![track_of(target, tracks)],
    }
}

fn track_of(target: &Target, tracks: &dyn TrackLookup) -> Scope {
    match target {
        Target::Track { id } | Target::TrackField { id, .. } => Scope::On(*id),
        Target::DrumLane { track, .. }
        | Target::Automation { track, .. }
        | Target::DeviceParam { track, .. }
        | Target::DeviceParams { track, .. }
        | Target::DeviceState { track, .. }
        | Target::DeviceSamples { track, .. } => Scope::On(*track),

        // ⚠ **A clip DOES resolve** — `Clip::track_id` is on the clip itself, so
        // this is a map lookup rather than a scan. ▶ An unknown clip is
        // unresolvable rather than free: a peer naming a clip this machine has
        // never seen must not thereby escape a grant. ⚠ A whole-clip write
        // carrying the clip is resolved by `scopes_of` before it reaches here.
        Target::Clip { id } | Target::ClipField { id, .. } => match tracks.track_of_clip(*id) {
            Some(track) => Scope::On(track),
            None => Scope::Unresolvable,
        },

        // ⛔ Keyed by `MidiSourceId`, which is shared across placements.
        Target::MidiSource { .. }
        | Target::MidiSourceField { .. }
        | Target::CcLane { .. }
        | Target::Note { .. }
        | Target::NoteField { .. } => Scope::Unresolvable,

        Target::ProjectField { .. }
        | Target::AudioSource { .. }
        | Target::Branch { .. }
        | Target::Kata { .. }
        // ⛔ **A pattern spans tracks and belongs to none.** ▶ A grant is *"this
        // track is mine"*, and a rack that names six of them cannot be scoped to
        // one — so a pattern edit is not a track edit and a grant does not gate
        // it. ⚠ Deliberate: two producers building two patterns over the same
        // tracks are not in conflict, and making them contend would be the
        // performance surface's rule leaking into the writing one.
        | Target::Pattern { .. }
        | Target::Lyrics { .. }
        // ⛔ TASK-437S: an arrangement spans every track and belongs to none —
        // switching the room's timeline is not inside a track somebody holds.
        | Target::Arrangement { .. }
        | Target::ArrangementName { .. }
        // ⛔ **The room's battle belongs to no track** — CRB5. ⚠ So a confined
        // holder cannot open or close one: running the room is not inside the
        // track they were handed.
        | Target::Battle => Scope::NotATrack,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::{AuthorId, DeviceId};
    use crate::op::OpKind;

    /// A machine that has never seen a clip — a mend writes no clip.
    struct NoClips;

    impl TrackLookup for NoClips {
        fn track_of_clip(&self, _clip: ClipId) -> Option<TrackId> {
            None
        }
    }

    /// One device's slots on `track`, emptied — the write a mend makes —
    /// stamped `stamp`.
    fn a_mends_write(track: TrackId, stamp: u64) -> Operation {
        let emptied = Edit::new(
            Target::DeviceSamples {
                track,
                device: DeviceId::new(),
            },
            Value::Absent,
            Value::Samples(Vec::new()),
        );
        Operation::new(AuthorId::new(), stamp, OpKind::EditTrack, vec![emptied], 0)
    }

    /// ⛔⛔ **R7-1 — THE TRACKS `barred` NAMES ARE THE ONES `verdict` REFUSES A
    /// MEND'S WRITE TO.**
    ///
    /// ▶ `Sync::admit` hands them to the mend, which refuses — before its
    /// walk — a removal that would write one of them. ⚠ A track named that
    /// `verdict` lets through would refuse a removal that lands; one `verdict`
    /// refuses and `barred` leaves out costs a walk. ⛔ For a sender who holds
    /// nothing they are the same tracks; for one who holds a track, a subset.
    #[test]
    fn the_barred_tracks_are_the_ones_the_verdict_refuses() {
        let (theirs, taken_back, revoked, free) = (
            TrackId::new(),
            TrackId::new(),
            TrackId::new(),
            TrackId::new(),
        );
        let (me, them) = (PeerId::new("me"), PeerId::new("them"));
        let mut grants = Grants::default();
        grants.give(theirs, them.clone());
        grants.give(taken_back, me.clone());
        grants.revoke(taken_back, 5);
        grants.give(revoked, them);
        grants.revoke(revoked, 5);

        // ⚠ After both revokes: `me` holds nothing.
        let barred = grants.barred(&me, 9);
        for track in [theirs, taken_back, revoked, free] {
            let refused = grants.verdict(&a_mends_write(track, 9), &me, 9, &NoClips);
            assert_eq!(
                barred.contains(&track),
                refused == Verdict::Outside,
                "⛔⛔ `barred` and `verdict` disagree about a track for a sender who holds \
                 nothing (verdict {refused:?})"
            );
        }

        // ⚠ Before them: `me` holds `taken_back`, and is confined to it.
        let barred = grants.barred(&me, 5);
        assert!(
            !barred.is_empty()
                && barred.iter().all(|track| {
                    grants.verdict(&a_mends_write(*track, 5), &me, 5, &NoClips) == Verdict::Outside
                }),
            "⛔⛔ `barred` names a track a confined sender may write: {barred:?}"
        );
        assert!(
            !barred.contains(&taken_back),
            "⛔⛔ `barred` names the track the sender holds"
        );
    }
}
