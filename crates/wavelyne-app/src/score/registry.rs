//! ⛔⛔ **THE REGISTRY: WHAT THE BRIDGE ANSWERS, AND THE RULE THAT MAKES EVERY
//! MUTATION ONE `Operation`** — TASK-351.
//!
//! Handscore dispatched one `enum Command` in one `match`, every arm holding the
//! plugin's state. Here each answered command is a [`Handler`] of one of two
//! kinds, and the kind is the rule:
//!
//! - [`Kind::Read`] is handed a [`Reading`]: the session **behind a shared
//!   reference** and the transport as the engine published it. ⛔ It cannot
//!   change the project — the borrow checker says so, not a review.
//! - [`Kind::Mutate`] **plans** a gesture over the same reading and gives it
//!   back. ⛔ The bridge commits it through [`Session::commit`] — the one way an
//!   edit reaches the project — so whatever it plans lands as **one**
//!   `Operation`: in the log, in the producer's undo, in the journal and in the
//!   room. A handler never holds `&mut Session`, so there is no second way.
//!
//! ⚠ **Only the commands of features that came in are here.** Everything else
//! Handscore answered is refused with its fate from the map (`crate::score::map`),
//! and ⛔ a `never` command can never be added: the map's test fails on it.

use wavelyne_audio::engine::Observed;
use wavelyne_project::{Edit, OpKind};
use serde_json::Value;

use super::map;
use super::wire::{self, keys, BridgeError, Response};
use super::{app_info, grade, lyrics, sheets, stage, transport, words};
use crate::session::Session;

/// One gesture: what it is called in the undo menu, and what it writes.
pub type Gesture = (OpKind, Vec<Edit>);

/// What a handler may see: the session, read only, and the transport.
#[derive(Clone, Copy)]
pub struct Reading<'a> {
    /// The open session — ⛔ shared, never `&mut`.
    pub session: &'a Session,
    /// ⛔ **The transport as the engine published it**, read once for the
    /// request (`Controls::observe`), so every field of an answer is from one
    /// moment.
    pub transport: &'a Observed,
}

/// A read: the answer, from the reading and the request's arguments.
pub type ReadFn = fn(&Reading<'_>, Option<&Value>) -> Result<Value, BridgeError>;

/// A mutation's plan: the gesture to commit, from the reading and the arguments.
pub type PlanFn = fn(&Reading<'_>, Option<&Value>) -> Result<Gesture, BridgeError>;

/// A mutation's answer, read after the gesture landed.
pub type ReplyFn = fn(&Reading<'_>) -> Value;

/// Which of the two kinds a handler is — see the module note.
#[derive(Clone, Copy)]
pub enum Kind {
    /// Answers from the session and the transport, changing neither.
    Read(ReadFn),
    /// Plans one gesture; the bridge commits it as one `Operation`, then
    /// answers with `reply`.
    Mutate {
        /// The gesture.
        plan: PlanFn,
        /// The answer, after it landed.
        reply: ReplyFn,
    },
}

/// One answered command.
#[derive(Clone, Copy)]
pub struct Handler {
    /// The command name the page sends — Handscore's own.
    pub name: &'static str,
    /// What it does.
    pub kind: Kind,
}

impl Handler {
    /// A command that reads.
    #[must_use]
    pub const fn read(name: &'static str, answer: ReadFn) -> Self {
        Self {
            name,
            kind: Kind::Read(answer),
        }
    }

    /// A command that changes the project, as one `Operation`.
    #[must_use]
    pub const fn mutate(name: &'static str, plan: PlanFn, reply: ReplyFn) -> Self {
        Self {
            name,
            kind: Kind::Mutate { plan, reply },
        }
    }

    /// Whether it changes the project.
    #[must_use]
    pub const fn mutates(&self) -> bool {
        matches!(self.kind, Kind::Mutate { .. })
    }
}

/// ⛔⛔ **WHAT THE BRIDGE ANSWERS IN PHASE M2.** Each row is `answered` in the
/// map, and the map's test holds the two to each other in both directions.
///
/// ⚠ `scripts/check-commands.mjs` reads the names out of this list — the first
/// argument of each `Handler::read(` or `Handler::mutate(` — to count them as
/// the page's reachable set. Keep each name a string literal.
const ANSWERED: &[Handler] = &[
    Handler::read("app_info", app_info::answer),
    Handler::read("transport_get", transport::answer),
    Handler::read("arrangement_get", stage::answer),
    // ⛔ The hit-readiness grade (TASK-364): an analysis, so a read.
    Handler::read("song_craft", grade::answer),
    // ⛔ The one MIDI track the stage follows (TASK-372): Wavelyne's own, not
    // Handscore's — its row says so (`"handscore": false`).
    Handler::read("stage_get", stage::follow),
    // ⛔ Any MIDI track as its sheet reads it (Phase M4, TASK-391/392):
    // Wavelyne's own, as `stage_get` is — a read, a sheet being a view.
    Handler::read("sheets_get", sheets::answer),
    // ⛔ The producer's own words (TASK-395): Handscore's two commands, under
    // its names. ⚠ Reads, since neither changes the project — `words_add`
    // writes this machine's own `words.json` and nothing a project holds.
    Handler::read("words_get", words::get),
    Handler::read("words_add", words::add),
    // ⛔ The Lyric Lane's checks (TASK-395): Wavelyne's own, as `stage_get`
    // is — the fit, the stresses, the rhymes and the flow, an analysis.
    Handler::read("lyrics_craft", lyrics::answer),
];

/// What one request came to: the answer, and whether it changed the project.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    /// What the page is told.
    pub response: Response,
    /// ⛔ **A gesture was committed.** The Tauri command then has the engine
    /// re-read the project, exactly as every other committing command does.
    pub committed: bool,
}

impl Answer {
    fn ok(id: u32, ok: Value, committed: bool) -> Self {
        Self {
            response: Response::Ok { id, ok },
            committed,
        }
    }

    fn refused(id: u32, error: BridgeError) -> Self {
        Self {
            response: Response::Error { id, error },
            committed: false,
        }
    }
}

/// ⛔ **Handscore's bridge, answering from Wavelyne's project and transport.**
///
/// ⚠ **No state of its own.** Handscore's held the song on stage, its history
/// and its clock; here the project is the session's and the clock is the
/// engine's (TASK-366), so the bridge is only the registry.
pub struct Bridge {
    handlers: Vec<Handler>,
}

impl Bridge {
    /// The bridge as this build ships it.
    #[must_use]
    pub fn shipped() -> Self {
        Self {
            handlers: ANSWERED.to_vec(),
        }
    }

    /// ⚠ **This bridge with one more handler** (or one replaced, by name) —
    /// how a test reaches the commit path while Phase M2's own commands only
    /// read. ⛔ Shipped code builds with [`Self::shipped`] alone.
    #[must_use]
    pub fn with(mut self, handler: Handler) -> Self {
        self.handlers.retain(|known| known.name != handler.name);
        self.handlers.push(handler);
        self
    }

    /// Every command it answers.
    pub fn answers(&self) -> impl Iterator<Item = &Handler> {
        self.handlers.iter()
    }

    /// ⛔ **One request, answered. Never panics on what the page sends.**
    ///
    /// `transport` is what the engine published, read by the caller before the
    /// session was locked; `now` stamps a committed gesture, read at the seam
    /// like every other commit's (nothing below the seam reads a clock).
    pub fn handle(
        &self,
        body: &[u8],
        session: &mut Session,
        transport: &Observed,
        now: i64,
    ) -> Answer {
        let envelope = match wire::read(body) {
            Ok(envelope) => envelope,
            Err(error) => return Answer::refused(0, error),
        };
        let id = envelope.id;
        let Some(handler) = self
            .handlers
            .iter()
            .find(|handler| handler.name == envelope.command)
        else {
            return Answer::refused(id, not_answered(&envelope.command));
        };
        // ⚠ `null` is no arguments, as an absent `args` is (Handscore's rule).
        let args = envelope.args.filter(|args| !args.is_null());
        // ⚠ A handler sees the session through a SHARED borrow, whatever its kind.
        let reading = Reading {
            session: &*session,
            transport,
        };
        match handler.kind {
            Kind::Read(answer) => match answer(&reading, args.as_ref()) {
                Ok(ok) => Answer::ok(id, ok, false),
                Err(error) => Answer::refused(id, error),
            },
            Kind::Mutate { plan, reply } => {
                let gesture = match plan(&reading, args.as_ref()) {
                    Ok(gesture) => gesture,
                    Err(error) => return Answer::refused(id, error),
                };
                // ⛔⛔ **THE ONE COMMIT.** `Session::commit` stamps the gesture
                // as one operation and refuses it whole — a read-only project, a
                // track handed to a peer — before anything reaches the log.
                let committed = match session.commit(gesture, now) {
                    Ok(landed) => landed.is_some(),
                    Err(error) => {
                        return Answer::refused(
                            id,
                            BridgeError::new(keys::REFUSED)
                                .with("command", handler.name)
                                .with("reason", error.to_string()),
                        )
                    }
                };
                let landed = Reading {
                    session: &*session,
                    transport,
                };
                Answer::ok(id, reply(&landed), committed)
            }
        }
    }
}

/// ⛔ **The refusal of a command this build does not answer** — with its fate,
/// when it was Handscore's, so a page that asks for the stage before the stage
/// has come in is told which phase brings it rather than that it never existed.
fn not_answered(command: &str) -> BridgeError {
    let error = BridgeError::unknown(command);
    match map::row(command) {
        Some(row) => error.with("fate", row.fate.word()),
        None => error,
    }
}
