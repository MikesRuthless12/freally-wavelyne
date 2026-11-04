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
//! - ⛔⛔ [`Kind::Lesson`] (Phase M5) is the one exception, and it is bounded:
//!   a lesson's command is handed the lessons' desk and the session `&mut`,
//!   because entering and leaving a lesson SWAP the project in the window
//!   (the producer's parked, untouched — `score::lessons`). ⛔ What it commits
//!   goes through `Lesson::commit`, which refuses anything but the lesson's own
//!   scratch project, one gesture, one `Operation` — so the producer's project
//!   still has one way in, and a lesson is not it. ⚠ The one lesson command
//!   that writes the producer's own project is a classic or a passage opened
//!   *as a project* with no lesson open (TASK-408): one gesture through
//!   `Session::commit`, undoable as any edit.
//!
//! ⚠ **Only the commands of features that came in are here.** Everything else
//! Handscore answered is refused with its fate from the map (`crate::score::map`),
//! and ⛔ a `never` command can never be added: the map's test fails on it.

use std::sync::{Mutex, PoisonError};

use wavelyne_audio::engine::Observed;
use wavelyne_project::{Edit, OpKind};
use serde_json::Value;

use super::lessons::{self, Cue, Desk, Lesson};
use super::listen::{self, Listening};
use super::map;
use super::wire::{self, keys, BridgeError, Response};
use super::{app_info, grade, lyrics, sheets, speech, stage, transport, words};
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
    /// ⛔ **Live listening** (TASK-405): the engine's input, heard — `None` in
    /// a bridge with no engine (the tests'), whose `listen_*` answer closed.
    pub listen: Option<&'a Listening>,
    /// ⛔ **A lesson is open** — the session is the lesson's scratch project,
    /// the producer's parked (TASK-401): what the Monitor switch may route.
    pub lesson: bool,
}

/// A read: the answer, from the reading and the request's arguments.
pub type ReadFn = fn(&Reading<'_>, Option<&Value>) -> Result<Value, BridgeError>;

/// A mutation's plan: the gesture to commit, from the reading and the arguments.
pub type PlanFn = fn(&Reading<'_>, Option<&Value>) -> Result<Gesture, BridgeError>;

/// A mutation's answer, read after the gesture landed.
pub type ReplyFn = fn(&Reading<'_>) -> Value;

/// ⛔ **A lesson's command** (Phase M5): handed the lessons' desk and the
/// session — `&mut`, because entering and leaving a lesson swap it — and
/// committing only to the lesson's own project (`Lesson::commit`).
pub type LessonFn = fn(&mut Lesson<'_>, Option<&Value>) -> Result<Value, BridgeError>;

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
    /// ⛔⛔ **A lesson's** (TASK-401): answered by the lessons' desk, which
    /// parks the producer's project and works in the lesson's own — ⛔ every
    /// gesture it commits is one `Operation` on the LESSON's project
    /// (`Lesson::commit` refuses the producer's), and leaving puts the
    /// producer's back untouched.
    Lesson {
        /// The answer.
        answer: LessonFn,
        /// Whether it changes the project in the window: the lesson's, or which
        /// project is there.
        mutates: bool,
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

    /// ⛔ **A lesson's command** — see [`Kind::Lesson`].
    #[must_use]
    pub const fn lesson(name: &'static str, answer: LessonFn, mutates: bool) -> Self {
        Self {
            name,
            kind: Kind::Lesson { answer, mutates },
        }
    }

    /// Whether it changes the project.
    #[must_use]
    pub const fn mutates(&self) -> bool {
        matches!(
            self.kind,
            Kind::Mutate { .. } | Kind::Lesson { mutates: true, .. }
        )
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
    // ⛔⛔ THE LESSONS (Phase M5, TASK-401 to TASK-408): Handscore's own
    // commands, answered by the lessons' desk (`score::lessons`). ⚠ `true`
    // where the command changes the project in the window — it swaps the
    // producer's for the lesson's, or puts something on the lesson's — and
    // `false` where it reads, or keeps the learner's own stores (progress, the
    // portfolio), which no project holds.
    Handler::lesson("lessons_enter", lessons::enter, true),
    Handler::lesson("lessons_exit", lessons::exit, true),
    Handler::lesson("lessons_day", lessons::day, false),
    Handler::lesson("lessons_course", lessons::course, false),
    Handler::lesson("lessons_place_set", lessons::place_set, false),
    Handler::lesson("lessons_clock_add", lessons::clock_add, false),
    Handler::lesson("lessons_read_aloud_set", lessons::read_aloud_set, false),
    Handler::lesson("lessons_show", lessons::show, true),
    Handler::lesson("lessons_wait_status", lessons::wait_status, false),
    Handler::lesson("lessons_take_status", lessons::take_status, false),
    Handler::lesson("lessons_take_stop", lessons::take_stop, false),
    Handler::lesson("lessons_ask_status", lessons::ask_status, true),
    // ⛔ Show me (TASK-403): demonstrated through the transport, nothing judged.
    Handler::lesson("lessons_preview", lessons::preview, true),
    Handler::lesson("lessons_preview_end", lessons::preview_end, true),
    // ⛔ The making steps open Wavelyne's own tools (TASK-402).
    Handler::lesson("lessons_make_start", lessons::make_start, true),
    Handler::lesson("lessons_make_check", lessons::make_check, false),
    Handler::lesson("lessons_intended", lessons::intended, false),
    Handler::lesson("lessons_notebook", lessons::notebook, false),
    // ⛔ Wavelyne's own (TASK-407): every notebook page the portfolio keeps,
    // for History — Handscore listed the open Day's only.
    Handler::lesson("lessons_notebook_pages", lessons::notebook_pages, false),
    Handler::lesson("lessons_chart", lessons::chart, false),
    // ⛔ Rap & Flow's flow take (TASK-402, TASK-405): a take rapped over the
    // working song, heard by the lesson's ears and timed — nothing recorded.
    // ⚠ `false`: it rolls and stops the transport, and changes no project.
    Handler::lesson("lessons_flow_take_start", lessons::flow_take_start, false),
    Handler::lesson("lessons_flow_take_status", lessons::flow_take_status, false),
    Handler::lesson("lessons_flow_take_stop", lessons::flow_take_stop, false),
    // ⛔ The working song's named versions (TASK-407). ⚠ Its title is the
    // lesson project's own name, renamed as any project is.
    Handler::lesson("song_versions", lessons::song_versions, false),
    Handler::lesson("song_version_keep", lessons::song_version_keep, false),
    Handler::lesson("song_version_diff", lessons::song_version_diff, false),
    Handler::lesson("song_version_restore", lessons::song_version_restore, true),
    // ⛔ The classics and the passages (TASK-408): lesson material, or a
    // project — Re-Dream left out.
    Handler::lesson("classics_list", lessons::classics_list, false),
    Handler::lesson("classic_load", lessons::classic_load, true),
    Handler::lesson("fixtures_list", lessons::fixtures_list, false),
    Handler::lesson("fixture_load", lessons::fixture_load, true),
    // ⛔⛔ LIVE LISTENING THROUGH WAVELYNE'S INPUT (TASK-405): Handscore's
    // seven commands, under its names and answer shapes, answered from the
    // engine's listening tap (`score::listen`). ⚠ Reads: none changes the
    // project — `listen_set` and `listen_calibrate_keep` keep this machine's
    // `listen.json`, and opening the input changes nothing a project holds.
    Handler::read("listen_status", listen::status),
    Handler::read("listen_devices", listen::devices),
    Handler::read("listen_set", listen::set),
    Handler::read("listen_open", listen::open),
    Handler::read("listen_close", listen::close),
    Handler::read("listen_calibrate", listen::calibrate),
    Handler::read("listen_calibrate_keep", listen::calibrate_keep),
    // ⛔ The lesson bar's Monitor switch (TASK-400's answer): Wavelyne's own,
    // as `stage_get` is — the lesson's track monitoring the input, one
    // `Operation` on the lesson's project, and the switch remembered.
    Handler::mutate(
        "listen_monitor",
        listen::monitor_plan,
        listen::monitor_reply,
    ),
    // ⛔ Read Aloud's voice where the web view has none (TASK-404): the user's own speech
    // program on Linux (`score::speech`), refused elsewhere — the page speaks there. Reads:
    // neither changes the project.
    Handler::read("tts_speak", speech::tts_speak),
    Handler::read("tts_stop", speech::tts_stop),
];

/// What one request came to: the answer, and whether it changed the project.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    /// What the page is told.
    pub response: Response,
    /// ⛔ **A gesture was committed.** The Tauri command then has the engine
    /// re-read the project, exactly as every other committing command does.
    pub committed: bool,
    /// ⛔ **The project in the window was swapped** — a lesson entered or
    /// left (TASK-401): the Tauri command then does what every door that
    /// replaces the project does (the plugins, the engine).
    pub replaced: bool,
    /// ⛔ **What a lesson asked of the transport**, in order — applied once
    /// the engine has re-read the project.
    pub cues: Vec<Cue>,
}

impl Answer {
    fn ok(id: u32, ok: Value, committed: bool) -> Self {
        Self {
            response: Response::Ok { id, ok },
            committed,
            replaced: false,
            cues: Vec::new(),
        }
    }

    fn refused(id: u32, error: BridgeError) -> Self {
        Self {
            response: Response::Error { id, error },
            committed: false,
            replaced: false,
            cues: Vec::new(),
        }
    }
}

/// ⛔ **Handscore's bridge, answering from Wavelyne's project and transport.**
///
/// ⚠ **No state of its own but the lessons' desk.** Handscore's held the song
/// on stage, its history and its clock; here the project is the session's and
/// the clock is the engine's (TASK-366). ⛔ The one thing held is the lessons'
/// [`Desk`] (Phase M5): the learner's stores, the lesson open — the producer's
/// project parked — and the keys it hears.
pub struct Bridge {
    handlers: Vec<Handler>,
    desk: Mutex<Desk>,
    /// ⛔ Live listening (TASK-405) — `None`: the one `src-tauri` attached at
    /// start-up (`listen::attach`), if any.
    listen: Option<std::sync::Arc<Listening>>,
}

impl Bridge {
    /// The bridge as this build ships it: the lessons' desk this machine has,
    /// hearing through the listening `src-tauri` attached (TASK-405).
    #[must_use]
    pub fn shipped() -> Self {
        Self::with_desk(
            Desk::for_this_machine().with_ears(Box::new(listen::LessonEars::attached())),
        )
    }

    /// ⚠ **The shipped bridge over a desk of the caller's** — a test's stores
    /// in a folder of its own, its keys played by hand.
    #[must_use]
    pub fn with_desk(desk: Desk) -> Self {
        Self {
            handlers: ANSWERED.to_vec(),
            desk: Mutex::new(desk),
            listen: None,
        }
    }

    /// ⚠ **This bridge listening through `listen`** rather than the attached
    /// one — a test's engine of its own (TASK-405).
    #[must_use]
    pub fn with_listen(mut self, listen: std::sync::Arc<Listening>) -> Self {
        self.listen = Some(listen);
        self
    }

    /// ⛔ **Whether a lesson is open** — the producer's project parked.
    #[must_use]
    pub fn lesson_open(&self) -> bool {
        self.desk
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_open()
    }

    /// ⛔⛔ **Whether `body` enters a lesson, none being open** — what
    /// `src-tauri`'s `score` asks before handing a request over (425.2, AR9):
    /// entering parks the producer's project and lets its hosted plugins go
    /// with nothing asked of them, so their state is captured into the project
    /// first — or every tweak made in a plugin's editor since the last save is
    /// gone when the lesson ends.
    #[must_use]
    pub fn enters_a_lesson(&self, body: &[u8]) -> bool {
        !self.lesson_open()
            && wire::command_of(body).is_some_and(|command| command == lessons::ENTER)
    }

    /// ⛔⛔ **The producer's project put back, if a lesson has it** — what every
    /// door that replaces the project, opens a room or quits does first
    /// (`src-tauri`). Answers whether it swapped.
    pub fn leave_lesson(&self, session: &mut Session) -> bool {
        self.desk
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .leave(session)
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
        // ⛔ TASK-405: listening — this bridge's own, or the one attached — and
        // whether the session is a lesson's (asked before any lesson handler
        // locks the desk again).
        let listen = match self.listen.as_deref() {
            Some(listen) => Some(listen),
            None => listen::attached(),
        };
        let lesson = self.lesson_open();
        let reading = Reading {
            session: &*session,
            transport,
            listen,
            lesson,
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
                    listen,
                    lesson,
                };
                Answer::ok(id, reply(&landed), committed)
            }
            Kind::Lesson { answer, .. } => {
                let mut desk = self.desk.lock().unwrap_or_else(PoisonError::into_inner);
                let mut lesson = Lesson::new(&mut desk, session, transport, now);
                let result = answer(&mut lesson, args.as_ref());
                // ⚠ What it did stands whether or not it answered: a gesture
                // that landed before a refusal is still in the project.
                let (cues, committed, replaced) = lesson.finish();
                let response = match result {
                    Ok(ok) => Response::Ok { id, ok },
                    Err(error) => Response::Error { id, error },
                };
                Answer {
                    response,
                    committed,
                    replaced,
                    cues,
                }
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
