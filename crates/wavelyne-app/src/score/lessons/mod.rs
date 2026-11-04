//! ⛔⛔⛔ **THE LESSONS, BEHIND HANDSCORE'S OWN COMMANDS** — Phase M5: TASK-401
//! (the engine and the day player), TASK-402 (the making steps), TASK-403
//! (*Show me*), TASK-406 (the grade), TASK-407 (history and the portfolio),
//! TASK-408 (the classics and the passages).
//!
//! Freally Handscore's page asks for its lessons with its own commands
//! (`lessons_*`, `classics_*`, `song_version*`) through the one bridge
//! (`score::Bridge`), and is answered **in Handscore's own shapes**, so its
//! stores (`src/state/lessons.ts` there) come over unchanged. What answers is
//! the **desk** ([`Desk`]): the learner's stores, the lesson open, the keys it
//! hears — the one piece of the bridge with state of its own.
//!
//! # ⛔⛔ Where a lesson works — the owner's answer (2026-11-04, FR-112)
//!
//! **The producer's project is parked, and swapped back.** `lessons_enter`
//! takes the open `Session` — its unsaved changes and its undo history — out of
//! the window's hands **whole and untouched**, and puts a **scratch project of
//! the lesson's own** in its place (`Session::scratch`): the arrangement, the
//! mixer, the piano roll and the stage all show the lesson's. `lessons_exit`
//! puts the producer's back exactly (`Session::carry_on_from` moves only the
//! seam's counters — and the machine's recent list — so every window re-reads
//! it). ⛔ Proven byte for byte by `tests/the_score_bridge_teaches.rs`
//! (`a_lesson_parks_the_producers_project_and_puts_it_back_byte_for_byte`).
//! ⛔ And the lesson's project is never saved over the parked one's file
//! (`Session::save_as`, 425.2).
//!
//! - ⛔ **A lesson waits while a room is shared**: `lessons_enter` refuses
//!   (`bridge.lessonInRoom`), and a room opened during a lesson puts the
//!   producer's project back first (`src-tauri`'s `leave_lesson`).
//! - ⛔ **Autosave, the journal and crash recovery never see the scratch**: it
//!   has no journal and no path, and the parked project's journal is flushed
//!   as it is parked and kept open — so a crash during a lesson offers the
//!   producer's work back on the next launch, and nothing of the lesson's.
//! - ⛔ **Every door that replaces the project puts the producer's back first**
//!   (`src-tauri`: New, Open, Open read-only, a recovery, a room, quitting) —
//!   a project is never opened over the parked one.
//! - ⛔ **The window says a lesson is open**: the scratch's summary carries
//!   `lesson` (`ProjectSummary::lesson`) — the producer's project's name and
//!   whether it has unsaved changes.
//!
//! # ⛔ The lesson's material is real tracks ([`scratch`])
//!
//! A Day's exercise is realized as a MIDI track on the course's instrument in
//! the scratch project, so **Wavelyne's own transport plays it** (one clock,
//! TASK-366) and **the stage follows that track** (the answer's `loaded`
//! carries the track and the stage's own reading of it, `stage_get`'s). A
//! making step's start or the learner's working song lands through Wavelyne's
//! drop path, its sections as markers, its parts on the mixer.
//!
//! # ⛔ Judging ([`run`])
//!
//! Handscore's run, ported: Wait, In time, Perform and Ask; hands separately;
//! the A/B loop; the tempo ladder; mastery and spaced review; the place to
//! continue from. ⛔ The keys are Wavelyne's MIDI input's, each with its
//! place on the transport ([`keys`]); ⛔ **a heard source plugs in** through
//! [`Ears`] — the listener's detections become the same keys (`run::heard_keys`).
//!
//! ⚠ **What a command may do is the registry's `Kind::Lesson`**: it is handed a
//! [`Lesson`] — the desk, the session (`&mut`, because entering and leaving
//! swap it) and the transport as published — and it may only **commit to the
//! scratch project**, one gesture at a time ([`Lesson::commit`] refuses the
//! producer's), and ask the transport for [`Cue`]s the Tauri command applies.

mod classics;
mod flow;
pub mod keys;
mod make;
pub mod migrate;
mod run;
mod scratch;
mod store;

use std::path::PathBuf;

use wavelyne_audio::engine::Observed;
use wavelyne_audio::transport::SUBTICKS_PER_TICK;
use wavelyne_project::journal::FlushReason;
use wavelyne_project::ops::Gesture;
use wavelyne_score::follow::heard::{self, Detection};
use wavelyne_score::lessons::day::Hands;
use wavelyne_score::lessons::progress::{Place, Progress, ReadAloud};
use wavelyne_score::lessons::song::{bar_start, last_bar};
use wavelyne_score::lessons::{self, Course};
use wavelyne_score::listen::ListenKind;
use wavelyne_score::model::beat_ticks;
use serde::Deserialize;
use serde_json::{json, Value};

pub use keys::{KeySource, Played, Shipped, Struck};
pub use migrate::BroughtOver;

use super::registry::Reading;
use super::wire::{keys as wire_keys, parse_args as parse, BridgeError};
use crate::session::{LessonOpen, Session};
use run::{Against, Mode, Practice, Run};
use store::{Portfolio, Store};

/// Wavelyne's own `words.json`, which the migration merges Handscore's into.
const WORDS_FILE: &str = super::words::FILE;

/// ⛔ **What a lesson asks of the transport**, applied by the Tauri command in
/// order once the engine has re-read the project.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// Stop rolling.
    Stop,
    /// Move the playhead, in subticks.
    Locate(u64),
    /// Roll.
    Play,
}

/// ⛔⛔ **A HEARD SOURCE** — TASK-405's listener, plugged in where Handscore's
/// was (`Desk::with_ears`). ⚠ None is plugged in by this file: until one is,
/// every run is on the keys, as Handscore's was with Listen off.
pub trait Ears: Send {
    /// Whether Listen is switched on for `course` on this computer.
    fn listens(&self, course: &str) -> bool;
    /// ⛔ Whether the lesson bar's **Monitor** is on for `course` on this
    /// computer (TASK-400's answer: off by default, remembered per course).
    fn monitors(&self, course: &str) -> bool;
    /// ⛔⛔ **The lesson's instrument track, as it is staged for `course`** —
    /// named to the listener as the one track the Monitor switch may touch
    /// from now on — and, while Monitor is on for `course`, **answered
    /// routed**: the input patched and monitored, the stock amp on a guitar's
    /// or a bass's — so the routing lands in the very `Operation` that stages
    /// the track. `None`: staged as it is.
    fn stage(
        &mut self,
        course: &str,
        track: &wavelyne_project::Track,
    ) -> Option<wavelyne_project::Track>;
    /// The lesson's track let go: the producer's project is back.
    fn unstage(&mut self);
    /// The input opened for a lesson listening for `kind`.
    ///
    /// # Errors
    /// Why it could not open — the run is then on the keys, and says why.
    fn open(&mut self, kind: ListenKind) -> Result<(), BridgeError>;
    /// A lesson's input closed.
    fn close(&mut self);
    /// What was heard since the last call, in order, onto `into` — each
    /// detection's tick on the run's own clock (the project's tick less
    /// `start`), `None` while the transport stood still.
    fn drain(&mut self, start: u64, into: &mut Vec<Detection>);
    /// The input's latency, in milliseconds: how long a take's last notes take
    /// to arrive.
    fn latency_ms(&self) -> f64;
}

/// How long past the input's latency a take heard waits before it is judged.
const SETTLE_MS: u64 = 500;

/// How long an ear drill's question may take to start playing.
const START_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

/// What a preview set aside: what it shows, and the step to put back.
struct Previewing {
    item: String,
    bpm: f32,
    /// The run's own show, to put back when the preview ends.
    put_back: Option<ShowArgs>,
}

/// ⛔ **A lesson open**: the producer's project parked, and the lesson's state.
struct Open {
    /// ⛔⛔ The producer's project, its unsaved changes and its undo history —
    /// untouched until it is put back.
    parked: Session,
    run: Option<Run>,
    /// The run's own show, as asked.
    shown: Option<ShowArgs>,
    preview: Option<Previewing>,
    /// What the stage follows.
    staged: Option<scratch::Staged>,
    /// The learner's working song is in the scratch (a song tool open).
    song_on: bool,
    /// A mixing step's loop in the scratch: its style, seed and shape.
    looped: Option<(String, u64, wavelyne_score::lessons::starts::Shape)>,
    /// ⛔ Rap & Flow's flow take: the one under way, and the last one's onsets
    /// until a making step checks them (`flow`).
    rapping: flow::Rapping,
}

/// Whether the first run's bringing-over has been done, and said.
enum Brought {
    NotYet,
    ToSay(BroughtOver),
    Said,
}

/// ⛔⛔ **THE LESSONS' DESK** — the learner's stores, the lesson open and the
/// keys it hears. One per bridge; see the module note.
pub struct Desk {
    /// Wavelyne's data folder, `None` where the machine has none.
    data: Option<PathBuf>,
    /// Handscore's, to bring its stores from.
    handscore: Option<PathBuf>,
    lessons: Store<Progress>,
    portfolio: Store<Portfolio>,
    keys: Box<dyn KeySource>,
    ears: Option<Box<dyn Ears>>,
    brought: Brought,
    open: Option<Box<Open>>,
}

impl Desk {
    /// ⛔ **The desk this machine has**: its stores in Wavelyne's data folder,
    /// Handscore's found beside it, the keys from Wavelyne's MIDI input.
    #[must_use]
    pub fn for_this_machine() -> Self {
        let data = crate::store::data_dir();
        let handscore = data.as_deref().and_then(migrate::handscore_dir);
        Self::at(data, handscore, Box::new(Shipped))
    }

    /// A desk over `data` (Wavelyne's data folder, or none: in memory),
    /// bringing Handscore's stores from `handscore`, hearing `keys`.
    #[must_use]
    pub fn at(data: Option<PathBuf>, handscore: Option<PathBuf>, keys: Box<dyn KeySource>) -> Self {
        let folder = data.as_deref().map(|dir| dir.join(store::FOLDER));
        Self {
            lessons: Store::in_dir(folder.as_deref()),
            portfolio: Store::in_dir(folder.as_deref()),
            data,
            handscore,
            keys,
            ears: None,
            brought: Brought::NotYet,
            open: None,
        }
    }

    /// ⛔ **This desk hearing through `ears`** — TASK-405's listener.
    #[must_use]
    pub fn with_ears(mut self, ears: Box<dyn Ears>) -> Self {
        self.ears = Some(ears);
        self
    }

    /// Whether a lesson is open: the producer's project parked.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// ⛔ **Handscore's stores brought over, once, before the stores are first
    /// read** — and what came kept to be said by the next `lessons_enter`.
    fn bring_over(&mut self) {
        if !matches!(self.brought, Brought::NotYet) {
            return;
        }
        self.brought = match self.data.as_deref() {
            Some(data) => migrate::bring_over(self.handscore.as_deref(), data)
                .map_or(Brought::Said, Brought::ToSay),
            None => Brought::Said,
        };
    }

    /// ⛔⛔ **The producer's project put back, if a lesson has it** — what
    /// `lessons_exit` does, and every door that replaces the project does
    /// first (`src-tauri`). Answers whether it swapped.
    pub fn leave(&mut self, session: &mut Session) -> bool {
        let Some(open) = self.open.take() else {
            return false;
        };
        self.keys.arm(false);
        if let Some(ears) = self.ears.as_mut() {
            ears.close();
            ears.unstage();
        }
        if open.song_on {
            keep_working(&self.portfolio, session);
        }
        // ⛔ The lesson's project, its run and its stage go with it.
        let scratch = std::mem::replace(session, open.parked);
        session.carry_on_from(&scratch);
        true
    }
}

/// ⛔ **What one lesson command is handed**: the desk, the session (`&mut`:
/// entering and leaving swap it), the transport as published, and what it
/// asks the transport and the engine for.
pub struct Lesson<'a> {
    desk: &'a mut Desk,
    session: &'a mut Session,
    transport: &'a Observed,
    now: i64,
    cues: Vec<Cue>,
    committed: bool,
    replaced: bool,
}

impl<'a> Lesson<'a> {
    /// A command about to be answered.
    pub(crate) fn new(
        desk: &'a mut Desk,
        session: &'a mut Session,
        transport: &'a Observed,
        now: i64,
    ) -> Self {
        Self {
            desk,
            session,
            transport,
            now,
            cues: Vec::new(),
            committed: false,
            replaced: false,
        }
    }

    /// ⛔ What it came to: the transport's cues, whether a gesture landed, and
    /// whether the project was swapped.
    pub(crate) fn finish(self) -> (Vec<Cue>, bool, bool) {
        (self.cues, self.committed, self.replaced)
    }

    /// The lesson open, or the command refused.
    fn open(&mut self, command: &str) -> Result<&mut Open, BridgeError> {
        self.desk
            .open
            .as_deref_mut()
            .ok_or_else(|| BridgeError::bad_args(command))
    }

    /// ⛔ **The working song kept to the portfolio, if a song tool has it in
    /// the scratch** — before anything takes it out of the scratch or reads
    /// it back. Answers whether one was; refused with no lesson open.
    fn keep_song(&mut self, command: &str) -> Result<bool, BridgeError> {
        let on = self.open(command)?.song_on;
        if on {
            keep_working(&self.desk.portfolio, self.session);
        }
        Ok(on)
    }

    /// ⛔⛔ **ONE GESTURE ON THE SCRATCH PROJECT — NEVER THE PRODUCER'S.**
    /// Refused unless a lesson is open and the session in the window is its
    /// scratch; committed through `Session::commit`, one `Operation`.
    fn commit(&mut self, command: &str, gesture: Gesture) -> Result<(), BridgeError> {
        if self.desk.open.is_none() || self.session.lesson().is_none() {
            return Err(BridgeError::bad_args(command));
        }
        self.commit_here(command, gesture)
    }

    /// One gesture on whatever project is open — ⚠ only for a command whose
    /// change the producer asked for in their own project (a classic opened as
    /// a project, TASK-408): one undoable `Operation`, like any other.
    fn commit_here(&mut self, command: &str, gesture: Gesture) -> Result<(), BridgeError> {
        match self.session.commit(gesture, self.now) {
            Ok(landed) => {
                self.committed |= landed.is_some();
                Ok(())
            }
            Err(error) => Err(BridgeError::new(wire_keys::REFUSED)
                .with("command", command)
                .with("reason", error.to_string())),
        }
    }

    /// The transport asked to stop.
    fn stop(&mut self) {
        self.cues.push(Cue::Stop);
    }

    /// The transport asked to roll from `tick` (the project's), or only to
    /// move there.
    fn roll_from(&mut self, tick: u64, play: bool) {
        self.cues
            .push(Cue::Locate(tick.saturating_mul(SUBTICKS_PER_TICK)));
        if play {
            self.cues.push(Cue::Play);
        }
    }

    /// Where the transport is, in the project's ticks, and whether it rolls.
    fn playhead(&self) -> (u64, bool) {
        (
            self.transport.position / SUBTICKS_PER_TICK,
            self.transport.rolling,
        )
    }

    /// ⛔ **What the stage follows, as Handscore's `loaded`** — the lesson's
    /// track and the stage's own reading of it (`stage_get`'s): its
    /// arrangement and its hands' plan, with Handscore's `Told` fields beside.
    fn told(&self, staged: scratch::Staged) -> Value {
        let reading = Reading {
            session: &*self.session,
            transport: self.transport,
            listen: None,
            lesson: self.desk.open.is_some(),
        };
        let mut asked = json!({ "trackId": staged.track.to_string() });
        if let Some(stand) = staged.stand {
            asked["instrument"] = json!(stand);
        }
        let followed = super::stage::follow(&reading, Some(&asked)).unwrap_or(Value::Null);
        let song = &followed["song"];
        json!({
            "trackId": staged.track.to_string(),
            "stand": staged.stand,
            "revision": followed["revision"],
            "arrangement": song["arrangement"],
            "handPlan": song["handPlan"],
            "match": Value::Null,
            "racks": {},
            "undo": false,
            "redo": false,
            "staged": "new",
        })
    }

    /// The keys played since the last call, as a run starting at `start`
    /// reads them.
    fn caught(&mut self, start: u64) -> Vec<keys::Caught> {
        let mut struck = Vec::new();
        self.desk.keys.drain(&mut struck);
        struck.into_iter().map(|key| key.caught(start)).collect()
    }

    /// ⛔ **What the learner played into `run` since the last call**: while the
    /// run is heard, what the input heard read as keys against `against` (the
    /// MIDI keys still sound, but are not judged — one source a run); else the
    /// MIDI keys.
    fn lesson_keys(&mut self, run: &Run, against: Against<'_>, start: u64) -> Vec<keys::Caught> {
        let caught = self.caught(start);
        let (Some(kind), Some(ears)) = (run.heard, self.desk.ears.as_mut()) else {
            return caught;
        };
        let mut heard = Vec::new();
        ears.drain(start, &mut heard);
        let mut into = Vec::new();
        run::heard_keys(run, kind, against, &heard, &mut into);
        into
    }

    /// ⛔ A take heard, ended: its last notes are still on their way for the
    /// input's latency and [`SETTLE_MS`] more — the milliseconds left, or `None`
    /// once they are in.
    fn settling(&self, settle: &mut Option<std::time::Instant>) -> Option<u32> {
        let latency = self
            .desk
            .ears
            .as_ref()
            .map_or(0.0, |ears| ears.latency_ms());
        let until = *settle.get_or_insert_with(|| {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let latency = latency.max(0.0).round() as u64;
            std::time::Instant::now() + std::time::Duration::from_millis(latency + SETTLE_MS)
        });
        let left = until.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            *settle = None;
            return None;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Some((left.as_secs_f64() * 1_000.0).ceil() as u32)
    }

    /// A lesson's input closed.
    fn listen_off(&mut self) {
        if let Some(ears) = self.desk.ears.as_mut() {
            ears.close();
        }
    }
}

/// ⛔ **The working song kept**: the scratch's arrangement read as a song by the
/// grade's rules (`grade::song_doc`), with the versions it had.
fn keep_working(portfolio: &Store<Portfolio>, session: &Session) {
    let Some(doc) = super::grade::song_doc(session.project()) else {
        return;
    };
    portfolio.update(|p| {
        let versions = p.working.take().and_then(|was| was.versions);
        p.working = Some(wavelyne_score::song::SongDoc { versions, ..doc });
    });
}

/// A command that takes none.
fn none(command: &str, args: Option<&Value>) -> Result<(), BridgeError> {
    super::wire::no_args(command, args)
}

/// A course by its id, or the command refused.
fn course_of(command: &str, id: &str) -> Result<&'static Course, BridgeError> {
    lessons::course(id).ok_or_else(|| BridgeError::bad_args(command))
}

/// Course `c`'s map, its Listen and Monitor switches as the listener keeps
/// them.
fn course_map(desk: &Desk, progress: &Progress, c: &'static Course) -> Value {
    let mut view = run::course_view(progress, c);
    view.listen = desk.ears.as_ref().is_some_and(|ears| ears.listens(c.id));
    view.monitor = desk.ears.as_ref().is_some_and(|ears| ears.monitors(c.id));
    json!(view)
}

// ---------------------------------------------------------------------------
// Entering and leaving.

/// ⛔ **`lessons_enter`**: the producer's project parked and the lesson's own
/// in its place (once), the course map sent — with, the first time, what came
/// over from Handscore (`broughtOver`).
pub(super) fn enter(lesson: &mut Lesson<'_>, args: Option<&Value>) -> Result<Value, BridgeError> {
    none(ENTER, args)?;
    lesson.desk.bring_over();
    if lesson.desk.open.is_none() {
        if lesson.session.sharing() {
            return Err(BridgeError::new(LESSON_IN_ROOM));
        }
        let summary = lesson.session.summary();
        let scratch = lesson.session.scratch(
            lesson.now,
            LessonOpen {
                producer: summary.name,
                producer_dirty: summary.dirty,
            },
        );
        let mut parked = std::mem::replace(lesson.session, scratch);
        // ⛔ What the journal holds of the producer's work reaches the disk
        // now: a crash during the lesson offers it back.
        parked.flush(FlushReason::Closing);
        lesson.desk.open = Some(Box::new(Open {
            parked,
            run: None,
            shown: None,
            preview: None,
            staged: None,
            song_on: false,
            looped: None,
            rapping: flow::Rapping::default(),
        }));
        lesson.replaced = true;
        lesson.stop();
    }
    let progress = lesson.desk.lessons.read();
    let mut map = course_map(lesson.desk, &progress, run::last_course(&progress));
    if let Brought::ToSay(said) = std::mem::replace(&mut lesson.desk.brought, Brought::Said) {
        map["broughtOver"] = json!(said);
    }
    Ok(map)
}

/// ⛔ The command that enters a lesson — what `Bridge::enters_a_lesson` looks
/// for (425.2, AR9).
pub const ENTER: &str = "lessons_enter";
/// The refusal of a lesson while a room is shared.
pub const LESSON_IN_ROOM: &str = "bridge.lessonInRoom";
/// The refusal of a making step whose start this build does not have.
pub const START_MISSING: &str = "bridge.startMissing";

/// ⛔ **`lessons_exit`**: nothing listened to, the transport still, and the
/// producer's project back exactly.
pub(super) fn exit(lesson: &mut Lesson<'_>, args: Option<&Value>) -> Result<Value, BridgeError> {
    none("lessons_exit", args)?;
    if lesson.desk.leave(lesson.session) {
        lesson.replaced = true;
        lesson.stop();
    }
    Ok(Value::Null)
}

// ---------------------------------------------------------------------------
// The map, a Day, and the learner's place.

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DayArgs {
    course: String,
    day: u16,
    today: u32,
}

/// **`lessons_day`**: one Day as the page plays it.
pub(super) fn day(lesson: &mut Lesson<'_>, args: Option<&Value>) -> Result<Value, BridgeError> {
    let asked: DayArgs = parse("lessons_day", args)?;
    let c = course_of("lessons_day", &asked.course)?;
    lesson.desk.bring_over();
    // ⚠ Read in place: a Day's view needs no copy of every course's progress.
    lesson
        .desk
        .lessons
        .with(|progress| run::day_view(c, asked.day, progress, asked.today))
        .map(|view| json!(view))
        .ok_or_else(|| BridgeError::bad_args("lessons_day"))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CourseArgs {
    course: String,
}

/// **`lessons_course`**: another course on the map, kept as the one open last.
pub(super) fn course(lesson: &mut Lesson<'_>, args: Option<&Value>) -> Result<Value, BridgeError> {
    let asked: CourseArgs = parse("lessons_course", args)?;
    let c = course_of("lessons_course", &asked.course)?;
    lesson.desk.bring_over();
    let progress = lesson.desk.lessons.update(|p| {
        p.last = Some(c.id.to_owned());
        p.clone()
    });
    Ok(course_map(lesson.desk, &progress, c))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PlaceArgs {
    course: String,
    place: Place,
}

/// **`lessons_place_set`**: a place the page can come back to — *Continue*
/// resumes exactly there.
pub(super) fn place_set(
    lesson: &mut Lesson<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    let asked: PlaceArgs = parse("lessons_place_set", args)?;
    let c = course_of("lessons_place_set", &asked.course)?;
    if c.day(asked.place.day).is_none() || asked.place.word > 100_000 {
        return Err(BridgeError::bad_args("lessons_place_set"));
    }
    lesson.desk.lessons.update(|p| {
        p.course(c.id).place = Some(asked.place);
        p.last = Some(c.id.to_owned());
    });
    Ok(Value::Null)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ClockArgs {
    course: String,
    day: u16,
    seconds: u32,
    today: u32,
}

/// **`lessons_clock_add`**: time practised, sent every few seconds.
pub(super) fn clock_add(
    lesson: &mut Lesson<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    let asked: ClockArgs = parse("lessons_clock_add", args)?;
    let c = course_of("lessons_clock_add", &asked.course)?;
    // Sent every few seconds: more than ten minutes at once is not a lesson's.
    if c.day(asked.day).is_none() || asked.seconds > 600 {
        return Err(BridgeError::bad_args("lessons_clock_add"));
    }
    Ok(json!(lesson.desk.lessons.update(|p| {
        let course = p.course(c.id);
        course.clocks.add(asked.day, asked.seconds, asked.today);
        course.clocks.clone()
    })))
}

/// **`lessons_read_aloud_set`**: Read Aloud's switch, voice and pace.
pub(super) fn read_aloud_set(
    lesson: &mut Lesson<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    let mut asked: ReadAloud = parse("lessons_read_aloud_set", args)?;
    if asked.voice.as_ref().is_some_and(|v| v.len() > 256) || !asked.pace.is_finite() {
        return Err(BridgeError::bad_args("lessons_read_aloud_set"));
    }
    asked.pace = asked.pace.clamp(0.5, 2.0);
    lesson.desk.lessons.update(|p| p.read_aloud = asked);
    Ok(Value::Null)
}

// ---------------------------------------------------------------------------
// A run: shown, waited for, taken, asked.

/// How an exercise comes on stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum ShowMode {
    /// Demonstrated: nothing listened to.
    Watch,
    /// The music waits for the right keys.
    Wait,
    /// In tempo after a count-in, judged.
    Timed,
    /// Played through once, judged with a summary.
    Perform,
    /// An ear drill, a question at a time.
    Ask,
}

/// `lessons_show`'s arguments: Handscore's, field for field.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ShowArgs {
    day: u16,
    item: String,
    mode: ShowMode,
    #[serde(default)]
    hands: Option<Hands>,
    #[serde(default)]
    from: Option<u16>,
    #[serde(default)]
    to: Option<u16>,
    #[serde(default)]
    bpm: Option<f32>,
    #[serde(default)]
    reps: u8,
    #[serde(default)]
    review: bool,
}

/// What the scratch is asked to hold for a run's stage.
struct OnStage<'s> {
    song: &'s wavelyne_score::lessons::song::LessonSong,
    meter: (u8, u8),
    pickup: u32,
    length: u32,
    looping: Option<(u32, u32)>,
    click: bool,
}

/// ⛔ **The exercise on the scratch's one track**, the stage following it.
fn put_on(
    lesson: &mut Lesson<'_>,
    command: &str,
    run: &Run,
    on: &OnStage<'_>,
) -> Result<scratch::Staged, BridgeError> {
    let asked = scratch::Exercise {
        song: on.song,
        course: run.course,
        bpm: run.bpm,
        meter: on.meter,
        pickup: on.pickup,
        length: on.length,
        looping: on.looping,
        click: on.click,
        name: run.course.id,
    };
    // ⛔ The learner's track staged with the listener — routed, in this very
    // gesture, while Monitor is on for the course (TASK-400's answer).
    let ears = &mut lesson.desk.ears;
    let (gesture, staged) = scratch::exercise(lesson.session.project(), &asked, |track| {
        ears.as_mut()
            .and_then(|ears| ears.stage(asked.course.id, track))
    });
    // A song tool's working song leaves the scratch: kept first.
    lesson.keep_song(command)?;
    lesson.commit(command, gesture)?;
    let open = lesson.open(command)?;
    open.song_on = false;
    open.looped = None;
    open.staged = Some(staged);
    Ok(staged)
}

/// ⛔ **`lessons_show`**: an exercise of a Day on stage — demonstrated, or
/// played by the learner in Wait mode or in tempo after a bar's count-in, the
/// other hand on the stage, over the bars asked (the A/B loop), at the tempo
/// asked (the ladder's rung when none is).
pub(super) fn show(lesson: &mut Lesson<'_>, args: Option<&Value>) -> Result<Value, BridgeError> {
    let asked: ShowArgs = parse("lessons_show", args)?;
    show_as(lesson, &asked)
}

/// ⛔ **The exercise `item` asks for, if Day `day` of its course has it and a
/// tempo asked is one a lesson plays at** (20–300 BPM) — what `lessons_show`
/// and `lessons_preview` both check before anything moves.
fn askable(
    day: u16,
    item: &str,
    bpm: Option<f32>,
) -> Option<&'static wavelyne_score::lessons::day::Exercise> {
    let (c, _, exercise) = lessons::item(item)?;
    (c.day(day).is_some() && !bpm.is_some_and(|b| !(20.0..=300.0).contains(&b))).then_some(exercise)
}

#[allow(clippy::too_many_lines)]
fn show_as(lesson: &mut Lesson<'_>, asked: &ShowArgs) -> Result<Value, BridgeError> {
    let refused = || BridgeError::bad_args("lessons_show");
    lesson.open("lessons_show")?.preview = None;
    let exercise = askable(asked.day, &asked.item, asked.bpm)
        .filter(|_| !matches!((asked.from, asked.to), (Some(a), Some(b)) if a > b))
        .ok_or_else(refused)?;
    let along = exercise.along;
    let hands = match (asked.hands.unwrap_or(Hands::Both), along, asked.mode) {
        (Hands::Both, Some(Hands::Right), mode) if mode != ShowMode::Watch => Hands::Left,
        (Hands::Both, Some(Hands::Left), mode) if mode != ShowMode::Watch => Hands::Right,
        (h, _, _) => h,
    };
    let bars = match (asked.from, asked.to) {
        (Some(a), Some(b)) => Some((a, b)),
        (Some(a), None) => Some((a, u16::MAX)),
        (None, Some(b)) => Some((0, b)),
        (None, None) => None,
    };
    let practice = Practice {
        hands,
        bars,
        bpm: asked.bpm,
    };
    let mode = match asked.mode {
        ShowMode::Watch | ShowMode::Wait | ShowMode::Ask => Mode::Shown,
        ShowMode::Timed | ShowMode::Perform => Mode::Take,
    };
    let mut run = lesson
        .desk
        .lessons
        .with(|progress| {
            Run::new(
                asked.day,
                &asked.item,
                practice,
                mode,
                asked.reps,
                asked.review,
                progress,
            )
        })
        .ok_or_else(refused)?;
    // The same step again keeps its count of correct takes.
    if let Some(before) = lesson.open("lessons_show")?.run.as_ref() {
        let in_tempo = |r: &Run| matches!(r.mode, Mode::Take);
        if before.item == run.item
            && before.reps == run.reps
            && before.review == run.review
            && in_tempo(before) == in_tempo(&run)
        {
            run.streak = before.streak;
        }
    }
    // Listening: the run heard where Listen is on for its course and the
    // exercise can be heard; else on the keys.
    let mut heard = (asked.mode != ShowMode::Watch
        && lesson
            .desk
            .ears
            .as_ref()
            .is_some_and(|ears| ears.listens(run.course.id)))
    .then(|| run.course.listens_to(run.exercise, &run.full))
    .flatten();
    let mut listen_failed = None;
    if let (Some(kind), Some(ears)) = (heard, lesson.desk.ears.as_mut()) {
        match ears.open(kind) {
            Ok(()) => run.check = heard::by_ear(&run.check),
            Err(failed) => {
                listen_failed = Some(failed);
                heard = None;
            }
        }
    }
    if heard.is_none() {
        lesson.listen_off();
    }
    run.heard = heard;
    lesson.desk.keys.arm(false);
    lesson.stop();
    // ⚠ An ear drill's first question on stage, or the exercise: what the page
    // is told is one shape either way — the drill says how many questions it
    // asks where another mode says whether its first keys are given.
    let (loaded, next, given, count_in) = if asked.mode == ShowMode::Ask {
        run.exercise.ear.as_ref().ok_or_else(refused)?;
        let waiter = run.answer_waiter(0).ok_or_else(refused)?;
        run.mode = Mode::Ask(Box::new(run::Asking::new(waiter)));
        (ask_question(lesson, &run, 0)?, Value::Null, None, 0)
    } else {
        // What sounds: all of it, demonstrated; while the learner plays one
        // hand, the other.
        let sounding = if asked.mode != ShowMode::Watch && hands != Hands::Both {
            &run.stage
        } else {
            &run.score
        };
        let mut song = lessons::song::song(sounding, &asked.item, run.bpm);
        if hands == Hands::Both && asked.mode != ShowMode::Watch {
            // The learner plays all of it: the stage plays nothing of a
            // keyboard's (a drum pattern and a guitar's notes stay, for the
            // pads' and the neck's guides).
            if song.fretted.is_none() && song.drummer.is_none() {
                song.arrangement.parts.clear();
            }
            song.unplayed = true;
        }
        let take = matches!(asked.mode, ShowMode::Timed | ShowMode::Perform);
        let staged = put_on(
            lesson,
            "lessons_show",
            &run,
            &OnStage {
                song: &song,
                meter: run.score.meter,
                pickup: run.score.pickup,
                length: run.score.length,
                // ⚠ A demonstration loops; a take is played once.
                looping: (asked.mode == ShowMode::Watch).then_some((0, run.score.length.max(1))),
                click: take,
            },
        )?;
        let loaded = lesson.told(staged);
        let (mut next, mut given_first) = (Value::Null, false);
        let count_in = match asked.mode {
            ShowMode::Watch | ShowMode::Ask => {
                lesson.roll_from(staged.start, true);
                0
            }
            ShowMode::Wait => {
                let waiter = run.waiter();
                next = json!(waiter.next());
                let given = run.given_groups(&run.score);
                given_first = given.first().copied().unwrap_or(false);
                run.mode = Mode::Wait { waiter, given };
                lesson.roll_from(staged.start, false);
                lesson.desk.keys.arm(true);
                0
            }
            ShowMode::Timed | ShowMode::Perform => {
                // ⛔ The count-in is the scratch's bar 1, with the click.
                lesson.roll_from(0, true);
                lesson.desk.keys.arm(true);
                u32::try_from(staged.start).unwrap_or(u32::MAX)
            }
        };
        (loaded, next, Some(given_first), count_in)
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let mut reply = json!({
        "loaded": loaded,
        "bpm": run.bpm.round() as u16,
        "reps": run.reps,
        "streak": run.streak.right,
        "next": next,
        "countIn": count_in,
        "length": run.score.length,
        "listen": heard,
        "listenFailed": listen_failed,
    });
    match given {
        Some(given) => reply["given"] = json!(given),
        None => reply["questions"] = json!(run.full.questions.len()),
    }
    let open = lesson.open("lessons_show")?;
    open.run = Some(run);
    open.shown = Some(asked.clone());
    Ok(reply)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TodayArgs {
    today: u32,
}

/// The run open and the exercise's start, or nothing — taken out of the
/// desk while it is judged, and put back.
fn take_run(lesson: &mut Lesson<'_>) -> Option<(Run, u64)> {
    let open = lesson.desk.open.as_deref_mut()?;
    let run = open.run.take()?;
    let start = open.staged.map_or(0, |staged| staged.start);
    Some((run, start))
}

/// The run put back.
fn put_back(lesson: &mut Lesson<'_>, run: Run) {
    if let Some(open) = lesson.desk.open.as_deref_mut() {
        open.run = Some(run);
    }
}

/// ⛔ **`lessons_wait_status`**: Wait mode's keys so far — the next keys to
/// light, a wrong key marked, and at its end the run judged.
pub(super) fn wait_status(
    lesson: &mut Lesson<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    let asked: TodayArgs = parse("lessons_wait_status", args)?;
    let idle = json!({ "next": null, "wrong": null, "done": false });
    let Some((mut run, start)) = take_run(lesson) else {
        return Ok(idle);
    };
    let Mode::Wait { waiter, .. } = &run.mode else {
        lesson.caught(start);
        put_back(lesson, run);
        return Ok(idle);
    };
    // ⚠ Read against the waiter in place: the run is the desk's no longer
    // (`take_run`), so nothing else borrows it.
    let fresh = lesson.lesson_keys(&run, Against::Waiter(waiter), start);
    let Mode::Wait { waiter, given } = &mut run.mode else {
        put_back(lesson, run);
        return Ok(idle);
    };
    let (wrong, done) = run::wait_on(waiter, &fresh);
    let next = waiter.next().map(<[u8]>::to_vec);
    if !done {
        let given = given.get(waiter.at()).copied().unwrap_or(false);
        put_back(lesson, run);
        return Ok(json!({ "next": next, "wrong": wrong, "done": false, "given": given }));
    }
    lesson.desk.keys.arm(false);
    lesson.listen_off();
    let (summary, correct) = run::judge_wait(waiter);
    run.mode = Mode::Shown;
    let outcome = lesson
        .desk
        .lessons
        .update(|p| run::settle(&mut run, summary, correct, p, asked.today));
    put_back(lesson, run);
    Ok(json!({ "next": null, "wrong": wrong, "done": true, "outcome": outcome }))
}

/// ⛔ **`lessons_take_status`**: a take under way — counting in (the beats
/// left) or playing (the tick it is at), on Wavelyne's transport.
pub(super) fn take_status(
    lesson: &mut Lesson<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    none("lessons_take_status", args)?;
    let (at, _) = lesson.playhead();
    let Some(open) = lesson.desk.open.as_deref() else {
        return Ok(json!({ "state": "idle" }));
    };
    let (Some(run), Some(staged)) = (open.run.as_ref(), open.staged) else {
        return Ok(json!({ "state": "idle" }));
    };
    let beat = u64::from(beat_ticks(run.score.meter).max(1));
    let counting = at < staged.start;
    Ok(json!({
        "state": if counting { "counting" } else { "playing" },
        "beatsLeft": if counting { (staged.start - at).div_ceil(beat) } else { 0 },
        "tick": at.saturating_sub(staged.start),
        "length": run.score.length,
    }))
}

/// ⛔ **`lessons_take_stop`**: a take ends — the transport stops and the take
/// is judged: its summary (the bar, the beat and the fix), the streak, the
/// ladder's next rung, the review schedule and the Day passed. A take heard
/// answers `{ settling: ms }` until its last notes are in.
pub(super) fn take_stop(
    lesson: &mut Lesson<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    let asked: TodayArgs = parse("lessons_take_stop", args)?;
    lesson.stop();
    let refused = || BridgeError::bad_args("lessons_take_stop");
    let (mut run, start) = take_run(lesson).ok_or_else(refused)?;
    if !matches!(run.mode, Mode::Take) {
        put_back(lesson, run);
        return Err(refused());
    }
    if run.heard.is_some() {
        let mut settle = run.settle.take();
        if let Some(ms) = lesson.settling(&mut settle) {
            run.settle = settle;
            put_back(lesson, run);
            return Ok(json!({ "settling": ms }));
        }
    }
    run.keys = lesson.lesson_keys(&run, Against::Take, start);
    lesson.desk.keys.arm(false);
    lesson.listen_off();
    let (summary, correct) = run::judge_take(&run);
    let outcome = lesson
        .desk
        .lessons
        .update(|p| run::settle(&mut run, summary, correct, p, asked.today));
    put_back(lesson, run);
    Ok(json!(outcome))
}

/// Question `q` of `run` on stage and played once.
fn ask_question(lesson: &mut Lesson<'_>, run: &Run, q: usize) -> Result<Value, BridgeError> {
    let Some(score) = run.question_score(q) else {
        return Ok(Value::Null);
    };
    lesson.desk.keys.arm(false);
    let song = lessons::song::song(&score, &run.item, run.bpm);
    let staged = put_on(
        lesson,
        "lessons_show",
        run,
        &OnStage {
            song: &song,
            meter: score.meter,
            pickup: score.pickup,
            length: score.length,
            looping: None,
            click: false,
        },
    )?;
    lesson.roll_from(staged.start, true);
    Ok(lesson.told(staged))
}

/// Question `q`'s answer begun: a rhythm's after a bar's count-in on a silent
/// stage, any other's waited for key by key.
fn ask_answer(lesson: &mut Lesson<'_>, run: &mut Run, q: usize) -> Result<Value, BridgeError> {
    lesson.stop();
    let start = lesson
        .desk
        .open
        .as_deref()
        .and_then(|o| o.staged)
        .map_or(0, |s| s.start);
    lesson.caught(start);
    run.keys.clear();
    if !run.timed() {
        lesson.desk.keys.arm(true);
        return Ok(Value::Null);
    }
    let Some(answer) = run.answer_score(q) else {
        return Ok(Value::Null);
    };
    let mut silent = lessons::song::song(&answer, &run.item, run.bpm);
    silent.arrangement.parts.clear();
    silent.arrangement.drums = None;
    let staged = put_on(
        lesson,
        "lessons_ask_status",
        run,
        &OnStage {
            song: &silent,
            meter: answer.meter,
            pickup: answer.pickup,
            length: answer.length,
            looping: None,
            click: true,
        },
    )?;
    lesson.desk.keys.arm(true);
    lesson.roll_from(0, true);
    Ok(lesson.told(staged))
}

/// ⛔ **`lessons_ask_status`**: how an ear drill stands — the stage asking
/// question `q`, the learner answering it, and after the last the drill
/// judged.
#[allow(clippy::too_many_lines)]
pub(super) fn ask_status(
    lesson: &mut Lesson<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    let asked: TodayArgs = parse("lessons_ask_status", args)?;
    let idle = json!({ "state": "idle" });
    let Some((mut run, start)) = take_run(lesson) else {
        return Ok(idle);
    };
    let Mode::Ask(mut asking) = std::mem::replace(&mut run.mode, Mode::Shown) else {
        put_back(lesson, run);
        return Ok(idle);
    };
    let n = run.full.questions.len();
    let q = asking.q();
    let timed = run.timed();
    let (at, rolling) = lesson.playhead();
    let length = u64::from(if asking.answering {
        asking.length
    } else {
        run.question_score(q).map_or(0, |s| s.length)
    });
    // ⚠ Wavelyne's transport rolls on past the end: the end is the stage's.
    let past_end = rolling && at >= start + length;
    let playing = rolling && !past_end;
    if past_end {
        lesson.stop();
    }
    if playing {
        asking.started = true;
    }
    let mut reply = Value::Null;
    // ⛔⛔ 425.2's last batch (AR16''): a question whose stage was refused is
    // staged again first, and asked from then. ▶ The run went back with the
    // wait for its question started and nothing staged it again: once that
    // wait ran out (`START_WAIT`) the drill took the answer to a question the
    // learner never heard. ⚠ Refused again, the drill is kept as it stood.
    if asking.unstaged && !asking.answering {
        run.mode = Mode::Ask(asking);
        let staged = ask_question(lesson, &run, q);
        if let (Ok(_), Mode::Ask(asking)) = (&staged, &mut run.mode) {
            asking.unstaged = false;
            asking.ask_again();
        }
        put_back(lesson, run);
        let loaded = staged?;
        return Ok(json!({ "state": "asking", "q": q, "of": n, "loaded": loaded }));
    }
    let answered = if !asking.answering {
        let given_up = asking.asked.elapsed() >= START_WAIT;
        if playing || (!asking.started && !given_up) {
            run.mode = Mode::Ask(asking);
            put_back(lesson, run);
            return Ok(json!({ "state": "asking", "q": q, "of": n }));
        }
        // ⛔ 425.2 (AR16): the answer staged first, and only then the drill
        // marked answering — a stage refused puts the run back as it stood,
        // to be staged on the next status, never dropped with the refusal.
        reply = match ask_answer(lesson, &mut run, q) {
            Ok(reply) => reply,
            Err(error) => {
                run.mode = Mode::Ask(asking);
                put_back(lesson, run);
                return Err(error);
            }
        };
        asking.answering = true;
        asking.missed = false;
        asking.ask_again();
        if let Some(answer) = run.answer_score(q) {
            asking.length = answer.length;
            asking.given = run.given_groups(&answer);
        }
        if let Some(w) = run.answer_waiter(q) {
            asking.waiter = w;
        }
        false
    } else if timed {
        let over = (asking.started && !playing) || asking.settle.is_some();
        let settling = over && run.heard.is_some() && {
            let mut settle = asking.settle.take();
            let left = lesson.settling(&mut settle);
            asking.settle = settle;
            left.is_some()
        };
        if over && !settling {
            lesson.stop();
            let keys = lesson.lesson_keys(&run, Against::Answer(q), start);
            run.keys.extend(keys);
            asking.right.push(run.judge_tapped(q));
            true
        } else {
            false
        }
    } else {
        let fresh = lesson.lesson_keys(&run, Against::Waiter(&asking.waiter), start);
        let (wrong, done) = run::wait_on(&mut asking.waiter, &fresh);
        if wrong.is_some() {
            asking.missed = true;
        }
        if done {
            asking.right.push(!asking.missed);
            true
        } else {
            let given = asking
                .given
                .get(asking.waiter.at())
                .copied()
                .unwrap_or(false);
            let next = given
                .then(|| asking.waiter.next().map(<[u8]>::to_vec))
                .flatten();
            run.mode = Mode::Ask(asking);
            put_back(lesson, run);
            return Ok(
                json!({ "state": "answering", "q": q, "of": n, "next": next, "wrong": wrong }),
            );
        }
    };
    if !answered {
        let next = asking
            .given
            .first()
            .copied()
            .unwrap_or(false)
            .then(|| asking.waiter.next().map(<[u8]>::to_vec))
            .flatten();
        run.mode = Mode::Ask(asking);
        put_back(lesson, run);
        return Ok(json!({ "state": "answering", "q": q, "of": n, "next": next, "loaded": reply }));
    }
    lesson.desk.keys.arm(false);
    if asking.q() < n {
        asking.answering = false;
        asking.ask_again();
        let q = asking.q();
        run.mode = Mode::Ask(asking);
        // ⛔ 425.2 (AR16): and a question's stage refused puts the run back too
        // — the next question waits to be asked, its drill kept, and is staged
        // again on the next status (AR16'').
        let loaded = match ask_question(lesson, &run, q) {
            Ok(loaded) => loaded,
            Err(error) => {
                if let Mode::Ask(asking) = &mut run.mode {
                    asking.unstaged = true;
                }
                put_back(lesson, run);
                return Err(error);
            }
        };
        put_back(lesson, run);
        return Ok(json!({ "state": "asking", "q": q, "of": n, "loaded": loaded }));
    }
    lesson.listen_off();
    let (summary, correct) = run::judge_ask(&asking, &run.check);
    run.mode = Mode::Ask(asking);
    let outcome = lesson
        .desk
        .lessons
        .update(|p| run::settle(&mut run, summary, correct, p, asked.today));
    run.mode = Mode::Shown;
    put_back(lesson, run);
    Ok(json!({ "state": "done", "q": n, "of": n, "outcome": outcome }))
}

// ---------------------------------------------------------------------------
// Show me (TASK-403).

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PreviewArgs {
    day: u16,
    item: String,
    #[serde(default)]
    bpm: Option<f32>,
    #[serde(default)]
    from: Option<u16>,
    #[serde(default)]
    to: Option<u16>,
}

/// The step's own marks on a preview's timeline.
fn preview_marks(run: &Run) -> Vec<Value> {
    let score = &run.score;
    let last = last_bar(score);
    let mut marks: Vec<(u32, &str, Option<String>)> = Vec::new();
    marks.extend(
        score
            .symbols
            .iter()
            .map(|(tick, symbol)| (*tick, "symbol", Some(symbol.clone()))),
    );
    marks.extend(
        score
            .dynamics
            .iter()
            .map(|(tick, dynamic)| (*tick, "dynamic", Some((*dynamic).to_owned()))),
    );
    marks.extend(
        run.exercise
            .breathe
            .iter()
            .filter(|&&bar| bar < last)
            .map(|&bar| (bar_start(score, bar + 1), "breathe", None)),
    );
    if run.exercise.rit > 0 {
        let from = (last + 1)
            .saturating_sub(u16::from(run.exercise.rit))
            .max(1);
        marks.push((bar_start(score, from), "rit", None));
    }
    marks.sort_by_key(|m| m.0);
    marks
        .into_iter()
        .map(|(tick, kind, text)| json!({ "tick": tick, "kind": kind, "text": text }))
        .collect()
}

/// ⛔ **`lessons_preview`** (*Show me*, TASK-403): the step's exercise on the
/// stage as the lesson wants it played — demonstrated through the transport,
/// looped and slowed as asked, ⛔ **nothing listened to or judged**, the run's
/// place (its streak) kept for when the preview ends.
pub(super) fn preview(lesson: &mut Lesson<'_>, args: Option<&Value>) -> Result<Value, BridgeError> {
    let asked: PreviewArgs = parse("lessons_preview", args)?;
    let refused = || BridgeError::bad_args("lessons_preview");
    askable(asked.day, &asked.item, asked.bpm).ok_or_else(refused)?;
    lesson.open("lessons_preview")?;
    let practice = Practice {
        hands: Hands::Both,
        bars: None,
        bpm: asked.bpm,
    };
    let run = lesson
        .desk
        .lessons
        .with(|progress| {
            Run::new(
                asked.day,
                &asked.item,
                practice,
                Mode::Shown,
                1,
                false,
                progress,
            )
        })
        .ok_or_else(refused)?;
    // An ear drill's answers are never shown before they are asked.
    if run.exercise.ear.is_some() {
        return Err(refused());
    }
    let score = &run.score;
    let first = u16::from(score.pickup == 0);
    let last = last_bar(score);
    let end_of = |bar: u16| {
        if bar >= last {
            score.length
        } else {
            bar_start(score, bar + 1)
        }
    };
    let region = match (asked.from, asked.to) {
        (None, None) => None,
        (Some(from), Some(to)) if first <= from && from <= to && to <= last => {
            Some((bar_start(score, from), end_of(to)))
        }
        _ => return Err(refused()),
    };
    // ⛔ Nothing listened to, nothing caught: the run's place kept, its judging
    // off.
    lesson.desk.keys.arm(false);
    lesson.listen_off();
    let same = {
        let open = lesson.open("lessons_preview")?;
        if let Some(run) = open.run.as_mut() {
            run.mode = Mode::Shown;
        }
        let same = open
            .preview
            .as_ref()
            .is_some_and(|p| p.item == asked.item && p.bpm.to_bits() == run.bpm.to_bits());
        let put_back = match open.preview.take() {
            Some(before) => before.put_back,
            None => open.shown.clone(),
        };
        open.preview = Some(Previewing {
            item: asked.item.clone(),
            bpm: run.bpm,
            put_back,
        });
        same
    };
    // ⚠ A preview always loops: the region asked, else the whole step.
    let (from, to) = region.unwrap_or((0, score.length.max(1)));
    let loaded = if same {
        // The stage as it is: only the stretch looped changes.
        if let Some(staged) = lesson.open("lessons_preview")?.staged {
            let span = (
                staged.start + u64::from(from),
                staged.start + u64::from(to.max(from + 1)),
            );
            lesson.commit(
                "lessons_preview",
                wavelyne_project::ops::set_loop(span.0, span.1, true),
            )?;
        }
        Value::Null
    } else {
        let song = lessons::song::song(score, &asked.item, run.bpm);
        let staged = put_on(
            lesson,
            "lessons_preview",
            &run,
            &OnStage {
                song: &song,
                meter: score.meter,
                pickup: score.pickup,
                length: score.length,
                looping: Some((from, to)),
                click: false,
            },
        )?;
        lesson.stop();
        lesson.roll_from(staged.start + u64::from(from), true);
        lesson.told(staged)
    };
    let bars: Vec<u32> = (first..=last).map(|bar| bar_start(score, bar)).collect();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let bpm = run.bpm.round() as u16;
    Ok(json!({
        "loaded": loaded,
        "bpm": bpm,
        "length": score.length,
        "firstBar": first,
        "barTicks": bars,
        "marks": preview_marks(&run),
        "loop": region.map(|(from, to)| [from, to]),
    }))
}

/// ⛔ **`lessons_preview_end`**: the step back as it was — the run's exercise
/// on the stage again, the transport still; `null` with nothing on before.
pub(super) fn preview_end(
    lesson: &mut Lesson<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    none("lessons_preview_end", args)?;
    let Some(before) = lesson
        .desk
        .open
        .as_deref_mut()
        .and_then(|open| open.preview.take())
    else {
        return Ok(Value::Null);
    };
    lesson.stop();
    match before.put_back {
        Some(shown) => {
            // ⚠ Shown again, its streak kept (the same step), still: only the
            // stage is put back — nothing rolls until the learner asks.
            let mut reply = show_as(lesson, &shown)?;
            lesson.cues.retain(|cue| *cue != Cue::Play);
            lesson.stop();
            Ok(reply["loaded"].take())
        }
        None => {
            let gesture = scratch::emptied(lesson.session.project());
            lesson.commit("lessons_preview_end", gesture)?;
            lesson.open("lessons_preview_end")?.staged = None;
            Ok(Value::Null)
        }
    }
}

/// The handlers of `make` and `classics`, re-exported to the registry.
pub(super) use classics::{classic_load, classics_list, fixture_load, fixtures_list};
pub(super) use flow::{flow_take_start, flow_take_status, flow_take_stop};
pub(super) use make::{
    chart, intended, make_check, make_start, notebook, notebook_pages, song_version_diff,
    song_version_keep, song_version_restore, song_versions,
};
