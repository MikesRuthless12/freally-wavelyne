//! ⛔⛔ **PEER-RELAYED SIGNALLING — TASK-102, and it is what makes a room bigger
//! than two.**
//!
//! ▶ **`build-prompts-guide.md` § F-07:** *"Once two peers hold a data channel,
//! that channel relays signalling for peers three and four. A four-person room
//! therefore costs **one paste per joiner**, not six exchanges."*
//!
//! # ⛔ What the arithmetic in that sentence actually is
//!
//! Four peers in a mesh is **six** pairwise connections: AB, AC, AD, BC, BD, CD.
//! Negotiating each one by copy-paste is six exchanges, which is not a feature
//! anybody would use. ▶ With a relay it is **three** — one per joiner, each with
//! the host — and the other three links are negotiated over channels that
//! already exist. `the_fourth_peer_costs_one_paste` is that claim as a test.
//!
//! | Peers | Pairs in the mesh | Pastes, relayed |
//! |---|---|---|
//! | 2 | 1 | 1 |
//! | 3 | 3 | 2 |
//! | 4 | 6 | 3 |
//!
//! # ⛔⛔ WHY A STRANGER'S SIGNALLING IS PARSED HERE AND NOT IN THE APPLICATION
//!
//! ⚠ **The same argument [`crate::code`] makes, and it is not weaker for the
//! second case.** A relayed envelope arrives from a peer nobody authenticated,
//! over a channel the host is forwarding on their behalf — so peer C can put
//! bytes in front of peer B's parser without B ever having agreed to hear from
//! C. ▶ That is the most reachable untrusted parser in the product, and a
//! sidecar that dies of it is a reconnect rather than a producer's lost session.
//!
//! ⛔ **So membership lives in the webview and parsing lives here**, and the
//! split is deliberate: the `RTCPeerConnection`s are objects only the page can
//! hold, but *deciding whether a run of bytes is an envelope at all* is the part
//! that must not run beside the audio engine.
//!
//! # ⚠ Why a line format and not JSON
//!
//! ⛔ **Because the body is an SDP, and an SDP is already newline-delimited text
//! that must survive verbatim.** Putting it through a JSON string means escaping
//! every `\r\n` on the way in and unescaping on the way out — two more places to
//! get a byte wrong, in the one field where a wrong byte is a connection that
//! forms and carries nothing.
//!
//! ▶ It also keeps `serde_json` out of the sidecar. This crate already carries
//! an MP3 encoder and an Opus codec for MixSir; a JSON parser reachable from the
//! most hostile input in the product is a dependency worth not having when four
//! `split` calls do the job with a bound on each field.
//!
//! ```text
//!   OSCILLATER1\n<from>\n<to>\n<kind>\n<body>
//! ```
//!
//! ⚠ **The body is "everything after the fourth newline"**, so it is never
//! re-joined, re-split or re-escaped — it comes out of the parser as the exact
//! bytes that went in. [`the_body_survives_verbatim`] holds that against a real
//! SDP with CRLF line endings in it.

/// ⛔ **The format tag every envelope carries**, for the same reason a room code
/// carries one: an envelope from a newer Wavelyne is refused with a sentence rather
/// than half-understood.
pub const TAG: &str = "OSCILLATER1";

/// ⛔ **The largest body this will carry or accept.**
///
/// ⚠ **Four times what a room code may hold, and deliberately not the same
/// number.** [`crate::code::MAX_PLAIN_BYTES`] is 64 KiB because a code is a
/// string a person pastes into a chat window; this is a data channel, and the
/// largest thing that crosses it is not an SDP but a **project operation**.
/// ▶ A marquee drag over four hundred notes is one operation with four hundred
/// edits, which does not fit in 64 KiB — so a bound sized for an SDP would have
/// meant the largest real gesture in the product silently never reaching a peer.
///
/// ⚠ An SDP still fits several times over, which is all the code path needs.
///
/// ⛔⛔ **AND `wavelyne_project::sync::MAX_MESSAGE_BYTES` MIRRORS IT EXACTLY.** ⚠ That
/// crate cannot depend on this one — the application links it and this one
/// carries an MP3 encoder and an Opus codec — so the number is written down in
/// both, the way `src-tauri/src/room.rs` mirrors the frame kinds. ▶ When they
/// disagreed, an operation between the two ceilings was published, queued,
/// carried across two IPC hops and refused here: the edit stood locally, reached
/// nobody, and nothing said so.
pub const MAX_BODY_BYTES: usize = 256 * 1024;

/// ⛔ **The longest envelope this will even look at**, derived rather than
/// chosen — see [`crate::code::MAX_CODE_CHARS`] for why the two must be worked
/// out from the format and not picked beside it.
pub const MAX_ENVELOPE_BYTES: usize =
    TAG.len() + 1 + PEER_ID_CHARS + 1 + PEER_ID_CHARS + 1 + LONGEST_KIND + 1 + MAX_BODY_BYTES;

/// ⛔ **How long a peer id is, exactly.** Not a maximum — an exact length, so a
/// short id and a long one are both refused by the same check.
pub const PEER_ID_CHARS: usize = 16;

/// The address that means *everyone else in the room*.
pub const EVERYONE: &str = "*";

/// ⚠ The longest [`Kind`] name, so [`MAX_ENVELOPE_BYTES`] is exact.
const LONGEST_KIND: usize = 8;

/// ⛔ **What one relayed envelope is for.**
///
/// ⚠ **A closed set, and that is the point.** A `kind` that arrived as a free
/// string would put an unknown verb in front of the page's dispatcher; here an
/// unrecognised one is [`RelayError::UnknownKind`] before anything downstream
/// sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// ⛔ *I have joined; this is who I am.* Broadcast, body is the handle.
    ///
    /// ⚠ **The handle is user-typed and unverified**, and TASK-105's roster is
    /// required to never imply otherwise.
    Hello,
    /// *Here is my offer for you.* Body is the SDP, addressed to one peer.
    Offer,
    /// *Here is my answer to your offer.* Body is the SDP.
    Answer,
    /// *I am leaving.* Broadcast, body empty.
    Bye,
    /// ⛔ *These are the members I already hold.* The host's answer to a
    /// [`Kind::Hello`], and the thing that starts the relayed half.
    ///
    /// ⚠ Body is the joiner's peer ids, one per line — which is what tells a
    /// new peer whom to offer to without anybody pasting anything.
    Roster,
    /// Text chat — TASK-107. Broadcast, body is the message.
    Chat,
    /// ⛔ **Where a peer's pointer is** — TASK-105's live cursors. Broadcast,
    /// body is `x,y` as fractions of the timeline.
    ///
    /// ⚠ **Fractions, not pixels, and that is not a detail.** Two producers
    /// on differently sized windows at different zooms share no pixel
    /// coordinate; what they share is a position in the arrangement. ▶ A
    /// cursor sent in pixels lands somewhere else on every screen, which is
    /// worse than no cursor because it looks like it means something.
    Cursor,
    /// ⛔⛔ **ONE PIECE OF A PROJECT** — TASK-106A. Addressed to one peer, body
    /// is `id`, `index`, `count`, then the piece — one per line, the piece being
    /// everything after the third newline.
    ///
    /// ⛔⛔ **A PROJECT DOES NOT FIT IN AN ENVELOPE, AND THAT IS THE WHOLE
    /// REASON THIS KIND EXISTS.** [`MAX_BODY_BYTES`] is 256 KiB — sized for the
    /// largest *gesture* — and a real arrangement is megabytes. ▶ So a snapshot
    /// is cut into pieces and put back together by the receiver, which is the
    /// only mechanism in this protocol that holds state between envelopes.
    ///
    /// ⚠ **Direct only**, like everything else that asserts something about its
    /// sender: a joiner takes a project from the peer they pasted with, and
    /// relaying one would let any member replace anybody's song.
    Snapshot,
    /// ⛔⛔ **WHICH SAMPLE PACKS THIS PEER HOLDS, AS DIGESTS** — TASK-106C.
    /// Broadcast, body is one line per pack.
    ///
    /// ▶ **Owner, 2026-09-07:** *"put a symbol next to the sample packs that
    /// both of them own that are the same"*. Two producers compare digests and
    /// each learns which of their own folders the other also holds, byte for
    /// byte.
    ///
    /// ⛔⛔ **DIGESTS, NEVER LISTINGS, AND THAT IS A DELIBERATE LIMIT.** A
    /// pack's file names are the vendor's work and a roster of them is most of
    /// what a catalogue is worth; two 64-character hashes say *the same* or *not
    /// the same* and disclose neither what is in the folder nor where it sits.
    ///
    /// ⚠ **It marks and never moves.** Nothing in this protocol sends a sample,
    /// and a match is not a licence to — see `wavelyne_explorer::pack`.
    Packs,
    /// ⛔⛔ **ONE PIECE OF A TAKE THIS PEER RECORDED** — TASK-106D. Addressed to
    /// one peer, body is `source id`, `index`, `count`, then the piece — the
    /// same four-field shape [`Kind::Snapshot`] uses, and for the same reason.
    ///
    /// ⛔⛔ **THIS IS THE ONE KIND THAT CARRIES AUDIO, AND IT IS THE ONLY ONE
    /// THAT EVER WILL.** ▶ **Owner, 2026-09-07:** a room sends the *reference*
    /// to a sample and never the sample — except for a take the sending machine
    /// recorded itself, which is the one thing a producer unambiguously owns.
    /// A bought pack has no route out of a room at all, and the
    /// download-on-hash-match idea was refused in writing because byte-identical
    /// is what piracy produces.
    ///
    /// ⚠ **Direct only, and that matters more here than anywhere else.** The
    /// body asserts *"I recorded this"*, which is a claim about its sender, so
    /// it has to come from that sender — relaying one would let any member of a
    /// room push audio onto anybody's disk in a third peer's name. See
    /// [`Self::relayable`].
    Take,
    /// ⛔⛔ **A PROJECT OPERATION** — TASK-106. Broadcast, body is the operation
    /// as JSON.
    ///
    /// ⚠ **This envelope carries it and does not read it.** What an operation
    /// *is* belongs to `wavelyne_project::sync`, which the application links and
    /// this sidecar does not — the relay's job is to prove the envelope is one
    /// and route it. ▶ Two crates parsing the same bytes would be two places for
    /// the bound to differ.
    Op,
    /// ⛔⛔ **WHICH AUTHOR THIS PEER IS** — CRB5, RC review of 2026-09-24.
    /// Addressed to one peer, body is the sender's `AuthorId`.
    ///
    /// ▶ A Kumite battle seats AUTHORS, because it is project state every
    /// machine holds and a channel id is only one machine's name for somebody.
    /// ⚠ The only way a channel's author was ever learned was its first
    /// operation, so a host could not seat anybody who had joined and not yet
    /// edited — which is everybody, at the moment a battle starts.
    ///
    /// ⛔ **Direct only**, like everything else that asserts something about its
    /// sender: it binds the channel it arrives on, exactly as a first operation
    /// does (`wavelyne_project::sync::Sync::introduce`), and relaying one would
    /// let any member say who somebody else is.
    Author,
}

impl Kind {
    /// Every kind, so a test can sweep them and a `match` cannot go stale.
    pub const ALL: [Self; 12] = [
        Self::Hello,
        Self::Offer,
        Self::Answer,
        Self::Bye,
        Self::Roster,
        Self::Chat,
        Self::Cursor,
        Self::Op,
        Self::Snapshot,
        Self::Packs,
        Self::Take,
        Self::Author,
    ];

    /// Its name on the wire.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Hello => "hello",
            Self::Offer => "offer",
            Self::Answer => "answer",
            Self::Bye => "bye",
            Self::Roster => "roster",
            Self::Chat => "chat",
            Self::Cursor => "cursor",
            Self::Op => "op",
            Self::Snapshot => "snapshot",
            Self::Packs => "packs",
            Self::Take => "take",
            Self::Author => "author",
        }
    }

    /// Which kind a name is, or `None`.
    ///
    /// ⚠ **`None` rather than a default**, for the reason
    /// [`crate::ipc::Kind::from_byte`] gives: a verb this build does not know
    /// came from a Wavelyne that is not this one, and guessing is how a protocol
    /// quietly does the wrong thing.
    ///
    /// ⚠ **Named `from_name` and not `from_str`**, which is what it was: clippy
    /// is right that an inherent `from_str` reads as `std::str::FromStr` and is
    /// not one — a caller who wrote `"offer".parse()` would get a different
    /// function, or none.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == name)
    }

    /// ⛔ **Where this kind may be pointed.**
    ///
    /// ⚠ **Checked, not assumed.** An `offer` broadcast to everyone would have
    /// every member answer it and the joiner would hold three connections where
    /// it wanted one; a `bye` addressed to one peer would leave the rest of the
    /// room showing somebody who has gone.
    #[must_use]
    pub const fn routing(self) -> Routing {
        match self {
            // ⛔⛔ **`hello` IS THE ONE THAT GOES BOTH WAYS, AND IT HAS TO.**
            //
            // ⚠ Broadcast on joining, so a room learns a peer has arrived.
            // ▶ **Addressed, when a single relayed link comes up** — the peer at
            // the other end of it is the only one who has not already heard the
            // broadcast, and greeting the whole room again for each of the six
            // links in a four-peer mesh turned 39 messages into 73. The
            // restriction that forced that was this function's first draft
            // saying `hello` must be a broadcast.
            Self::Hello => Routing::Either,
            Self::Bye | Self::Chat | Self::Cursor | Self::Op | Self::Packs => Routing::Room,
            Self::Offer
            | Self::Answer
            | Self::Roster
            | Self::Snapshot
            | Self::Take
            | Self::Author => Routing::Peer,
        }
    }
}

impl Kind {
    /// ⛔⛔ **WHETHER THIS KIND MAY ARRIVE FROM SOMEBODY OTHER THAN THE PEER THAT
    /// HANDED IT OVER.**
    ///
    /// ⛔⛔ **NOTHING BOUND `from` TO THE CHANNEL, AND FOUR THINGS FELL OUT OF
    /// IT** — found by the Phase 9 security review. `parse` checks `from` for
    /// *shape* and that it is not the reader's own id, and nothing compared it
    /// to `via`. So any peer could put any other peer's id on an envelope:
    ///
    /// | `bye` | **evict anybody from anybody** — `Room.forget` closes the connection |
    /// | `hello` | rename another peer in the roster to a string of your choosing |
    /// | `chat` | say something as somebody else, in their colour |
    /// | `op` | three malformed operations carrying a victim's id and the victim is dropped |
    ///
    /// ▶ **The fix is structural: a kind that asserts something about its sender
    /// must come FROM that sender.** There is no signature to check here and
    /// there never will be — a room has no accounts — so the channel a message
    /// arrived on is the only identity that exists, and these four kinds are now
    /// required to use it.
    ///
    /// ⚠ **The three that stay relayable are the three that have to be**:
    /// `offer` and `answer` are how two peers who cannot reach each other get
    /// introduced, and `roster` is what starts that. ⛔ `hello` is relayable
    /// too — discovery would not work without it — but a relayed one may only
    /// introduce a peer this machine does **not** already hold, so it cannot
    /// rename anybody. See `Room.act`.
    ///
    /// ⚠ **And it fixes a duplicate.** In a full mesh every broadcast arrived
    /// twice: once directly and once forwarded. Requiring `chat` and `cursor` to
    /// be direct removes the second copy as well as the impersonation.
    #[must_use]
    pub const fn relayable(self) -> bool {
        match self {
            Self::Offer | Self::Answer | Self::Hello => true,
            // ⛔ `roster` says whom its SENDER holds, and it goes out only over the sender's
            // own channel to a peer just held (`relay.ts` `sayTo`), so a relayed one is
            // somebody else speaking for it (Gemini's review, S-16).
            // ⛔ `packs` asserts *"these are the packs I hold"*, which is a claim
            // about its sender — so, like `chat` and `cursor`, it must come FROM
            // that sender and is never forwarded.
            // ⛔⛔ `take` carries AUDIO and asserts *"I recorded this"*. A
            // relayed one would let any member of a room push bytes onto
            // anybody's disk in a third peer's name — TASK-106D.
            Self::Roster
            | Self::Bye
            | Self::Chat
            | Self::Cursor
            | Self::Op
            | Self::Snapshot
            | Self::Packs
            | Self::Take
            // ⛔ `author` asserts *"this is who I am"* — CRB5. See `Kind::Author`.
            | Self::Author => false,
        }
    }
}

/// ⛔ Where a [`Kind`] may be pointed. See [`Kind::routing`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Routing {
    /// Only to [`EVERYONE`].
    Room,
    /// Only to one peer.
    Peer,
    /// ⚠ Either — and `hello` is the only one, for the reason given above.
    Either,
}

/// ⛔ **Why an envelope was refused — one variant per sentence.**
///
/// ⚠ Every one of these is a *peer* being wrong, not this machine, so none of
/// them is a reason to tear anything down on its own. ▶ TASK-106's rule —
/// *"three malformed messages disconnects them"* — is a count kept by the
/// caller, and it can only keep it because these are distinguishable from a
/// pipe failure.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RelayError {
    /// Nothing arrived.
    #[error("that envelope is empty")]
    Empty,
    /// ⛔ Longer than [`MAX_ENVELOPE_BYTES`], refused before it is split.
    #[error("that envelope is {got} bytes and the most a relay carries is {max}")]
    TooLarge {
        /// What arrived.
        got: usize,
        /// What is allowed.
        max: usize,
    },
    /// It does not begin with [`TAG`].
    #[error("that is not a Wavelyne relay envelope")]
    NotAnEnvelope,
    /// ⚠ Fewer than the five parts the format has.
    #[error("that envelope is missing its {0}")]
    Missing(&'static str),
    /// ⛔ A `from` or `to` that is not [`PEER_ID_CHARS`] of lowercase hex.
    #[error("`{0}` is not a peer id")]
    NotAPeerId(String),
    /// A verb this build does not know.
    #[error("`{0}` is not something a peer can ask for")]
    UnknownKind(String),
    /// ⛔ A body longer than [`MAX_BODY_BYTES`].
    #[error("that envelope's body is {got} bytes and the most one carries is {max}")]
    BodyTooLarge {
        /// What arrived.
        got: usize,
        /// What is allowed.
        max: usize,
    },
    /// ⛔⛔ **Addressed to one peer when it must go to the room, or the reverse.**
    #[error("a `{kind}` cannot be addressed to `{to}`")]
    WrongAddress {
        /// The verb.
        kind: &'static str,
        /// Where it was pointed.
        to: String,
    },
    /// ⚠ A peer claiming to be the peer reading it.
    #[error("an envelope cannot come from the peer receiving it")]
    FromSelf,
}

/// ⛔ **One relayed message, after it has been proved to be one.**
///
/// ⚠ **Owned rather than borrowed**, because it crosses the pipe: the buffer it
/// was parsed out of is reused by [`crate::ipc::read_frame`] on the very next
/// frame, and a borrow would be a lifetime tied to a buffer with a different
/// message in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Envelope {
    /// Who sent it.
    pub from: String,
    /// Who it is for, or [`EVERYONE`].
    pub to: String,
    /// What it is for.
    pub kind: Kind,
    /// ⛔ **The payload, byte for byte as it was sent.** See the module note.
    pub body: String,
}

impl Envelope {
    /// ⛔ **Writes one, ready to put on a data channel.**
    ///
    /// # Errors
    /// The same checks [`parse`] makes, so a message this build would refuse to
    /// read is a message it refuses to send. ⚠ That symmetry is deliberate:
    /// `the_encoder_only_makes_envelopes_the_parser_accepts` is what stops the
    /// two drifting, the way `code.rs`'s two bounds once did.
    pub fn write(&self) -> Result<String, RelayError> {
        check_peer_id(&self.from)?;
        check_address(&self.to)?;
        check_routing(self.kind, &self.to)?;
        if self.body.len() > MAX_BODY_BYTES {
            return Err(RelayError::BodyTooLarge {
                got: self.body.len(),
                max: MAX_BODY_BYTES,
            });
        }
        Ok(format!(
            "{TAG}\n{}\n{}\n{}\n{}",
            self.from,
            self.to,
            self.kind.as_str(),
            self.body
        ))
    }

    /// Whether this went to the room rather than to one peer.
    #[must_use]
    pub fn is_broadcast(&self) -> bool {
        self.to == EVERYONE
    }

    /// ⛔⛔ **WHETHER THIS MACHINE SHOULD FORWARD IT, AND TO WHOM.**
    ///
    /// ▶ This is the relay, and it is four lines because the hard part was
    /// deciding what they are. `me` is the peer reading; `members` is everyone
    /// this machine holds a direct channel to.
    ///
    /// ⚠ **A peer only ever forwards what is not for it.** An envelope addressed
    /// to this machine is consumed here; one addressed elsewhere is passed on
    /// **only to that one peer**, never re-broadcast — a mesh that re-broadcast
    /// point-to-point traffic would deliver every offer to everybody and, with a
    /// cycle in it, would do so forever.
    ///
    /// ⛔⛔ **A BROADCAST TRAVELS EXACTLY ONE HOP, AND THAT RULE IS STRUCTURAL.**
    ///
    /// `via` is the peer that handed this over — transport knowledge the
    /// envelope itself does not carry, and the reason it is a parameter.
    ///
    /// ⛔ **Only a peer that heard a broadcast from its originator repeats it.**
    /// Everyone else consumes it and stops. ⚠ **The first draft of this excluded
    /// `from` and `me` from the forward list and called that enough — and
    /// `the_relay_does_not_loop` failed on the first run.** In a full mesh every
    /// member holds a channel to the originator, so "not the sender, not me"
    /// still leaves every peer forwarding to every other peer, for ever. ▶ The
    /// exclusion bounds the *fan-out* of one hop; it cannot bound the number of
    /// hops, and only the second of those is the loop.
    ///
    /// ⚠ **A hop count would also have worked and is worse**: a TTL is a number
    /// a hostile peer sets, so it would have to be re-derived on arrival, which
    /// is this rule with extra steps.
    #[must_use]
    pub fn route<'a>(&self, me: &str, members: &'a [String], via: &str) -> Route<'a> {
        // ⛔⛔ **A KIND THAT ASSERTS SOMETHING ABOUT ITS SENDER MUST COME FROM
        // THAT SENDER.** See [`Kind::relayable`] for the four things that fell
        // out of not checking this.
        if !self.kind.relayable() {
            if via != self.from {
                return Route::Forged;
            }
            // ⛔⛔ **AND IT IS NOT PASSED ON EITHER — WHICH IS WHAT STOPS EVERY
            // BROADCAST ARRIVING TWO OR THREE TIMES.**
            //
            // ⚠ **The one-hop rule bounds hops, not copies.** In a full mesh a
            // peer receives every broadcast once directly *and* once forwarded
            // by each other member — `the_relay_does_not_loop` asserts nine
            // deliveries for four peers, which is three per receiver, and
            // nothing downstream de-duplicated. ▶ So a chat line appeared three
            // times, and a peer's operation was applied, logged and journalled
            // three times: `Sync` supersedes on a *newer* stamp and an identical
            // one is not newer, so every copy came back `Apply`.
            //
            // ⛔ Forwarding these was also what would have made the check above
            // strike an honest peer, since a legitimate forward has
            // `via != from` by construction.
            //
            // ⚠ **The cost, stated:** a peer who does not yet hold the sender
            // misses the message. That is only true mid-join — in a formed mesh
            // everybody holds everybody — and a missed chat line is better than
            // three copies of every line.
            //
            // ⛔ **And one addressed to somebody else is nobody's here** (Gemini's review, B-11).
            // An honest peer sends an addressed kind over its recipient's own channel, so one
            // handed to this machine for another was sent wrong or on purpose: a strike against
            // its sender, never acted on as this machine's own.
            if !self.is_broadcast() && self.to != me {
                return Route::Forged;
            }
            return Route::Mine;
        }
        // ⛔⛔ **A RELAYED OFFER OR ANSWER NAMING A PEER THIS MACHINE ALREADY
        // HOLDS IS SOMEBODY ELSE SPEAKING FOR THEM** — SEC-R2, security review
        // of 2026-09-24, the sidecar half.
        //
        // ▶ `offer` and `answer` have to stay relayable — they are how two
        // peers who cannot reach each other are introduced. ⚠ But a peer this
        // machine holds DIRECTLY has a channel of its own to say anything on,
        // so an offer in its name handed over by somebody else is not
        // introduction: answering it hands the member's seat to whoever relayed
        // it — their split-sheet credit, their Takeover scope, their Kumite bars,
        // their chat colour. ▶ The page refuses the same thing (`relay.ts`
        // `takeOffer`, `room.ts` `alreadyHere`); this is the rule written once
        // where every route is decided, so neither copy can drift from it.
        //
        // ⚠ Only for one addressed HERE: an envelope this machine merely
        // forwards is judged by its recipient, who knows whom it holds. A strike
        // against `via`, like every other [`Route::Forged`].
        //
        // ⛔⛔ **And for one this machine would forward** (Gemini's review, S-16): its
        // recipient may not hold the member yet, and so cannot tell; this machine
        // can. A member with a channel of its own does not need a third party to
        // introduce it anywhere. An offer from a peer to itself is nobody's.
        //
        // ⛔ **And a greeting ADDRESSED to one peer** (S-16's rest): it goes out over the new
        // link (`relay.ts` `greetOne`), so one in a held member's name from somebody else is
        // forged too. A BROADCAST greeting relayed one hop is an honest second copy in a full
        // mesh, and the page refuses it a rename (`Room.act`).
        let introduces = matches!(self.kind, Kind::Offer | Kind::Answer)
            || (self.kind == Kind::Hello && !self.is_broadcast());
        if introduces
            && ((via != self.from && members.contains(&self.from)) || self.from == self.to)
        {
            return Route::Forged;
        }
        if self.is_broadcast() {
            // ⛔ Heard second-hand. Act on it, repeat it to nobody.
            if via != self.from {
                return Route::Mine;
            }
            return Route::Broadcast(
                members
                    .iter()
                    .filter(|peer| peer.as_str() != self.from && peer.as_str() != me)
                    .collect(),
            );
        }
        if self.to == me {
            return Route::Mine;
        }
        match members.iter().find(|peer| peer.as_str() == self.to) {
            // ⛔ **Never handed back to the peer that handed it over** (S-16's rest): it could
            // have sent it itself, so this machine is being used as a mirror.
            Some(peer) if peer.as_str() == via => Route::Forged,
            Some(peer) => Route::Forward(vec![peer]),
            // ⛔ **A recipient this machine does not hold is DROPPED, not
            // flooded.** ⚠ The alternative — forward it to everyone and hope —
            // is how a relay becomes an amplifier: one envelope addressed to a
            // peer id nobody has would be copied to every member, by every
            // member, on every hop.
            None => Route::Unknown,
        }
    }
}

/// ⛔ What to do with an envelope that has been read.
///
/// ⚠ **Four arms and not three, because a broadcast is two things at once** —
/// the peer acts on it *and* passes it on. ⛔ The first version of this had
/// `Mine` and `Forward` as alternatives, which quietly made every broadcast
/// either consumed or relayed and never both: a `hello` would have reached the
/// roster of the peers two hops out and not the one that forwarded it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route<'a> {
    /// It is for this peer, and it goes no further.
    Mine,
    /// ⚠ Pass it on to exactly these, and to nobody else. Not for this peer.
    Forward(Vec<&'a String>),
    /// ⛔ Act on it **and** pass it on — see [`Envelope::route`]'s one-hop rule.
    Broadcast(Vec<&'a String>),
    /// ⛔ Addressed to somebody this machine does not hold. Dropped.
    Unknown,
    /// ⛔⛔ **It claims to come from a peer other than the one that handed it
    /// over, and its kind may not be relayed.** See [`Kind::relayable`].
    ///
    /// ⚠ **A strike against `via`, not against the id on the envelope** — the
    /// peer that handed it over is the only one this machine can hold
    /// responsible, and striking the claimed sender is exactly the poisoning
    /// this variant exists to stop.
    Forged,
}

impl Route<'_> {
    /// ⛔ **Its name on the pipe**, so the page is *told* what to do with an
    /// envelope rather than working it out a second time.
    ///
    /// ⛔⛔ **THAT IS THE WHOLE REASON THIS CROSSES THE PIPE.** ⚠ The obvious
    /// design has the webview hold the members, so the webview decides the
    /// routing — and then the one-hop rule exists twice, in two languages, and
    /// the copy without `the_relay_does_not_loop` in front of it is the one that
    /// runs in the product. ▶ This project has fourteen recorded instances of a
    /// mechanism drifting from the thing that was supposed to be checking it;
    /// a second router would be the fifteenth.
    #[must_use]
    pub const fn verdict(&self) -> &'static str {
        match self {
            Self::Mine => "mine",
            Self::Forward(_) => "forward",
            Self::Broadcast(_) => "broadcast",
            Self::Unknown => "unknown",
            Self::Forged => "forged",
        }
    }

    /// Whom to pass it to, if anybody.
    #[must_use]
    pub fn onward(&self) -> &[&String] {
        match self {
            Self::Forward(peers) | Self::Broadcast(peers) => peers,
            Self::Mine | Self::Unknown | Self::Forged => &[],
        }
    }
}

/// ⛔⛔ **A RUN OF BYTES FROM A STRANGER BECOMES AN ENVELOPE, OR A SENTENCE.**
///
/// `me` is the peer doing the reading, so *"this came from me"* — which is
/// either a loop or a peer lying about who it is — is caught here rather than
/// downstream.
///
/// # Errors
/// [`RelayError`], one variant per reason. ⚠ Never a panic: this is the
/// function a hostile peer reaches, and `relay_hostile` in this module's own
/// tests drives it.
///
/// ⚠ **That sentence used to name a fuzz target that did not exist.** ▶ Found
/// by the TASK-141 parser audit: `grep -rn relay_hostile` over the whole tree
/// returned **this comment and nothing else**. A coverage claim with no subject
/// is this project's most-recorded defect shape pointed at its own documentation
/// — and it is exactly what a later audit reads before deciding this parser is
/// already covered. The test exists now.
pub fn parse(raw: &str, me: &str) -> Result<Envelope, RelayError> {
    // ⛔ **Length first, before anything is split or allocated.** The same order
    // `code::decode` uses, for the same reason.
    if raw.len() > MAX_ENVELOPE_BYTES {
        return Err(RelayError::TooLarge {
            got: raw.len(),
            max: MAX_ENVELOPE_BYTES,
        });
    }
    if raw.is_empty() {
        return Err(RelayError::Empty);
    }

    // ⚠ **Five parts, and the fifth is the rest.** `splitn` with a limit is what
    // makes the body verbatim — see the module note.
    let mut parts = raw.splitn(5, '\n');
    let Some(tag) = parts.next() else {
        return Err(RelayError::NotAnEnvelope);
    };
    if tag != TAG {
        return Err(RelayError::NotAnEnvelope);
    }
    let from = parts.next().ok_or(RelayError::Missing("sender"))?;
    let to = parts.next().ok_or(RelayError::Missing("recipient"))?;
    let kind = parts.next().ok_or(RelayError::Missing("kind"))?;
    // ⚠ **An absent body is an empty one, not a refusal.** `bye` carries
    // nothing, and an envelope that ended after its kind is well formed.
    let body = parts.next().unwrap_or("");

    check_peer_id(from)?;
    check_address(to)?;
    if from == me {
        return Err(RelayError::FromSelf);
    }
    let kind = Kind::from_name(kind).ok_or_else(|| RelayError::UnknownKind(kind.to_owned()))?;
    check_routing(kind, to)?;
    if body.len() > MAX_BODY_BYTES {
        return Err(RelayError::BodyTooLarge {
            got: body.len(),
            max: MAX_BODY_BYTES,
        });
    }

    Ok(Envelope {
        from: from.to_owned(),
        to: to.to_owned(),
        kind,
        body: body.to_owned(),
    })
}

/// ⛔ **Exactly [`PEER_ID_CHARS`] of lowercase hex, and nothing else.**
///
/// ⚠ **Lowercase only, deliberately.** Accepting both cases would make
/// `A1B2…` and `a1b2…` two names for one peer, and a routing table keyed by
/// string would then hold the same member twice.
fn check_peer_id(id: &str) -> Result<(), RelayError> {
    if id.len() == PEER_ID_CHARS
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        Ok(())
    } else {
        Err(RelayError::NotAPeerId(id.to_owned()))
    }
}

/// A peer id, or [`EVERYONE`].
fn check_address(to: &str) -> Result<(), RelayError> {
    if to == EVERYONE {
        return Ok(());
    }
    check_peer_id(to)
}

/// ⛔ **That the verb and the address agree.** See [`Kind::routing`].
fn check_routing(kind: Kind, to: &str) -> Result<(), RelayError> {
    let to_the_room = to == EVERYONE;
    let allowed = match kind.routing() {
        Routing::Room => to_the_room,
        Routing::Peer => !to_the_room,
        Routing::Either => true,
    };
    if allowed {
        Ok(())
    } else {
        Err(RelayError::WrongAddress {
            kind: kind.as_str(),
            to: to.to_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Four peers, named so a reader can follow the routing tests.
    const A: &str = "0000000000000a11";
    const B: &str = "0000000000000b22";
    const C: &str = "0000000000000c33";
    const D: &str = "0000000000000d44";

    fn ids(of: &[&str]) -> Vec<String> {
        of.iter().map(|id| (*id).to_owned()).collect()
    }

    #[test]
    fn an_offer_round_trips() {
        let sent = Envelope {
            from: A.to_owned(),
            to: B.to_owned(),
            kind: Kind::Offer,
            body: "v=0\r\no=- 1 1 IN IP4 0.0.0.0\r\n".to_owned(),
        };
        let wire = sent.write().expect("writes");
        assert_eq!(parse(&wire, B).expect("parses"), sent);
    }

    /// ⛔ **The body is the exact bytes**, CRLF and blank lines included — the
    /// claim the module note makes about `splitn`.
    #[test]
    fn the_body_survives_verbatim() {
        let sdp = "v=0\r\na=ice-ufrag:9Xy2\r\n\r\na=candidate:1 1 udp 2130706431 192.168.0.4 5000 typ host\r\n";
        let wire = Envelope {
            from: A.to_owned(),
            to: B.to_owned(),
            kind: Kind::Answer,
            body: sdp.to_owned(),
        }
        .write()
        .expect("writes");
        assert_eq!(parse(&wire, B).expect("parses").body, sdp);
    }

    /// ⚠ An envelope that ends after its kind is well formed and carries nothing.
    #[test]
    fn a_bye_needs_no_body() {
        let wire = format!("{TAG}\n{A}\n{EVERYONE}\nbye");
        let read = parse(&wire, B).expect("parses");
        assert_eq!(read.kind, Kind::Bye);
        assert!(read.body.is_empty());
    }

    /// ⛔ The symmetry claim in [`Envelope::write`]'s doc comment.
    ///
    /// ⚠ **Every kind against every address it is allowed**, so `Either` is
    /// exercised both ways rather than only in whichever direction a single
    /// example happened to pick.
    #[test]
    fn the_encoder_only_makes_envelopes_the_parser_accepts() {
        for kind in Kind::ALL {
            let addresses: Vec<String> = match kind.routing() {
                Routing::Room => vec![EVERYONE.to_owned()],
                Routing::Peer => vec![B.to_owned()],
                Routing::Either => vec![EVERYONE.to_owned(), B.to_owned()],
            };
            for to in addresses {
                let envelope = Envelope {
                    from: A.to_owned(),
                    to,
                    kind,
                    body: "body".to_owned(),
                };
                let wire = envelope.write().expect("writes");
                assert_eq!(parse(&wire, B).expect("parses"), envelope, "{kind:?}");
            }
        }
    }

    /// ⛔ Gemini's review (2026-12-01), B-11: a kind that may not be relayed, addressed to one
    /// peer and handed over by its own sender to another, was taken as the other's own. Honest
    /// peers send an addressed kind over its recipient's own channel, so only a sender that is
    /// wrong or hostile hands one to anybody else.
    #[test]
    fn an_addressed_kind_that_may_not_be_relayed_is_for_its_recipient_alone() {
        let members = vec![A.to_owned(), C.to_owned()];
        for kind in Kind::ALL
            .into_iter()
            .filter(|kind| !kind.relayable() && kind.routing() == Routing::Peer)
        {
            let elsewhere = Envelope {
                from: A.to_owned(),
                to: C.to_owned(),
                kind,
                body: "body".to_owned(),
            };
            assert_eq!(
                elsewhere.route(B, &members, A),
                Route::Forged,
                "{kind:?} to C, at B"
            );
            let here = Envelope {
                to: B.to_owned(),
                ..elsewhere
            };
            assert_eq!(
                here.route(B, &members, A),
                Route::Mine,
                "{kind:?} to B, at B"
            );
        }
    }

    #[test]
    fn every_kind_names_itself_and_comes_back() {
        for kind in Kind::ALL {
            assert_eq!(Kind::from_name(kind.as_str()), Some(kind));
        }
        assert_eq!(Kind::from_name("evict"), None);
    }

    /// ⚠ [`MAX_ENVELOPE_BYTES`] is derived from the format; if a kind grows
    /// longer than `LONGEST_KIND` the derivation is quietly wrong.
    #[test]
    fn the_longest_kind_is_what_the_bound_assumes() {
        let longest = Kind::ALL
            .iter()
            .map(|kind| kind.as_str().len())
            .max()
            .expect("there is at least one kind");
        assert_eq!(longest, LONGEST_KIND);
    }

    #[test]
    fn a_point_to_point_envelope_for_me_is_mine() {
        let envelope = Envelope {
            from: A.to_owned(),
            to: B.to_owned(),
            kind: Kind::Offer,
            body: String::new(),
        };
        assert_eq!(envelope.route(B, &ids(&[A, C]), A), Route::Mine);
    }

    /// ⛔ Forwarded to exactly one peer, never re-broadcast.
    #[test]
    fn a_point_to_point_envelope_goes_to_one_peer_only() {
        let envelope = Envelope {
            from: C.to_owned(),
            to: D.to_owned(),
            kind: Kind::Offer,
            body: String::new(),
        };
        let members = ids(&[B, C, D]);
        match envelope.route(A, &members, C) {
            Route::Forward(to) => assert_eq!(to, vec![&D.to_owned()]),
            other => panic!("expected one recipient, got {other:?}"),
        }
    }

    /// ⛔⛔ **The amplification case.** A recipient nobody holds is dropped.
    #[test]
    fn an_envelope_for_a_stranger_is_dropped_rather_than_flooded() {
        let envelope = Envelope {
            from: C.to_owned(),
            to: "00000000deadbeef".to_owned(),
            kind: Kind::Offer,
            body: String::new(),
        };
        assert_eq!(envelope.route(A, &ids(&[B, C, D]), C), Route::Unknown);
    }

    /// ⛔ A broadcast never goes back to its sender.
    #[test]
    fn a_broadcast_skips_the_peer_it_came_from() {
        let envelope = Envelope {
            from: B.to_owned(),
            to: EVERYONE.to_owned(),
            kind: Kind::Hello,
            body: "mike".to_owned(),
        };
        match envelope.route(A, &ids(&[B, C, D]), B) {
            Route::Broadcast(to) => assert_eq!(to, vec![&C.to_owned(), &D.to_owned()]),
            other => panic!("expected two recipients, got {other:?}"),
        }
    }

    /// ⛔⛔ **THE RELAY TERMINATES.** Four peers in a full mesh, one broadcast,
    /// and every peer forwards what it receives — the shape that loops forever
    /// if the `from` exclusion is wrong.
    ///
    /// ⚠ Deliveries are counted rather than the run merely finishing, because a
    /// relay that duplicates without cycling still floods.
    #[test]
    fn the_relay_does_not_loop() {
        let everyone = ids(&[A, B, C, D]);
        let hello = Envelope {
            from: A.to_owned(),
            to: EVERYONE.to_owned(),
            kind: Kind::Hello,
            body: "mike".to_owned(),
        };

        // Each peer holds a channel to the other three.
        let mesh = |me: &str| -> Vec<String> {
            everyone
                .iter()
                .filter(|peer| peer.as_str() != me)
                .cloned()
                .collect()
        };

        let mut delivered = 0_usize;
        let mut hops = 0_usize;
        // ⚠ Each entry is *where it arrived* and *who handed it over* — the
        // second is what the one-hop rule reads.
        let mut queue = vec![
            (B.to_owned(), A.to_owned(), hello.clone()),
            (C.to_owned(), A.to_owned(), hello.clone()),
            (D.to_owned(), A.to_owned(), hello),
        ];
        while let Some((at, via, envelope)) = queue.pop() {
            hops += 1;
            assert!(hops < 64, "the relay did not terminate");
            delivered += 1;
            if let Route::Broadcast(onward) = envelope.route(&at, &mesh(&at), &via) {
                for peer in onward {
                    queue.push((peer.clone(), at.clone(), envelope.clone()));
                }
            }
        }
        // ⚠ Three first-hop deliveries, then each of those forwards to the two
        // members that are neither the sender nor itself: 3 + 6 = 9. ⛔ It is
        // more than three because a mesh has no idea who else already heard it;
        // what matters is that it is FINITE and small, and that TASK-105's
        // roster ignores a `hello` it already holds.
        assert_eq!(delivered, 9);
    }

    /// ⛔ Four peers, three pastes, six links — § F-07's arithmetic.
    ///
    /// ⚠ **Pastes are counted, not connections.** The claim is about what a
    /// producer does, and a test that counted connections would pass while every
    /// one of them cost a copy-paste.
    #[test]
    fn the_fourth_peer_costs_one_paste() {
        let mut linked: Vec<(String, String)> = Vec::new();
        let mut pastes = 0_usize;
        let mut members: Vec<String> = vec![A.to_owned()];

        let link = |left: &str, right: &str, linked: &mut Vec<(String, String)>| {
            let pair = if left < right {
                (left.to_owned(), right.to_owned())
            } else {
                (right.to_owned(), left.to_owned())
            };
            if !linked.contains(&pair) {
                linked.push(pair);
            }
        };

        for joiner in [B, C, D] {
            // ⛔ **One paste: the joiner and the host exchange a code.**
            pastes += 1;
            link(A, joiner, &mut linked);

            // ⚠ **Everything else is relayed.** The host answers the joiner's
            // `hello` with a roster; the joiner offers to each name on it and
            // those envelopes are routed over channels that already exist.
            let roster: Vec<String> = members
                .iter()
                .filter(|peer| peer.as_str() != A)
                .cloned()
                .collect();
            for existing in &roster {
                let offer = Envelope {
                    from: joiner.to_owned(),
                    to: existing.clone(),
                    kind: Kind::Offer,
                    body: "v=0\r\n".to_owned(),
                };
                // The host forwards it, and it is the recipient's own.
                assert!(matches!(
                    offer.route(A, &members, joiner),
                    Route::Forward(_)
                ));
                assert_eq!(offer.route(existing, &members, A), Route::Mine);
                link(joiner, existing, &mut linked);
            }
            members.push(joiner.to_owned());
        }

        assert_eq!(pastes, 3, "one paste per joiner");
        assert_eq!(linked.len(), 6, "every pair in a four-peer mesh is linked");
    }

    /// ⛔⛔ **A PEER CANNOT SPEAK AS ANOTHER PEER.**
    ///
    /// ▶ The Phase 9 security review's first finding: nothing bound `from` to
    /// the channel, so one envelope could evict anybody, rename anybody, or say
    /// anything as anybody. ⚠ Each of the four is checked, because each was a
    /// different consequence of the same missing line.
    #[test]
    fn a_kind_that_asserts_something_about_its_sender_may_not_be_relayed() {
        let members = ids(&[B, C, D]);
        for kind in [Kind::Bye, Kind::Chat, Kind::Cursor, Kind::Op] {
            let forged = Envelope {
                from: C.to_owned(),
                to: EVERYONE.to_owned(),
                kind,
                body: "anything".to_owned(),
            };
            // ⚠ Handed over by B while claiming to be C.
            assert_eq!(
                forged.route(A, &members, B),
                Route::Forged,
                "{kind:?} could be sent in somebody else's name"
            );
            // ⛔ And the same envelope, sent honestly, still works.
            assert!(
                !matches!(forged.route(A, &members, C), Route::Forged),
                "{kind:?} was refused when it came from its own sender"
            );
        }
    }

    /// ⛔⛔ **A CHAT LINE ARRIVES EXACTLY ONCE, NOT THREE TIMES.**
    ///
    /// ▶ The Phase 9 review's second finding. ⚠ **`the_relay_does_not_loop`
    /// asserted nine deliveries for four peers and called that termination** —
    /// which it is, but nine deliveries across three receivers is *three copies
    /// each*, and nothing de-duplicated. A chat line appeared three times and a
    /// peer's operation was applied, logged and journalled three times.
    #[test]
    fn a_broadcast_that_must_be_direct_is_delivered_once_per_peer() {
        let everyone = ids(&[A, B, C, D]);
        let mesh = |me: &str| -> Vec<String> {
            everyone
                .iter()
                .filter(|peer| peer.as_str() != me)
                .cloned()
                .collect()
        };
        let said = Envelope {
            from: A.to_owned(),
            to: EVERYONE.to_owned(),
            kind: Kind::Chat,
            body: "hello".to_owned(),
        };

        // A sends directly to each of the three it holds.
        let mut delivered = 0_usize;
        let mut queue: Vec<(String, String)> = mesh(A)
            .into_iter()
            .map(|peer| (peer, A.to_owned()))
            .collect();
        let mut hops = 0_usize;
        while let Some((at, via)) = queue.pop() {
            hops += 1;
            assert!(hops < 64, "the relay did not terminate");
            delivered += 1;
            if let Route::Broadcast(onward) = said.route(&at, &mesh(&at), &via) {
                for peer in onward {
                    queue.push((peer.clone(), at.clone()));
                }
            }
        }
        assert_eq!(delivered, 3, "one copy per peer, not one copy per path");
    }

    /// ⚠ **The three that must stay relayable still are**, or no mesh forms.
    #[test]
    fn the_kinds_that_introduce_peers_are_still_relayed() {
        let members = ids(&[B, C, D]);
        let offer = Envelope {
            from: C.to_owned(),
            to: D.to_owned(),
            kind: Kind::Offer,
            body: "v=0".to_owned(),
        };
        // ⚠ From a peer A does not hold yet (S-16): one A holds would have handed it
        // over itself, and an offer in its name from B is forged.
        assert!(matches!(
            offer.route(A, &ids(&[B, D]), B),
            Route::Forward(_)
        ));

        // ⛔ Not `roster` (Gemini's review, S-16): a peer's roster says whom IT holds and goes
        // out only over its own channel (`relay.ts` `sayTo` the peer just held), so a relayed
        // one is somebody else speaking for it.
        let roster = Envelope {
            from: C.to_owned(),
            to: A.to_owned(),
            kind: Kind::Roster,
            body: String::new(),
        };
        assert_eq!(roster.route(A, &members, B), Route::Forged);
        assert_eq!(roster.route(A, &members, C), Route::Mine);

        // ⛔ `hello` too — discovery does not work without it. What stops it
        // renaming anybody is `Room.act`, not this.
        let hello = Envelope {
            from: C.to_owned(),
            to: EVERYONE.to_owned(),
            kind: Kind::Hello,
            body: "grace".to_owned(),
        };
        assert_eq!(hello.route(A, &members, B), Route::Mine);
    }

    /// ⛔⛔ **SEC-R2 — AN OFFER OR ANSWER IN A HELD MEMBER'S NAME, HANDED OVER BY
    /// SOMEBODY ELSE, IS FORGED.** ▶ Answering it would replace the member's
    /// link with one to whoever relayed it: their credit, their scope, their
    /// bars. ⚠ And the same envelope from a peer this machine does NOT hold yet
    /// is ordinary introduction and must still be taken.
    #[test]
    fn a_relayed_offer_in_a_held_members_name_is_forged() {
        for kind in [Kind::Offer, Kind::Answer] {
            let claimed = Envelope {
                from: C.to_owned(),
                to: A.to_owned(),
                kind,
                body: "v=0".to_owned(),
            };
            // ⛔ A holds C directly; B hands over something in C's name.
            assert_eq!(
                claimed.route(A, &ids(&[B, C]), B),
                Route::Forged,
                "⛔ {kind:?} in a held member's name was taken from somebody else"
            );
            // ✅ C saying it on C's own channel is C.
            assert_eq!(claimed.route(A, &ids(&[B, C]), C), Route::Mine);
            // ✅ A peer A does not hold yet, introduced by B: the mesh forming.
            assert_eq!(
                claimed.route(A, &ids(&[B]), B),
                Route::Mine,
                "{kind:?} from a stranger could no longer introduce them"
            );
        }
    }

    /// ⛔ Gemini's review (2026-12-01), S-16: SEC-R2 judged only an offer addressed to
    /// the relay itself. A forwarded one was left to its recipient, who may not hold the
    /// member it names yet and so cannot tell, while the relay can: the member has a
    /// channel of its own. And an envelope from a peer to itself, or one handed back to
    /// the peer that handed it over, is nobody's introduction.
    #[test]
    fn a_forwarded_offer_in_a_held_members_name_is_forged_too() {
        const D: &str = "0000000000000d44";
        for kind in [Kind::Offer, Kind::Answer] {
            let claimed = Envelope {
                from: C.to_owned(),
                to: D.to_owned(),
                kind,
                body: "v=0".to_owned(),
            };
            // ⛔ A holds C directly; B hands A something in C's name, for D.
            assert_eq!(
                claimed.route(A, &ids(&[B, C, D]), B),
                Route::Forged,
                "{kind:?} in a held member's name was forwarded for somebody else"
            );
            // ✅ C's own, on C's own channel, is forwarded.
            assert!(matches!(
                claimed.route(A, &ids(&[B, C, D]), C),
                Route::Forward(_)
            ));
        }
        let to_itself = Envelope {
            from: B.to_owned(),
            to: B.to_owned(),
            kind: Kind::Offer,
            body: "v=0".to_owned(),
        };
        assert_eq!(to_itself.route(A, &ids(&[B, C]), B), Route::Forged);
    }

    /// ⛔⛔ **CRB5 — `author` says who the sender is, so it is direct only and
    /// addressed.** ▶ A relayed one would let any member say who somebody else
    /// is, and bind that channel to the lie on the receiving machine.
    #[test]
    fn an_introduction_may_not_be_relayed() {
        assert!(!Kind::Author.relayable());
        assert_eq!(Kind::Author.routing(), Routing::Peer);
        assert_eq!(Kind::from_name("author"), Some(Kind::Author));
        let introduced = Envelope {
            from: C.to_owned(),
            to: A.to_owned(),
            kind: Kind::Author,
            body: "00000000-0000-4000-8000-000000000001".to_owned(),
        };
        assert_eq!(introduced.route(A, &ids(&[B, C]), B), Route::Forged);
        assert_eq!(introduced.route(A, &ids(&[B, C]), C), Route::Mine);
    }

    /// ⛔ Exactly four kinds are direct-only, and they are the four that assert
    /// something about their sender. ⚠ A gate on the rule, not on an example: a
    /// fifth kind quietly becoming relayable is the whole finding again.
    /// ⛔ A snapshot replaces the whole song, so it may only come from the peer
    /// that sent it — never forwarded by somebody in the middle.
    #[test]
    fn a_snapshot_may_not_be_relayed() {
        assert!(!Kind::Snapshot.relayable());
        assert_eq!(Kind::Snapshot.routing(), Routing::Peer);
    }

    /// ⛔⛔ **A TAKE IS THE ONE KIND THAT CARRIES AUDIO, AND IT MAY NOT BE
    /// RELAYED** — TASK-106D.
    ///
    /// ⚠ **A relayed one would be worse than a relayed snapshot.** The body says
    /// *"I recorded this"* and the receiver writes it to disk under a name it
    /// derives from a source in the project; forwarded, any member of a room
    /// could put bytes on anybody's disk in a third peer's name, and the peer
    /// blamed for a bad transfer would be the one that never sent it.
    ///
    /// ▶ **Watch it go red**: move `Self::Take` into the `true` arm of
    /// [`Kind::relayable`] and this test and
    /// [`only_the_kinds_that_introduce_peers_may_be_relayed`] both fail.
    #[test]
    fn a_take_may_not_be_relayed() {
        assert!(!Kind::Take.relayable());
        assert_eq!(Kind::Take.routing(), Routing::Peer);
        // ⚠ And it is addressed: a broadcast take would send every take to
        // everybody in the room rather than to the peer that just joined.
        let take = Envelope {
            from: C.to_owned(),
            to: A.to_owned(),
            kind: Kind::Take,
            body: "id\n0\n1\nZm9v".to_owned(),
        };
        assert_eq!(
            take.route(A, &ids(&[B, C, D]), B),
            Route::Forged,
            "⛔ a take handed over by somebody other than its sender was accepted"
        );
    }

    #[test]
    fn only_the_kinds_that_introduce_peers_may_be_relayed() {
        let relayable: Vec<Kind> = Kind::ALL
            .into_iter()
            .filter(|kind| kind.relayable())
            .collect();
        assert_eq!(relayable, vec![Kind::Hello, Kind::Offer, Kind::Answer]);
    }

    /// ⛔ Gemini's review (2026-12-01), S-16's rest: a greeting ADDRESSED to one peer goes out
    /// over the new link (`relay.ts` `greetOne`), so one in a held member's name handed over by
    /// somebody else is forged; a broadcast greeting relayed one hop is an honest second copy
    /// in a full mesh (the page refuses it a rename). And nothing is handed back to the peer
    /// that handed it over.
    #[test]
    fn an_addressed_greeting_in_a_held_members_name_and_a_hand_back_are_forged() {
        let greeting = Envelope {
            from: C.to_owned(),
            to: A.to_owned(),
            kind: Kind::Hello,
            body: "grace".to_owned(),
        };
        assert_eq!(greeting.route(A, &ids(&[B, C]), B), Route::Forged);
        assert_eq!(greeting.route(A, &ids(&[B, C]), C), Route::Mine);
        // ✅ A stranger, introduced: the mesh forming.
        assert_eq!(greeting.route(A, &ids(&[B]), B), Route::Mine);
        // ✅ A broadcast greeting heard second-hand in a full mesh.
        let broadcast = Envelope {
            to: EVERYONE.to_owned(),
            ..greeting
        };
        assert_eq!(broadcast.route(A, &ids(&[B, C]), B), Route::Mine);

        // ⛔ Handed back: D's offer for B, handed to A by B, would go straight back to B.
        const D: &str = "0000000000000d44";
        let back = Envelope {
            from: D.to_owned(),
            to: B.to_owned(),
            kind: Kind::Offer,
            body: "v=0".to_owned(),
        };
        assert_eq!(back.route(A, &ids(&[B, C]), B), Route::Forged);
        assert!(matches!(back.route(A, &ids(&[B, C]), C), Route::Forward(_)));
    }

    // ── What a hostile peer can put in front of this ──────────────────────

    #[test]
    fn nothing_is_not_an_envelope() {
        assert_eq!(parse("", B), Err(RelayError::Empty));
    }

    #[test]
    fn something_else_entirely_is_refused_by_its_tag() {
        assert_eq!(
            parse("GET / HTTP/1.1\r\n\r\n", B),
            Err(RelayError::NotAnEnvelope)
        );
        assert_eq!(
            parse("OSCILLATER2\na\nb\nhello\n", B),
            Err(RelayError::NotAnEnvelope)
        );
    }

    /// ⛔ **Bounded before it is split**, which is the whole defence on this path.
    #[test]
    fn an_oversized_envelope_is_refused_before_it_is_parsed() {
        let huge = format!("{TAG}\n{A}\n{B}\noffer\n{}", "x".repeat(MAX_ENVELOPE_BYTES));
        match parse(&huge, B) {
            Err(RelayError::TooLarge { max, .. }) => assert_eq!(max, MAX_ENVELOPE_BYTES),
            other => panic!("expected a size refusal, got {other:?}"),
        }
    }

    /// ⚠ And a body that fits the envelope bound but not the body bound.
    #[test]
    fn an_oversized_body_is_refused_by_its_own_bound() {
        let body = "x".repeat(MAX_BODY_BYTES + 1);
        let wire = format!("{TAG}\n{A}\n{B}\noffer\n{body}");
        match parse(&wire, B) {
            Err(RelayError::BodyTooLarge { max, .. }) => assert_eq!(max, MAX_BODY_BYTES),
            other => panic!("expected a body refusal, got {other:?}"),
        }
    }

    #[test]
    fn a_peer_id_that_is_not_one_is_refused() {
        for bad in [
            "",
            "short",
            "0000000000000A11",
            "0000000000000g11",
            "00000000000000111",
        ] {
            let wire = format!("{TAG}\n{bad}\n{B}\noffer\nv=0");
            assert!(
                matches!(parse(&wire, B), Err(RelayError::NotAPeerId(_))),
                "{bad} was accepted as a peer id"
            );
        }
    }

    #[test]
    fn a_verb_this_build_does_not_know_is_refused() {
        let wire = format!("{TAG}\n{A}\n{B}\nevict\n");
        assert!(matches!(parse(&wire, B), Err(RelayError::UnknownKind(_))));
    }

    /// ⛔ A `hello` aimed at one peer, and an `offer` aimed at the room.
    #[test]
    fn a_verb_pointed_the_wrong_way_is_refused() {
        // ⛔ A `bye` whispered to one peer leaves the room showing a ghost.
        let whispered = format!("{TAG}\n{A}\n{B}\nbye\n");
        assert!(matches!(
            parse(&whispered, B),
            Err(RelayError::WrongAddress { .. })
        ));
        // ⛔ An `offer` sprayed at the room gets three answers for one link.
        let sprayed = format!("{TAG}\n{A}\n{EVERYONE}\noffer\nv=0");
        assert!(matches!(
            parse(&sprayed, B),
            Err(RelayError::WrongAddress { .. })
        ));
    }

    /// ⚠ **`hello` is the one that goes both ways** — see [`Kind::routing`].
    #[test]
    fn a_greeting_may_be_addressed_or_broadcast() {
        let aimed = format!("{TAG}\n{A}\n{B}\nhello\nmike");
        assert_eq!(parse(&aimed, B).expect("parses").to, B);
        let announced = format!("{TAG}\n{A}\n{EVERYONE}\nhello\nmike");
        assert_eq!(parse(&announced, B).expect("parses").to, EVERYONE);
    }

    /// ⛔ Exactly one kind is [`Routing::Either`], and it is `hello`.
    ///
    /// ⚠ **A gate on the *shape* of the rule, not on one example of it.** An
    /// `offer` quietly becoming `Either` would let a joiner spray one at the
    /// room and collect three connections, and nothing else here would notice.
    #[test]
    fn only_a_greeting_may_be_pointed_either_way() {
        let either: Vec<Kind> = Kind::ALL
            .into_iter()
            .filter(|kind| kind.routing() == Routing::Either)
            .collect();
        assert_eq!(either, vec![Kind::Hello]);
    }

    /// ⚠ A peer claiming to be the peer reading it.
    #[test]
    fn an_envelope_from_myself_is_refused() {
        let wire = format!("{TAG}\n{B}\n{EVERYONE}\nhello\nmike");
        assert_eq!(parse(&wire, B), Err(RelayError::FromSelf));
    }

    #[test]
    fn a_truncated_envelope_names_what_is_missing() {
        assert!(matches!(parse(TAG, B), Err(RelayError::Missing("sender"))));
        assert!(matches!(
            parse(&format!("{TAG}\n{A}"), B),
            Err(RelayError::Missing("recipient"))
        ));
        assert!(matches!(
            parse(&format!("{TAG}\n{A}\n{B}"), B),
            Err(RelayError::Missing("kind"))
        ));
    }

    /// ⛔⛔ **NOTHING A PEER CAN SEND PANICS THIS.** ⚠ Not a proof — a sweep over
    /// the shapes a parser gets wrong: split points, empty fields, non-ASCII, and
    /// a multi-byte character straddling every field boundary.
    #[test]
    fn nothing_a_peer_can_send_panics_the_parser() {
        let seeds = [
            "\n",
            "\n\n",
            "\n\n\n",
            "\n\n\n\n",
            "\n\n\n\n\n",
            "OSCILLATER1",
            "OSCILLATER1\n",
            "OSCILLATER1\n\n\n\n",
            "OSCILLATER1\n\u{1F600}\n\u{1F600}\n\u{1F600}\n\u{1F600}",
            "OSCILLATER1\n0000000000000a11\n*\nhello\n\u{0}\u{0}\u{0}",
            "\u{feff}OSCILLATER1\n0000000000000a11\n*\nbye\n",
        ];
        for seed in seeds {
            let _ = parse(seed, B);
            // ⚠ And every prefix of it, which is what a half-arrived message is.
            for end in 0..seed.len() {
                if seed.is_char_boundary(end) {
                    let _ = parse(&seed[..end], B);
                }
            }
        }
    }

    /// ⛔⛔ **THE TEST `parse`'S OWN DOC PROMISED AND NOBODY HAD WRITTEN.**
    ///
    /// ▶ Found by the TASK-141 parser audit: `grep -rn relay_hostile` over the
    /// whole tree returned the doc comment and **nothing else**. A claim about
    /// coverage, with no subject, in the one place a later reader consults
    /// before deciding this parser is already covered.
    ///
    /// ⚠ **Not a fuzzer — an exhaustive walk**, which is what this project can
    /// run on every commit without a harness. Every prefix of every seed, at
    /// every character boundary, plus every single-byte substitution from a
    /// small hostile alphabet. ⛔ The claim is only ever *"it did not panic"*:
    /// what a refusal SAYS is the business of the tests beside this one.
    #[test]
    fn relay_hostile() {
        // ⚠ The module's own two ids, so every seed below is the real shape.
        let me = B;
        let them = A;

        let seeds = [
            String::new(),
            "\n".to_owned(),
            "\n\n\n\n".to_owned(),
            TAG.to_owned(),
            format!("{TAG}\n{them}\n{me}\nop\n{{}}"),
            format!("{TAG}\n{them}\n{me}\nop\n"),
            format!("{TAG}\n{me}\n{me}\nop\nloop"),
            format!("{TAG}\n\n\n\n"),
            format!("{TAG}\nNOTHEX\n{me}\nop\n{{}}"),
            format!("{TAG}\n{them}\n{me}\n\u{1f600}\n{{}}"),
            "GET / HTTP/1.1\r\nHost: x\r\n\r\n".to_owned(),
            format!("{TAG}\n{them}\n{me}\nop\n{}", "\u{fffd}".repeat(64)),
        ];

        for seed in &seeds {
            // ⚠ Every prefix, at a character boundary — a truncated message is
            // the commonest hostile shape there is, and the one a real network
            // produces by accident.
            for at in 0..=seed.len() {
                if !seed.is_char_boundary(at) {
                    continue;
                }
                let _ = parse(&seed[..at], me);
            }

            // ⚠ And one byte changed, everywhere, from an alphabet of the
            // characters this format gives meaning to.
            for at in 0..seed.len() {
                if !seed.is_char_boundary(at) {
                    continue;
                }
                for swap in ['\n', '\0', ':', '{', '"', '\u{7f}'] {
                    let mut mutated = String::with_capacity(seed.len() + 1);
                    mutated.push_str(&seed[..at]);
                    mutated.push(swap);
                    let rest = &seed[at..];
                    let mut chars = rest.chars();
                    let _ = chars.next();
                    mutated.push_str(chars.as_str());
                    let _ = parse(&mutated, me);
                }
            }
        }

        // ⛔ **And the negative control.** Without it this whole test passes on a
        // `parse` that returned `Err` for everything — trap 15, a gate that
        // selects nothing looking exactly like one that passed.
        let good = Envelope {
            from: A.to_owned(),
            to: B.to_owned(),
            kind: Kind::Offer,
            body: "v=0".to_owned(),
        }
        .write()
        .expect("the control envelope writes");
        assert!(
            parse(&good, me).is_ok(),
            "the hostile walk proves nothing if a good envelope does not parse"
        );
    }
}
