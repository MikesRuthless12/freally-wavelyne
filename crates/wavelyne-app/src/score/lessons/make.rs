//! ⛔⛔ **THE MAKING STEPS: WAVELYNE'S OWN TOOLS, IN THE LESSON'S PROJECT** —
//! TASK-402, TASK-406 (*intended*), TASK-407 (the working song, its versions,
//! the notebook) — Handscore's `bridge/lesson_mode.rs`, re-pointed.
//!
//! The owner's map (2026-11-04): Handscore's **Song view → the arrangement**
//! (its sections as the arrangement's markers); its **lyric lane and flow grid
//! → the Lyric Lane and its flow grid**; its **mixer → Wavelyne's mixer**; its
//! **notebook → a page inside the Lessons panel**, kept with the portfolio. So
//! a making step opens its work **in the scratch project**:
//!
//! - **the song tools** (`song`, `lyrics`, `flow`): the learner's **working
//!   song** — the portfolio's, landed as tracks and markers — or, empty or
//!   asked afresh, **the step's start** (baked once, TASK-401A,
//!   `wavelyne_score::lessons::starts`), landed through the drop path. ⛔ The
//!   song it replaces is kept as a version of the new one (*Before Day N*).
//! - **the mixer**: the step's loop, `bars` long, on the scratch's mixer — kept
//!   when the next step asks for the same loop.
//! - **the notebook**: its page, from the portfolio.
//!
//! `lessons_make_check` runs Handscore's checks (`lessons::make`,
//! `lessons::work`) **on the scratch project**: the working song read by the
//! grade's own rules (`grade::song_doc`), the mix read off Wavelyne's mixer
//! (`scratch::strips`), the notebook page. ⛔ A target marked *intended* passes.
//!
//! ⛔ **A mixing target on the print** (its peak, its loudness, its true peak,
//! a lead's loudness alone) is measured on the scratch's mix **rendered
//! offline** as an export renders it (`bounce::render_streaming`, streamed
//! into the BS.1770-5 meter `wavelyne_studio::loudness::PrintMeter`) — the
//! whole print, and each part soloed for a lead target ([`measured`]).
//! ⛔ **A pocket target** judges the last flow take rapped over the song and
//! heard by the lesson's ears (`super::flow`), once; with none, the placed
//! syllables' own pocket.

use serde::Deserialize;
use serde_json::{json, Value};
use wavelyne_project::ops;
use wavelyne_score::lessons::day::{Start, Step, Tool};
use wavelyne_score::lessons::make::Target;
use wavelyne_score::lessons::starts::{self, Shape};
use wavelyne_score::lessons::work::{self, Measured, MixWork, Work};
use wavelyne_score::lessons::{self as core_lessons, Course, DayFile};
use wavelyne_score::song::{nashville, versions, SongDoc};

use super::{none, parse, run, scratch, store, Lesson, START_MISSING};
use crate::score::wire::BridgeError;
use crate::session::Session;

/// A making step of a course's Day: the course, the Day and the step's fields.
struct Making<'a> {
    course: &'static Course,
    day: &'static DayFile,
    id: &'a str,
    tool: Tool,
    targets: &'a [String],
    minutes: Option<u8>,
    start: Option<&'a Start>,
}

fn making(course: &str, day: u16, step: &str) -> Option<Making<'static>> {
    let c = core_lessons::course(course)?;
    let d = c.day(day)?;
    d.steps.iter().find_map(|s| match s {
        Step::Make {
            id,
            tool,
            targets,
            minutes,
            start,
            ..
        } if id == step => Some(Making {
            course: c,
            day: d,
            id: id.as_str(),
            tool: *tool,
            targets: targets.as_slice(),
            minutes: *minutes,
            start: start.as_ref(),
        }),
        _ => None,
    })
}

/// ⛔ **The start's bytes, or the step's polite refusal**: its starting song
/// is not in this build (TASK-401A has not baked it).
fn start_bytes(style: &str, seed: u64, shape: Shape) -> Result<&'static [u8], BridgeError> {
    starts::bytes(style, seed, shape).ok_or_else(|| {
        BridgeError::new(START_MISSING)
            .with("style", style)
            .with("seed", seed.to_string())
    })
}

/// ⛔ **A song's SMF read as the song a check reads** — landed in a session of
/// its own (never the window's), read by the grade's rules.
fn doc_of(bytes: &[u8], author: wavelyne_project::AuthorId, now: i64) -> Option<SongDoc> {
    let template = wavelyne_project::template::Template {
        tracks: Vec::new(),
        ..wavelyne_project::template::Template::factory()
    };
    let mut aside = Session::new(author, &template, now, None);
    let gesture = scratch::song(aside.project(), bytes, "start")?;
    aside.commit(gesture, now).ok()?;
    super::super::grade::song_doc(aside.project())
}

/// What the page is told of the working song: its title and its versions.
fn song_view(lesson: &Lesson<'_>) -> Value {
    let doc = lesson.desk.portfolio.with(|p| p.working.clone());
    json!({
        "title": doc.as_ref().and_then(|d| d.title.clone()),
        "versions": doc
            .as_ref()
            .and_then(|d| d.versions.as_ref())
            .map(|v| v.iter().map(|v| v.name.clone()).collect::<Vec<_>>())
            .unwrap_or_default(),
        "sections": doc.as_ref().map_or(0, |d| d.song.sections.len()),
        "staged": "new",
    })
}

/// ⛔ **A song into the scratch as the working song** — its tracks and
/// markers, its words on the melody's Lyric Lane, its title the project's
/// name — ⛔ **one gesture, so one undo step** (a version brought back is
/// undone whole).
///
/// ⚠ The words hang on the melody track the song brings, which only exists
/// once the song has landed: they and the name are read against a copy of the
/// project with the song on it, and their edits ride in the song's gesture.
fn land_working(lesson: &mut Lesson<'_>, command: &str, doc: &SongDoc) -> Result<(), BridgeError> {
    let refused = || BridgeError::bad_args(command);
    let bytes = scratch::song_bytes(doc).ok_or_else(refused)?;
    let (kind, mut edits) =
        scratch::song(lesson.session.project(), &bytes, "song").ok_or_else(refused)?;
    let mut landed = lesson.session.project().clone();
    landed
        .commit((kind, edits.clone()), lesson.now)
        .map_err(|_| refused())?;
    if let Some((_, words)) = scratch::words(&landed, doc.words.as_deref()) {
        edits.extend(words);
    }
    if let Some(title) = doc.title.as_deref().filter(|title| *title != landed.name()) {
        edits.extend(ops::rename_project(title).1);
    }
    lesson.commit(command, (kind, edits))?;
    let open = lesson.open(command)?;
    open.song_on = true;
    open.looped = None;
    open.staged = None;
    open.run = None;
    Ok(())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MakeArgs {
    course: String,
    day: u16,
    step: String,
    #[serde(default)]
    fresh: bool,
}

/// ⛔ **`lessons_make_start`**: a making step's work brought up in the
/// scratch — the working song (its start landed when it is empty or asked
/// for), the mixer's loop (kept when it is the same), or the notebook's page.
pub(in crate::score) fn make_start(
    lesson: &mut Lesson<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    let asked: MakeArgs = parse("lessons_make_start", args)?;
    let refused = || BridgeError::bad_args("lessons_make_start");
    let m = making(&asked.course, asked.day, &asked.step).ok_or_else(refused)?;
    lesson.open("lessons_make_start")?;
    lesson.stop();
    match m.tool {
        Tool::Song | Tool::Lyrics | Tool::Flow => {
            if lesson.open("lessons_make_start")?.song_on && !asked.fresh {
                return Ok(song_view(lesson));
            }
            let was = lesson.desk.portfolio.with(|p| p.working.clone());
            let empty = was.as_ref().is_none_or(|d| d.song.sections.is_empty());
            let doc = match m.start.filter(|_| empty || asked.fresh) {
                Some(start) => {
                    let shape = Shape::for_tool(m.tool, start.bars);
                    let bytes = start_bytes(&start.style, start.seed, shape)?;
                    let mut doc =
                        doc_of(bytes, lesson.session.author(), lesson.now).ok_or_else(refused)?;
                    if let Some(mut was) = was {
                        // ⛔ The song it replaces is kept as a version of the new
                        // one — never in place of one kept before.
                        if !empty {
                            let label = format!("Before Day {}", m.day.day);
                            let _ = versions::save_new(&mut was, &label);
                        }
                        doc.versions = was.versions;
                    }
                    doc
                }
                None => was.ok_or_else(refused)?,
            };
            land_working(lesson, "lessons_make_start", &doc)?;
            lesson.desk.portfolio.update(|p| p.working = Some(doc));
            Ok(song_view(lesson))
        }
        Tool::Mixer => {
            let start = m.start.ok_or_else(refused)?;
            // ⚠ The loop by the bake's own rule (8 bars when the step says none).
            let shape = Shape::for_tool(m.tool, start.bars);
            let key = (start.style.clone(), start.seed, shape);
            if !asked.fresh && lesson.open("lessons_make_start")?.looped.as_ref() == Some(&key) {
                return Ok(json!({ "kept": true }));
            }
            let bytes = start_bytes(&start.style, start.seed, shape)?;
            lesson.keep_song("lessons_make_start")?;
            let gesture =
                scratch::song(lesson.session.project(), bytes, &start.style).ok_or_else(refused)?;
            lesson.commit("lessons_make_start", gesture)?;
            let open = lesson.open("lessons_make_start")?;
            open.looped = Some(key);
            open.song_on = false;
            open.staged = None;
            open.run = None;
            Ok(json!({ "loaded": Value::Null, "kept": false }))
        }
        Tool::Notebook => {
            let key = m.course.item_of(m.day.day, m.id);
            Ok(json!({ "text": lesson.desk.portfolio.with(|p| p.page(&key)) }))
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MakeCheckArgs {
    course: String,
    day: u16,
    step: String,
    seconds: u32,
    today: u32,
}

/// ⛔ **`lessons_make_check`**: every target on the learner's work in the
/// scratch, said as found; the step passed when each passes or is marked
/// intended, the Day with it when it is the gate.
pub(in crate::score) fn make_check(
    lesson: &mut Lesson<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    let asked: MakeCheckArgs = parse("lessons_make_check", args)?;
    let refused = || BridgeError::bad_args("lessons_make_check");
    let m = making(&asked.course, asked.day, &asked.step).ok_or_else(refused)?;
    if asked.seconds > 24 * 3600 {
        return Err(refused());
    }
    lesson.open("lessons_make_check")?;
    let parsed: Vec<Target> = m
        .targets
        .iter()
        .map(|t| Target::parse(t, m.tool))
        .collect::<Result<_, _>>()
        .map_err(|_| refused())?;
    let key = m.course.item_of(m.day.day, m.id);
    let notebook = lesson.desk.portfolio.with(|p| p.page(&key));
    // ⛔ The song as the scratch holds it now, kept to the portfolio first.
    let song_on = lesson.keep_song("lessons_make_check")?;
    let song = (m.tool.on_song() && song_on)
        .then(|| super::super::grade::song_doc(lesson.session.project()))
        .flatten();
    let mix = (m.tool == Tool::Mixer).then(|| MixWork {
        strips: scratch::strips(lesson.session.project()),
        measured: measured(lesson.session.project(), &parsed),
    });
    // ⛔ The last take rapped over the song (FR-161): its pocket checked now,
    // then let go (Handscore's FR-165).
    let rapped = if parsed.iter().any(|t| matches!(t, Target::Pocket(_))) {
        lesson.open("lessons_make_check")?.rapping.checked()
    } else {
        None
    };
    let found = work::check(
        &parsed,
        m.targets,
        &Work {
            notebook: &notebook,
            open_seconds: asked.seconds,
            minutes: m.minutes,
            song: song.as_ref(),
            mix: mix.as_ref(),
            rapped: rapped.as_deref(),
        },
    );
    // ⚠ Read in place: one step's marks, not a copy of every course's progress.
    let intended: Vec<String> = lesson
        .desk
        .lessons
        .with(|p| {
            p.courses
                .get(m.course.id)
                .and_then(|p| p.intended.get(&key))
                .cloned()
        })
        .unwrap_or_default();
    let passed = found.iter().all(|f| f.pass || intended.contains(&f.target));
    let day_passed = lesson
        .desk
        .lessons
        .update(|p| run::settle_make(m.course, m.day.day, m.id, passed, p, asked.today));
    let found: Vec<Value> = found
        .into_iter()
        .map(|f| {
            let marked = intended.contains(&f.target);
            json!({
                "target": f.target,
                "pass": f.pass,
                "key": f.key,
                "args": f.args,
                "words": f.words,
                "intended": marked,
            })
        })
        .collect();
    Ok(json!({ "found": found, "passed": passed, "dayPassed": day_passed }))
}

/// The rate the lesson's print is rendered at.
const PRINT_RATE: u32 = 48_000;
/// [`PRINT_RATE`], as the meter takes it.
const PRINT_RATE_HZ: f32 = 48_000.0;
/// How long the print rings on past its last note, in frames — one second: a
/// room's or an echo's tail is part of the mix the learner set.
const PRINT_TAIL_FRAMES: usize = 48_000;

/// ⛔⛔ **THE LESSON'S MIX, PRINTED AND MEASURED** — TASK-406, Handscore's
/// `measure_print`: the scratch project rendered offline through its own mixer
/// as an export renders it (`bounce::render_streaming`: its strips, its sends,
/// its master; ⚠ no hosted plugin — a lesson's sounds are Wavelyne's own),
/// streamed into the BS.1770-5 meter (`PrintMeter`): the print's sample peak,
/// its integrated loudness and its true peak — and, for a lead target only,
/// each part's track soloed, its loudness alone (Handscore's rule: the stems
/// only when a lead asks). `None` when no target reads the print, or nothing
/// sounds to print.
fn measured(project: &wavelyne_project::Project, targets: &[Target]) -> Option<Measured> {
    let printed = targets.iter().any(|t| {
        matches!(
            t,
            Target::PeakDb(_) | Target::Lead(..) | Target::Lufs(..) | Target::TruePeak(_)
        )
    });
    if !printed {
        return None;
    }
    // ⛔ 425.2 (AR15): bounded as every render held to a length is
    // (`bounce::max_song_frames`, ten minutes) — or the print, and each part
    // again alone, ran as long as a project may (two hours), under the
    // session's lock. ⚠ Nothing to print is nothing measured, as before.
    let frames = crate::bounce::preflight_streaming(project, PRINT_RATE, PRINT_TAIL_FRAMES).ok()?;
    if frames > crate::bounce::max_song_frames(PRINT_RATE) {
        return None;
    }
    let mut mixer = wavelyne_audio::mixer::Mixer::new();
    let mut projection = crate::mixer::Projection::new();
    projection.apply(project, &mut mixer);
    let print = |solo: Option<wavelyne_project::TrackId>| {
        let mut meter = wavelyne_studio::loudness::PrintMeter::new(PRINT_RATE_HZ);
        let (mut left, mut right) = (Vec::new(), Vec::new());
        crate::bounce::render_streaming(
            project,
            &mixer,
            &projection,
            PRINT_RATE,
            solo,
            crate::bounce::Reading::Audible,
            PRINT_TAIL_FRAMES,
            &mut wavelyne_audio::mixer::NoVoices,
            &|_| {},
            &mut |block| {
                left.clear();
                right.clear();
                for frame in block.chunks_exact(2) {
                    left.push(frame[0]);
                    right.push(frame[1]);
                }
                meter.push(&left, &right);
                Ok(())
            },
        )
        .ok()?;
        Some(meter.finish())
    };
    let loudness = |report: &wavelyne_studio::loudness::LoudnessReport| {
        // ⚠ The meter's floor is silence: nothing above the absolute gate.
        (report.integrated > wavelyne_studio::util::FLOOR_DB)
            .then_some(f64::from(report.integrated))
    };
    let soloed: Vec<_> = if targets.iter().any(|t| matches!(t, Target::Lead(..))) {
        project
            .tracks()
            .into_iter()
            .filter(|track| !track.muted)
            .filter_map(|track| Some((scratch::strip_of(&track.name)?, track.id)))
            .collect()
    } else {
        Vec::new()
    };
    // ⛔ The renders side by side — the print and each part alone are
    // independent, and the learner is waiting on the Check — ⛔⛔ but never more
    // at once than half the machine's threads (425.2, AR15: a thread each, every
    // strip-named track, under the session's lock).
    let mut reports = each_capped(1 + soloed.len(), render_threads(), &|at| {
        print(at.checked_sub(1).map(|stem| soloed[stem].1))
    })
    .into_iter()
    .map(Option::flatten);
    let whole = reports.next().flatten()?;
    let stems: Vec<_> = soloed
        .iter()
        .zip(reports)
        .map(|(&(part, _), report)| (part, report.as_ref().and_then(loudness)))
        .collect();
    Some(Measured {
        peak_db: f64::from(whole.sample_peak_db),
        lufs: loudness(&whole),
        true_peak_db: f64::from(whole.true_peak_db),
        stems,
    })
}

/// ⛔ **How many of a Check's renders run at once**: half the machine's threads
/// (the owner's half-CPU rule, 2026-11-03), at least one.
fn render_threads() -> usize {
    std::thread::available_parallelism().map_or(1, |threads| (threads.get() / 2).max(1))
}

/// ⛔⛔ **`work(0)` … `work(jobs − 1)`, at most `threads` at once** — the
/// caller's own thread one of them, each taking the next job when it is free —
/// each answer in its place; `None` for one that panicked.
///
/// ⛔ **Each job's panic caught where it ran** — 425.2's last batch (AR15'').
/// ▶ A helper's panic stopped at its `join`, but one in a job the CALLER'S
/// thread took went up through `thread::scope` and out of the Check — under
/// the session's lock, poisoning it for every command after. ⚠ The thread
/// that caught one goes on to the next job.
fn each_capped<T: Send>(
    jobs: usize,
    threads: usize,
    work: &(dyn Fn(usize) -> T + Sync),
) -> Vec<Option<T>> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Mutex, PoisonError};
    let answers: Vec<Mutex<Option<T>>> = (0..jobs).map(|_| Mutex::new(None)).collect();
    let next = AtomicUsize::new(0);
    let worker = || loop {
        let at = next.fetch_add(1, Ordering::Relaxed);
        let Some(slot) = answers.get(at) else {
            break;
        };
        // ⚠ `AssertUnwindSafe`: a job that panicked leaves nothing behind but
        // its own slot, which stays `None`.
        let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(at))).ok();
        *slot.lock().unwrap_or_else(PoisonError::into_inner) = answer;
    };
    std::thread::scope(|scope| {
        let helpers: Vec<_> = (1..threads.clamp(1, jobs.max(1)))
            .map(|_| scope.spawn(worker))
            .collect();
        worker();
        for helper in helpers {
            // ⚠ Every job's panic is caught where it ran; a join that fails
            // anyway leaves the answers it never wrote `None`.
            let _ = helper.join();
        }
    });
    answers
        .into_iter()
        .map(|slot| slot.into_inner().unwrap_or_else(PoisonError::into_inner))
        .collect()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct IntendedArgs {
    course: String,
    day: u16,
    step: String,
    target: String,
    on: bool,
}

/// ⛔ **`lessons_intended`** (TASK-406): a creative target marked *intended* —
/// the learner meant it — or unmarked; kept with the course.
pub(in crate::score) fn intended(
    lesson: &mut Lesson<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    let asked: IntendedArgs = parse("lessons_intended", args)?;
    let m = making(&asked.course, asked.day, &asked.step)
        .ok_or_else(|| BridgeError::bad_args("lessons_intended"))?;
    if !m.targets.contains(&asked.target) {
        return Err(BridgeError::bad_args("lessons_intended"));
    }
    let key = m.course.item_of(m.day.day, m.id);
    let marked = lesson.desk.lessons.update(|p| {
        let list = p.course(m.course.id).intended.entry(key).or_default();
        list.retain(|t| *t != asked.target);
        if asked.on {
            list.push(asked.target.clone());
        }
        list.clone()
    });
    Ok(json!(marked))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NotebookArgs {
    course: String,
    day: u16,
    step: String,
    #[serde(default)]
    text: Option<String>,
}

/// ⛔ **`lessons_notebook`**: a notebook page read, or written — kept with the
/// portfolio, never in a project.
pub(in crate::score) fn notebook(
    lesson: &mut Lesson<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    let asked: NotebookArgs = parse("lessons_notebook", args)?;
    let m = making(&asked.course, asked.day, &asked.step)
        .ok_or_else(|| BridgeError::bad_args("lessons_notebook"))?;
    let key = m.course.item_of(m.day.day, m.id);
    match asked.text {
        Some(text) => {
            if text.len() > store::MAX_PAGE {
                return Err(BridgeError::bad_args("lessons_notebook"));
            }
            lesson.desk.portfolio.update(|p| p.write_page(key, text));
            Ok(Value::Null)
        }
        None => Ok(json!({ "text": lesson.desk.portfolio.with(|p| p.page(&key)) })),
    }
}

/// The most characters of a notebook page its listing shows.
const PREVIEW_CHARS: usize = 80;

/// A notebook page's key read back as its making step — `<course>/day-NNN/<id>`,
/// the piano's without its course (`Course::item_of`) — `None` for a key no
/// notebook step of this build makes.
fn page_of(key: &str) -> Option<(&'static Course, u16, &str)> {
    let (course, rest) = match key.split_once('/') {
        Some((day, _)) if day.starts_with("day-") => (core_lessons::piano(), key),
        Some((course, rest)) => (core_lessons::course(course)?, rest),
        None => return None,
    };
    let (day, step) = rest.split_once('/')?;
    let day: u16 = day.strip_prefix("day-")?.parse().ok()?;
    let m = making(course.id, day, step)?;
    (m.tool == Tool::Notebook && course.item_of(day, step) == key).then_some((course, day, step))
}

/// A page's first line with words on it, at most [`PREVIEW_CHARS`] long.
fn preview(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default()
        .chars()
        .take(PREVIEW_CHARS)
        .collect()
}

/// ⛔ **`lessons_notebook_pages`** (Wavelyne's own, TASK-407; the
/// lessons-integration gaps, item 6): **every notebook page the portfolio
/// keeps**, not only the open Day's — each its course, its Day, its step and
/// its first line — in the courses' order, then by Day and step, so History
/// can open any of them on its own Day.
pub(in crate::score) fn notebook_pages(
    lesson: &mut Lesson<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    none("lessons_notebook_pages", args)?;
    let mut pages: Vec<(usize, u16, String, Value)> = lesson.desk.portfolio.with(|p| {
        p.notebook
            .iter()
            .filter_map(|(key, text)| {
                let (course, day, step) = page_of(key)?;
                let order = core_lessons::COURSES
                    .iter()
                    .position(|c| c.id == course.id)?;
                Some((
                    order,
                    day,
                    step.to_owned(),
                    json!({
                        "course": course.id,
                        "day": day,
                        "step": step,
                        "preview": preview(text),
                    }),
                ))
            })
            .collect()
    });
    pages.sort_by(|a, b| (a.0, a.1, &a.2).cmp(&(b.0, b.1, &b.2)));
    Ok(Value::Array(
        pages.into_iter().map(|(_, _, _, page)| page).collect(),
    ))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ChartArgs {
    style: String,
    seed: String,
}

/// ⛔ **`lessons_chart`**: the Nashville chart of a chart step's song — its
/// baked start, read as a song.
pub(in crate::score) fn chart(
    lesson: &mut Lesson<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    let asked: ChartArgs = parse("lessons_chart", args)?;
    let seed: u64 = asked
        .seed
        .parse()
        .map_err(|_| BridgeError::bad_args("lessons_chart"))?;
    let bytes = start_bytes(&asked.style, seed, Shape::Song)?;
    let doc = doc_of(bytes, lesson.session.author(), lesson.now)
        .ok_or_else(|| BridgeError::bad_args("lessons_chart"))?;
    Ok(json!(nashville::chart(&doc)))
}

// ---------------------------------------------------------------------------
// The working song's title and its named versions (TASK-407).

/// The working song as the scratch holds it, kept first; refused with no song
/// tool open.
fn working(lesson: &mut Lesson<'_>, command: &str) -> Result<SongDoc, BridgeError> {
    lesson.keep_song(command)?;
    lesson
        .desk
        .portfolio
        .with(|p| p.working.clone())
        .ok_or_else(|| BridgeError::bad_args(command))
}

/// **`song_versions`**: the working song's named versions, oldest first.
pub(in crate::score) fn song_versions(
    lesson: &mut Lesson<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    none("song_versions", args)?;
    let names: Vec<String> = working(lesson, "song_versions")
        .ok()
        .and_then(|d| d.versions)
        .unwrap_or_default()
        .into_iter()
        .map(|v| v.name)
        .collect();
    Ok(json!(names))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VersionName {
    name: String,
}

/// ⛔ **`song_version_keep`**: the working song kept under a name.
pub(in crate::score) fn song_version_keep(
    lesson: &mut Lesson<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    let asked: VersionName = parse("song_version_keep", args)?;
    let mut doc = working(lesson, "song_version_keep")?;
    versions::save(&mut doc, &asked.name)
        .map_err(|_| BridgeError::bad_args("song_version_keep"))?;
    lesson.desk.portfolio.update(|p| p.working = Some(doc));
    Ok(song_view(lesson))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VersionIndex {
    index: usize,
}

/// ⛔ **`song_version_diff`**: what changed since a version — its words, its
/// sections, each part's notes section by section.
pub(in crate::score) fn song_version_diff(
    lesson: &mut Lesson<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    let asked: VersionIndex = parse("song_version_diff", args)?;
    let doc = working(lesson, "song_version_diff")?;
    let v = doc
        .versions
        .as_ref()
        .and_then(|v| v.get(asked.index))
        .ok_or_else(|| BridgeError::bad_args("song_version_diff"))?;
    Ok(json!(versions::diff(v, &doc)))
}

/// ⛔ **`song_version_restore`**: a version brought back into the scratch —
/// its song, words and title — the versions kept.
pub(in crate::score) fn song_version_restore(
    lesson: &mut Lesson<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    let asked: VersionIndex = parse("song_version_restore", args)?;
    let doc = working(lesson, "song_version_restore")?;
    let v = doc
        .versions
        .as_ref()
        .and_then(|v| v.get(asked.index))
        .cloned()
        .ok_or_else(|| BridgeError::bad_args("song_version_restore"))?;
    let mut next = doc.with_song(v.song);
    next.words = v.words;
    next.title = v.title;
    next.check()
        .map_err(|_| BridgeError::bad_args("song_version_restore"))?;
    land_working(lesson, "song_version_restore", &next)?;
    lesson.desk.portfolio.update(|p| p.working = Some(next));
    Ok(song_view(lesson))
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    use wavelyne_project::template::Template;
    use wavelyne_project::{ops, AuthorId, MidiSource, TrackKind};
    use wavelyne_score::lessons::make::Target;

    use crate::session::Session;

    /// ⛔⛔ 425.2 (AR15): a Check rendered the print and every strip-named
    /// track alone, a thread each, all at once, under the session's lock — a
    /// lesson song of twelve parts took twelve threads. ⛔ Never more at once than
    /// it is given, and every answer in its place.
    #[test]
    fn a_checks_renders_never_run_more_at_once_than_they_are_given() {
        let running = AtomicUsize::new(0);
        let most = AtomicUsize::new(0);
        let answers = super::each_capped(12, 3, &|at| {
            let now = running.fetch_add(1, Ordering::SeqCst) + 1;
            most.fetch_max(now, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(30));
            running.fetch_sub(1, Ordering::SeqCst);
            at * 10
        });
        assert_eq!(
            answers,
            (0..12).map(|at| Some(at * 10)).collect::<Vec<_>>(),
            "every answer, in its place"
        );
        let most = most.load(Ordering::SeqCst);
        assert!(most <= 3, "⛔ {most} renders ran at once, given 3");
        // ⚠ Half the machine's threads, and never none.
        let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        assert!((1..=threads.max(2) / 2).contains(&super::render_threads()));
    }

    /// ⛔⛔ 425.2's last batch (AR15''): **a render that panics answers `None`,
    /// on whichever thread it ran** — the caller's own one of them. ▶ A panic
    /// in a job the caller's thread took went up through `thread::scope` and
    /// out of the Check, under the session's lock, poisoning it for every
    /// command after. ⚠ One thread given: every job is the caller's.
    #[test]
    fn a_render_that_panics_answers_none_and_the_rest_still_answer() {
        for threads in [1, 3] {
            let answers = super::each_capped(5, threads, &|at| {
                assert!(at != 2, "a stem's render fell over");
                at * 10
            });
            assert_eq!(
                answers,
                vec![Some(0), Some(10), None, Some(30), Some(40)],
                "given {threads} thread(s): the panicked render answers None, every other its own"
            );
        }
    }

    /// ⛔⛔ 425.2 (AR15): a print is bounded as every render held to a length
    /// is — past `bounce`'s ten minutes it is not rendered, nor measured (a
    /// project may run two hours, each part rendered again alone).
    #[test]
    fn a_print_past_the_longest_render_is_not_measured() {
        let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
        session
            .commit(ops::set_tempo(120.0), 1)
            .unwrap_or_else(|error| panic!("a tempo: {error}"));
        session
            .commit(ops::add_new_track(TrackKind::Midi, "Melody"), 2)
            .unwrap_or_else(|error| panic!("a track: {error}"));
        let track = session
            .project()
            .tracks()
            .iter()
            .find(|track| track.name == "Melody")
            .map(|track| track.id)
            .unwrap_or_else(|| panic!("the track"));
        // ⚠ A bar's pattern just past ten minutes at 120 BPM (960 ticks a beat).
        let source = MidiSource::empty("Far", 3_840);
        let clip = ops::pattern_clip(track, source.id, 1_160_000, 3_840, "Far");
        session
            .commit(ops::capture_take(source, clip), 3)
            .unwrap_or_else(|error| panic!("a clip: {error}"));
        let started = Instant::now();
        let measured = super::measured(session.project(), &[Target::PeakDb(-1)]);
        assert!(
            measured.is_none(),
            "⛔ a print past ten minutes was rendered and measured in {:?}",
            started.elapsed()
        );
    }
}
