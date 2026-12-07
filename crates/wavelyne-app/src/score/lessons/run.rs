//! ⛔⛔ **THE LESSON ENGINE'S DAY PLAYER: THE MAP, A DAY, AND A RUN JUDGED** —
//! TASK-401, TASK-406 (Freally Handscore's `plugin/src/lessons.rs` at
//! `7949472`, FR-094–102 and FR-122–127 there).
//!
//! **Ported, not re-thought.** What the page is shown of a course and a Day,
//! and a **run** — the exercise open on the stage, the keys the learner plays
//! into it, Wait mode's next keys, an ear drill asked question by question, a
//! take judged — are Handscore's own, so the page's stores read the same
//! shapes: [`CourseView`], [`DayView`], [`Outcome`]. The judging is the engine's
//! (`wavelyne_score::follow`, `wavelyne_score::lessons::mastery`); this file
//! only joins it to a run.
//!
//! ⚠ **What changed in the port**: the keys come from Wavelyne's MIDI input
//! with their places on Wavelyne's transport ([`super::keys`]), not from
//! Handscore's own live ring; and nothing here touches a clock, a stage or a
//! project — the desk ([`super`]) puts the run on the scratch project and the
//! transport. ⛔ **A heard source plugs in where Handscore's did**:
//! [`heard_keys`] turns the listener's detections into the same keys a MIDI
//! keyboard gives, against what the learner was asked to play.

use std::collections::BTreeMap;

use serde::Serialize;
use wavelyne_score::follow::checks::{self, Miss};
use wavelyne_score::follow::feedback::{self, Summary};
use wavelyne_score::follow::heard::{self, Detection, Expect, Key};
use wavelyne_score::follow::timeline::{self, Clock, Expected};
use wavelyne_score::follow::{self, Pedal, Played, Step as Waited, Waiter};
use wavelyne_score::lessons::day::{Check, DayFile, Exercise, Given, Hands, Step, Tool, View};
use wavelyne_score::lessons::mastery::{self, Ladder, Streak, Take, Verdict};
use wavelyne_score::lessons::progress::{Clocks, CourseProgress, Place, Progress, ReadAloud};
use wavelyne_score::lessons::realize::{drill_answers, realize, Score};
use wavelyne_score::lessons::{self, song, Course};
use wavelyne_score::listen::ListenKind;
use wavelyne_score::model::{bar_ticks, beat_ticks};

use super::keys::{Caught, PEDAL, STILL};

/// The course open last, else the piano's.
pub(super) fn last_course(progress: &Progress) -> &'static Course {
    progress
        .last
        .as_deref()
        .and_then(lessons::course)
        .unwrap_or_else(lessons::piano)
}

// ---------------------------------------------------------------------------
// What the page is shown.

/// A course on the picker: its id, the course it follows, its Days and how
/// many are passed, and what it listens for with Listen on.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CourseCard {
    id: &'static str,
    after: Option<(&'static str, u16)>,
    days: u16,
    passed: usize,
    listens: Option<ListenKind>,
}

/// The course map: the courses, this course's sections and Days, what is
/// passed, the place to continue from (with a few words of its text), the
/// clocks and Read Aloud.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CourseView {
    pub(super) course: &'static str,
    courses: Vec<CourseCard>,
    sections: Vec<SectionView>,
    days: Vec<DayCard>,
    passed: Vec<u16>,
    place: Option<Place>,
    place_text: String,
    clocks: Clocks,
    read_aloud: ReadAloud,
    /// Listen switched on for this course on this computer — the desk's to
    /// say, from the listener when one is plugged in; off here.
    pub(super) listen: bool,
    /// ⛔ The lesson bar's Monitor switched on for this course on this
    /// computer (TASK-400's answer: off by default) — the desk's to say, as
    /// `listen` is.
    pub(super) monitor: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SectionView {
    id: &'static str,
    first: u16,
    last: u16,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct DayCard {
    day: u16,
    title: String,
    minutes: u8,
    review: bool,
    checkpoint: bool,
}

/// One Day as the page plays it: its steps and the exercises they play.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DayView {
    course: &'static str,
    day: u16,
    title: String,
    minutes: u8,
    review: bool,
    checkpoint: bool,
    pub(super) steps: Vec<StepView>,
    pub(super) exercises: Vec<ExerciseView>,
}

/// What a making or chart step starts from.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct StartView {
    style: String,
    seed: String,
    song: bool,
    bars: Option<u8>,
}

/// One step of a Day.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct StepView {
    /// read | watch | try | timed | perform | review | break | free | ask |
    /// make | chart.
    pub(super) kind: &'static str,
    text: Option<String>,
    /// The exercise it plays (an item, `day-NNN/<id>`), if any.
    pub(super) exercise: Option<String>,
    view: Option<View>,
    slow: bool,
    memory: bool,
    pub(super) reps: u8,
    seconds: Option<u16>,
    pub(super) item: Option<String>,
    pub(super) tool: Option<Tool>,
    targets: Vec<String>,
    minutes: Option<u8>,
    start: Option<StartView>,
    made: bool,
    intended: Vec<String>,
}

/// An exercise a Day's steps play.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ExerciseView {
    pub(super) item: String,
    tempo: u16,
    meter: (u8, u8),
    hands: Hands,
    bars: u16,
    ladder: Option<Ladder>,
    lead: bool,
    given: bool,
    listens: Option<ListenKind>,
}

/// Course `c`'s map from `progress`.
pub(super) fn course_view(progress: &Progress, c: &'static Course) -> CourseView {
    let none = CourseProgress::default();
    let mine = progress.courses.get(c.id).unwrap_or(&none);
    let place_text = mine
        .place
        .as_ref()
        .and_then(|p| c.day(p.day).and_then(|d| d.steps.get(usize::from(p.step))))
        .and_then(Step::text)
        .unwrap_or_default()
        .to_owned();
    CourseView {
        course: c.id,
        courses: lessons::COURSES
            .iter()
            .map(|k| CourseCard {
                id: k.id,
                after: k.after,
                days: u16::try_from(k.day_count()).unwrap_or(u16::MAX),
                passed: progress.courses.get(k.id).map_or(0, |p| p.passed.len()),
                listens: k.listens(),
            })
            .collect(),
        sections: c
            .sections
            .iter()
            .filter(|s| c.day(s.first).is_some())
            .map(|s| SectionView {
                id: s.id,
                first: s.first,
                last: s.last.min(c.days().last().map_or(0, |d| d.day)),
            })
            .collect(),
        days: c
            .days()
            .iter()
            .map(|d| DayCard {
                day: d.day,
                title: d.title.clone(),
                minutes: d.minutes,
                review: d.review,
                checkpoint: d.checkpoint,
            })
            .collect(),
        passed: mine.passed.keys().copied().collect(),
        place: mine.place.clone(),
        place_text,
        clocks: mine.clocks.clone(),
        read_aloud: progress.read_aloud.clone(),
        listen: false,
        monitor: false,
    }
}

/// What a review step plays: its own item, or for `due` what the schedule says
/// is due today — failing that, the last Day passed before this one's gate.
fn review_item(
    c: &'static Course,
    reference: &str,
    day: u16,
    progress: &Progress,
    today: u32,
) -> Option<String> {
    if reference != "due" {
        let (d, e) = c.item(reference)?;
        return Some(c.item_of(d.day, &e.id));
    }
    let mine = progress.courses.get(c.id)?;
    let earlier =
        |item: &String| lessons::item(item).is_some_and(|(k, d, _)| k.id == c.id && d.day < day);
    let reviews: BTreeMap<String, mastery::Review> = mine
        .reviews
        .iter()
        .filter(|(k, _)| earlier(k))
        .map(|(k, r)| (k.clone(), *r))
        .collect();
    mastery::due(&reviews, today, 1)
        .into_iter()
        .next()
        .or_else(|| {
            let last = mine.passed.keys().filter(|&&d| d < day).max()?;
            let d = c.day(*last)?;
            // A creative Day's gate is a making step: nothing to replay.
            d.exercise(&d.gate)?;
            Some(c.item_of(d.day, &d.gate))
        })
}

/// `e`'s ladder with the rung reached on `item` — its first, until a take
/// climbs it.
fn rung(c: &Course, e: &Exercise, item: &str, progress: &Progress) -> Option<Ladder> {
    let l = e.ladder?;
    let reached = progress
        .courses
        .get(c.id)
        .and_then(|p| p.tempo.get(item))
        .copied();
    Some(Ladder {
        at: reached.unwrap_or(l.from).clamp(l.from, l.to),
        ..Ladder::new(l.from, l.to, l.step)
    })
}

/// A step as the page shows it, before what its kind adds.
fn base_step(s: &Step, c: &Course, n: u16) -> StepView {
    StepView {
        kind: "read",
        text: s.text().map(str::to_owned),
        exercise: s.exercise().map(|e| c.item_of(n, e)),
        view: None,
        slow: false,
        memory: false,
        reps: 0,
        seconds: None,
        item: None,
        tool: None,
        targets: Vec::new(),
        minutes: None,
        start: None,
        made: false,
        intended: Vec::new(),
    }
}

/// Day `n` of course `c` as the page plays it, its reviews resolved for
/// `today`.
pub(super) fn day_view(
    c: &'static Course,
    n: u16,
    progress: &Progress,
    today: u32,
) -> Option<DayView> {
    let d = c.day(n)?;
    let none = CourseProgress::default();
    let mine = progress.courses.get(c.id).unwrap_or(&none);
    let mut items: Vec<String> = Vec::new();
    let steps = d
        .steps
        .iter()
        .map(|s| {
            let base = base_step(s, c, n);
            let step = match s {
                Step::Read { .. } => base,
                Step::Watch {
                    view, slow, memory, ..
                } => StepView {
                    kind: "watch",
                    view: *view,
                    slow: *slow,
                    memory: *memory,
                    ..base
                },
                Step::Try { memory, .. } => StepView {
                    kind: "try",
                    memory: *memory,
                    reps: 3,
                    ..base
                },
                Step::Timed { reps, memory, .. } => StepView {
                    kind: "timed",
                    memory: *memory,
                    reps: *reps,
                    ..base
                },
                Step::Perform { memory, .. } => StepView {
                    kind: "perform",
                    memory: *memory,
                    reps: 1,
                    ..base
                },
                Step::Ask { .. } => StepView {
                    kind: "ask",
                    memory: true,
                    reps: 1,
                    ..base
                },
                Step::Review { item, .. } => StepView {
                    kind: "review",
                    exercise: review_item(c, item, n, progress, today),
                    reps: 3,
                    ..base
                },
                Step::Break { .. } => StepView {
                    kind: "break",
                    seconds: Some(30),
                    ..base
                },
                Step::Free { seconds, .. } => StepView {
                    kind: "free",
                    seconds: *seconds,
                    ..base
                },
                Step::Make {
                    id,
                    tool,
                    targets,
                    minutes,
                    start,
                    ..
                } => {
                    let item = c.item_of(n, id);
                    StepView {
                        kind: "make",
                        made: mine.made.contains_key(&item),
                        intended: mine.intended.get(&item).cloned().unwrap_or_default(),
                        item: Some(item),
                        tool: Some(*tool),
                        targets: targets.clone(),
                        minutes: *minutes,
                        start: start.as_ref().map(|s| StartView {
                            style: s.style.clone(),
                            seed: s.seed.to_string(),
                            song: s.song,
                            bars: s.bars,
                        }),
                        ..base
                    }
                }
                Step::Chart { style, seed, .. } => StepView {
                    kind: "chart",
                    start: Some(StartView {
                        style: style.clone(),
                        seed: seed.to_string(),
                        song: true,
                        bars: None,
                    }),
                    ..base
                },
            };
            if let Some(item) = &step.exercise {
                if !items.contains(item) {
                    items.push(item.clone());
                }
            }
            step
        })
        .collect();
    let exercises = items
        .iter()
        .filter_map(|item| {
            let (k, _, e, score) = exercise_of(item)?;
            let hands = match (score.right.is_empty(), score.left.is_empty()) {
                (false, false) => Hands::Both,
                (true, false) => Hands::Left,
                _ => Hands::Right,
            };
            Some(ExerciseView {
                item: item.clone(),
                tempo: e.tempo,
                meter: score.meter,
                hands,
                bars: song::last_bar(&score),
                ladder: rung(k, e, item, progress),
                lead: e.lead,
                given: e.given == Some(Given::First),
                listens: k.listens_to(e, &score),
            })
        })
        .collect();
    Some(DayView {
        course: c.id,
        day: d.day,
        title: d.title.clone(),
        minutes: d.minutes,
        review: d.review,
        checkpoint: d.checkpoint,
        steps,
        exercises,
    })
}

// ---------------------------------------------------------------------------
// A run: the exercise open on the stage, and the learner playing it.

/// An ear drill asked question by question: the question asked now, whether
/// the stage is playing it or the learner answering, the answer's waiter, and
/// each question answered right first time.
#[derive(Debug)]
pub(super) struct Asking {
    pub(super) answering: bool,
    pub(super) waiter: Waiter,
    /// Each question answered, whether right first time.
    pub(super) right: Vec<bool>,
    /// A wrong key was played on this question.
    pub(super) missed: bool,
    /// The answer's length, and for each group its waiter waits for whether it
    /// is given.
    pub(super) length: u32,
    pub(super) given: Vec<bool>,
    /// When the stage was last asked to play, and whether it has been heard
    /// playing since.
    pub(super) asked: std::time::Instant,
    pub(super) started: bool,
    /// A heard answer ended: judged once this has passed.
    pub(super) settle: Option<std::time::Instant>,
    /// ⛔ The question asked was refused its stage: staged again on the next
    /// status, never answered unheard (425.2's last batch, AR16'').
    pub(super) unstaged: bool,
}

impl Asking {
    /// A drill's first question about to be asked.
    pub(super) fn new(waiter: Waiter) -> Self {
        Self {
            answering: false,
            waiter,
            right: Vec::new(),
            missed: false,
            length: 0,
            given: Vec::new(),
            asked: std::time::Instant::now(),
            started: false,
            settle: None,
            unstaged: false,
        }
    }

    /// The stage asked to play again: not heard yet.
    pub(super) fn ask_again(&mut self) {
        self.asked = std::time::Instant::now();
        self.started = false;
        self.settle = None;
    }

    /// The question asked.
    pub(super) fn q(&self) -> usize {
        self.right.len()
    }
}

/// How the learner is playing the run's exercise.
#[derive(Debug)]
pub(super) enum Mode {
    /// Shown or demonstrated: nothing listened to.
    Shown,
    /// The music waits for the right keys.
    Wait { waiter: Waiter, given: Vec<bool> },
    /// In tempo after a count-in (a timed step, a performance).
    Take,
    /// An ear drill, a question at a time.
    Ask(Box<Asking>),
}

/// The exercise open, and what the learner has played into it.
#[derive(Debug)]
pub(super) struct Run {
    pub(super) course: &'static Course,
    /// The Day open (a review's item may be an earlier Day's).
    pub(super) day: u16,
    pub(super) item: String,
    /// The exercise cut to the bars and hands the learner plays.
    pub(super) score: Score,
    /// The whole exercise, as written.
    pub(super) full: Score,
    pub(super) exercise: &'static Exercise,
    /// What it is judged by — heard, those a microphone tells.
    pub(super) check: Check,
    /// Ms either side of each onset.
    pub(super) window: f64,
    pub(super) bpm: f32,
    pub(super) mode: Mode,
    pub(super) keys: Vec<Caught>,
    pub(super) streak: Streak,
    /// Correct takes in a row that pass the step.
    pub(super) reps: u8,
    /// A review's practice.
    pub(super) review: bool,
    /// Every note of the exercise is the learner's: both its hands, all its bars.
    pub(super) whole: bool,
    /// What the run listens for: heard, not played on MIDI — `None`, the keys.
    pub(super) heard: Option<ListenKind>,
    /// What the stage plays beside the learner (the other hand).
    pub(super) stage: Score,
    /// A take heard, ended: when its last notes are in and it is judged.
    pub(super) settle: Option<std::time::Instant>,
}

/// The parts of a run asked for by the page.
#[derive(Clone, Copy, Debug)]
pub(super) struct Practice {
    /// The hands the learner plays (the stage plays the other).
    pub(super) hands: Hands,
    pub(super) bars: Option<(u16, u16)>,
    pub(super) bpm: Option<f32>,
}

/// Item `item`'s course, Day and exercise, realized for its Day.
pub(super) fn exercise_of(
    item: &str,
) -> Option<(&'static Course, &'static DayFile, &'static Exercise, Score)> {
    let (c, d, e) = lessons::item(item)?;
    let score = realize(e, d.day).ok()?;
    Some((c, d, e, score))
}

impl Run {
    /// A run of `item` (practised in Day `day` of its course) as `practice`
    /// asks, in `mode`.
    pub(super) fn new(
        day: u16,
        item: &str,
        practice: Practice,
        mode: Mode,
        reps: u8,
        review: bool,
        progress: &Progress,
    ) -> Option<Self> {
        let (course, d, e, full) = exercise_of(item)?;
        let score = song::cut(&full, practice.hands, practice.bars);
        let whole = match (e.along, practice.hands) {
            (Some(Hands::Right), Hands::Left) => score.left.len() == full.left.len(),
            (Some(Hands::Left), Hands::Right) => score.right.len() == full.right.len(),
            _ => score.right.len() == full.right.len() && score.left.len() == full.left.len(),
        };
        let stage = match practice.hands {
            Hands::Right => song::cut(&full, Hands::Left, practice.bars),
            Hands::Left => song::cut(&full, Hands::Right, practice.bars),
            Hands::Both => Score::default(),
        };
        let check = e.check.unwrap_or_default();
        let window = f64::from(
            check
                .window
                .unwrap_or_else(|| course.section_of(d.day).map_or(120, |s| s.window)),
        );
        // The tempo asked for, else the ladder's rung reached, else the
        // exercise's own.
        let bpm = practice.bpm.unwrap_or_else(|| {
            f32::from(rung(course, e, item, progress).map_or(e.tempo, |l| l.at))
        });
        Some(Self {
            course,
            day,
            item: item.to_owned(),
            score,
            full,
            exercise: e,
            check,
            window,
            bpm,
            mode,
            keys: Vec::new(),
            streak: Streak::default(),
            reps: reps.max(1),
            review,
            whole,
            heard: None,
            stage,
            settle: None,
        })
    }

    /// The run's clock: its tempo, its bars, its swing and its ritardando.
    pub(super) fn clock(&self) -> Clock {
        Clock {
            bpm: f64::from(self.bpm),
            bar: bar_ticks(self.score.meter),
            swing: self.exercise.swing,
            rit_bars: self.exercise.rit,
            end: self.score.length,
        }
    }

    /// The learner's notes, on the clock at the run's tempo.
    pub(super) fn expected(&self) -> Vec<Expected> {
        expected_of(&self.score, &self.clock())
    }

    /// The stage's notes beside the learner's, on the same clock.
    fn stage_expected(&self) -> Vec<Expected> {
        expected_of(&self.stage, &self.clock())
    }

    /// A Wait run's waiter over the learner's notes.
    pub(super) fn waiter(&self) -> Waiter {
        let expected = self.expected();
        match &self.exercise.drill {
            // A drill's target is done by any key of its name.
            Some(d) => Waiter::any_of(expected.iter().map(|e| drill_answers(d, e.pitch)).collect()),
            None => Waiter::new(&expected),
        }
    }

    /// For each group a waiter over `score` waits for, whether it is the first
    /// of its bar — shown even with the guides hidden, where the exercise
    /// gives it.
    pub(super) fn given_groups(&self, score: &Score) -> Vec<bool> {
        if self.exercise.given != Some(Given::First) {
            return Vec::new();
        }
        let mut given = Vec::new();
        let (mut last_on, mut last_bar) = (f64::NEG_INFINITY, None);
        for e in expected_of(score, &self.clock()) {
            if (e.on - last_on).abs() >= 1.0 {
                given.push(last_bar != Some(e.bar));
                last_bar = Some(e.bar);
                last_on = e.on;
            }
        }
        given
    }

    /// An ear drill whose answers are tapped back in time, after a bar's
    /// count-in (a rhythm drill's).
    pub(super) fn timed(&self) -> bool {
        self.exercise
            .ear
            .as_ref()
            .is_some_and(|e| e.kind == wavelyne_score::lessons::ear::EarKind::Rhythm)
    }

    /// An ear drill's question `q`, as bars of its exercise (from 1).
    fn question_bars(&self, q: usize) -> Option<(u16, u16)> {
        let &(from, to) = self.full.questions.get(q)?;
        let bar = bar_ticks(self.full.meter).max(1);
        Some((
            u16::try_from(from / bar + 1).unwrap_or(u16::MAX),
            u16::try_from(to.div_ceil(bar)).unwrap_or(u16::MAX),
        ))
    }

    /// What the stage plays for question `q`: what is heard (or the answer
    /// itself, played first for the learner to echo).
    pub(super) fn question_score(&self, q: usize) -> Option<Score> {
        let bars = self.question_bars(q)?;
        let mut asked = self.full.clone();
        if let Some(heard) = &self.full.heard {
            asked.right.clone_from(heard);
            asked.left.clear();
        }
        Some(song::cut(&asked, Hands::Both, Some(bars)))
    }

    /// Question `q`'s answer, as the learner plays it.
    pub(super) fn answer_score(&self, q: usize) -> Option<Score> {
        let bars = self.question_bars(q)?;
        Some(song::cut(&self.full, Hands::Both, Some(bars)))
    }

    /// The waiter over question `q`'s answer.
    pub(super) fn answer_waiter(&self, q: usize) -> Option<Waiter> {
        Some(Waiter::new(&expected_of(
            &self.answer_score(q)?,
            &self.clock(),
        )))
    }

    /// A rhythm question's answer tapped in time: its notes right and in their
    /// windows.
    pub(super) fn judge_tapped(&self, q: usize) -> bool {
        let Some(answer) = self.answer_score(q) else {
            return false;
        };
        let clock = self.clock();
        let expected = expected_of(&answer, &clock);
        let ms_per_tick = clock.ms_per_tick();
        let (played, _) = played_of(&self.keys, ms_per_tick);
        let beat_ms = ms_per_tick * f64::from(beat_ticks(answer.meter));
        let matched = follow::timed(&expected, &played, self.window, beat_ms);
        matched.notes_share() >= 0.9 && matched.timing_share() >= 0.85 && matched.stops == 0
    }
}

fn expected_of(score: &Score, clock: &Clock) -> Vec<Expected> {
    timeline::expected(
        &score.right,
        &score.left,
        clock,
        score.pickup,
        beat_ticks(score.meter),
    )
}

/// An ear drill answered: right first time on enough of its questions (the
/// exercise's share, else 80 %).
pub(super) fn judge_ask(asking: &Asking, check: &Check) -> (Summary, bool) {
    let n = asking.right.len().max(1);
    let right = asking.right.iter().filter(|r| **r).count();
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let share = (100.0 * right as f32 / n as f32).round() as u8;
    let need = check.notes.unwrap_or(0.8);
    let summary = Summary {
        notes: share,
        timing: 100,
        ..Summary::default()
    };
    #[allow(clippy::cast_precision_loss)]
    let correct = right as f32 >= need * n as f32;
    (summary, correct)
}

/// What a take or a Wait run came to.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Outcome {
    pub(super) summary: Summary,
    pub(super) correct: bool,
    /// Correct takes in a row so far, and how many pass the step.
    pub(super) streak: u8,
    pub(super) reps: u8,
    /// The step is passed (this take made the streak).
    pub(super) passed: bool,
    /// The run eased after misses in a row.
    pub(super) eased: bool,
    /// The tempo the next take is at.
    pub(super) bpm: u16,
    /// The Day is passed (its gate's step passed for the first time).
    pub(super) day_passed: bool,
}

/// The keys a take caught, as notes and pedal on its clock (ms from its first
/// beat).
pub(super) fn played_of(keys: &[Caught], ms_per_tick: f64) -> (Vec<Played>, Vec<Pedal>) {
    let mut played: Vec<Played> = Vec::new();
    let mut pedal = Vec::new();
    let mut open: BTreeMap<u8, usize> = BTreeMap::new();
    for k in keys.iter().filter(|k| k.tick != STILL) {
        let at = f64::from(k.tick) * ms_per_tick;
        if k.pitch == PEDAL {
            pedal.push(Pedal { at, down: k.down });
        } else if k.down {
            open.insert(k.pitch, played.len());
            played.push(Played {
                pitch: k.pitch,
                on: at,
                off: None,
                velocity: k.vel,
            });
        } else if let Some(i) = open.remove(&k.pitch) {
            played[i].off = Some(at);
        }
    }
    (played, pedal)
}

/// ⛔ **A take of `run` judged from its caught keys** — the summary names the
/// bar, the beat and the fix (`follow::feedback::summarize`, TASK-406).
pub(super) fn judge_take(run: &Run) -> (Summary, bool) {
    let expected = run.expected();
    let ms_per_tick = run.clock().ms_per_tick();
    let (played, pedal) = played_of(&run.keys, ms_per_tick);
    if let Some(d) = &run.exercise.drill {
        return judge_drill(run, d, &expected, &played);
    }
    let beat_ms = ms_per_tick * f64::from(beat_ticks(run.score.meter));
    let matched = follow::timed(&expected, &played, run.window, beat_ms);
    let check = &run.check;
    let misses = checks::run(check, &expected, &played, &pedal, &matched, beat_ms);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let mut summary = feedback::summarize(&expected, &matched, &misses, run.bpm.round() as u16);
    // A drum take's place against the grid: quantise as a diagnosis.
    if run.score.drummer.is_some() {
        summary.drift = feedback::drift(&matched);
    }
    let need = check.notes.unwrap_or(0.9);
    let others = misses
        .iter()
        .all(|m| matches!(m, Miss::Notes { .. } | Miss::Stops(_)));
    let take = Take {
        notes: checks::notes_share(check, &expected, &matched),
        stops: matched.stops,
        in_window: matched.timing_share() >= 0.85 && others,
    };
    (summary, take.correct(need))
}

/// A drill in tempo: each target answered by a key of its name inside its
/// window, and few keys that answer nothing.
fn judge_drill(
    run: &Run,
    d: &wavelyne_score::lessons::day::Drill,
    expected: &[Expected],
    played: &[Played],
) -> (Summary, bool) {
    let mut used = vec![false; played.len()];
    let mut right = 0_usize;
    for e in expected {
        let answers = drill_answers(d, e.pitch);
        let hit = played.iter().enumerate().position(|(i, p)| {
            !used[i] && (p.on - e.on).abs() <= run.window && answers.contains(&p.pitch)
        });
        if let Some(i) = hit {
            used[i] = true;
            right += 1;
        }
    }
    let targets = expected.len().max(1);
    let extra = used.iter().filter(|u| !**u).count();
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let share = (100.0 * right as f64 / targets as f64).round() as u8;
    let need = f64::from(run.check.notes.unwrap_or(0.9));
    let summary = Summary {
        notes: share,
        timing: share,
        ..Summary::default()
    };
    #[allow(clippy::cast_precision_loss)]
    let correct = right as f64 >= need * targets as f64 && extra * 10 <= targets;
    (summary, correct)
}

/// A Wait run, finished: correct with few wrong keys.
pub(super) fn judge_wait(waiter: &Waiter) -> (Summary, bool) {
    let notes = waiter.notes();
    let wrong = waiter.wrong.len();
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let right = if notes == 0 {
        100
    } else {
        (100.0 * notes.saturating_sub(wrong) as f32 / notes as f32).round() as u8
    };
    let summary = Summary {
        notes: right,
        timing: 100,
        ..Summary::default()
    };
    (summary, wrong * 10 <= notes.max(1))
}

/// ⛔ **A take's verdict kept**: the streak, the ladder, the review schedule,
/// the Day passed — mastery and spaced review, as Handscore kept them.
pub(super) fn settle(
    run: &mut Run,
    mut summary: Summary,
    correct: bool,
    progress: &mut Progress,
    today: u32,
) -> Outcome {
    summary.heard = run.heard.is_some();
    let verdict = run.streak.record(correct, run.reps);
    let passed = verdict == Verdict::Passed;
    // The ladder is a tempo's: it moves on takes in tempo, never on a Wait run.
    let in_tempo = matches!(run.mode, Mode::Take);
    let ladder = rung(run.course, run.exercise, &run.item, progress).filter(|_| in_tempo);
    let course = progress.course(run.course.id);
    let mut bpm = run.bpm;
    if let Some(mut ladder) = ladder {
        if let Some(next) = ladder.after(verdict) {
            course.tempo.insert(run.item.clone(), next);
            bpm = f32::from(next);
        }
    }
    // Only a passed or missed item joins the schedule, and a pass moves it on
    // only when it is due.
    match verdict {
        Verdict::Passed => {
            let schedule = course.reviews.entry(run.item.clone()).or_default();
            if schedule.due <= today {
                schedule.passed(today);
            }
        }
        Verdict::Ease if run.review => course
            .reviews
            .entry(run.item.clone())
            .or_default()
            .missed(today),
        _ => {}
    }
    let mut day_passed = false;
    if passed {
        if let Some(d) = run.course.day(run.day) {
            // The Day passes on its gate played whole, in the strictest way the
            // Day plays it.
            let timed = d.steps.iter().any(|s| {
                matches!(s, Step::Timed { .. } | Step::Perform { .. })
                    && s.exercise() == Some(d.gate.as_str())
            });
            let asked = matches!(run.mode, Mode::Ask(_));
            let gate_played = run.whole
                && (asked
                    || !timed
                    || (in_tempo && run.bpm + 0.5 >= f32::from(run.exercise.tempo)));
            if gate_played
                && run.item == run.course.item_of(d.day, &d.gate)
                && !course.passed.contains_key(&d.day)
            {
                course.passed.insert(d.day, today);
                day_passed = true;
            }
        }
        // A passed step starts its count afresh.
        run.streak = Streak::default();
    }
    run.bpm = bpm;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Outcome {
        summary,
        correct,
        streak: run.streak.right,
        reps: run.reps,
        passed,
        eased: verdict == Verdict::Ease,
        bpm: bpm.round() as u16,
        day_passed,
    }
}

/// A making step's check kept: passed when every target passes or is marked
/// intended; the Day passed with it when it is the Day's gate. Says whether the
/// Day passed now.
pub(super) fn settle_make(
    c: &'static Course,
    day: u16,
    id: &str,
    passed: bool,
    progress: &mut Progress,
    today: u32,
) -> bool {
    if !passed {
        return false;
    }
    let item = c.item_of(day, id);
    let course = progress.course(c.id);
    course.made.entry(item).or_insert(today);
    let gate = c.day(day).is_some_and(|d| d.gate == id);
    if gate && !course.passed.contains_key(&day) {
        course.passed.insert(day, today);
        return true;
    }
    false
}

/// What a run's heard detections are read against.
#[derive(Clone, Copy, Debug)]
pub(super) enum Against<'a> {
    /// Wait mode's waiter, or an ear drill's answer's.
    Waiter(&'a Waiter),
    /// The take in tempo: the learner's notes, and the stage's beside them.
    Take,
    /// An ear drill's answer to question `q`, tapped back in time.
    Answer(usize),
}

/// ⛔ **What the listener heard (in order), as the keys `run` caught**, onto
/// `into` — the same keys the MIDI keyboard would have given, read by
/// `follow::heard` against what the learner was asked to play. ⚠ The seam a
/// heard source plugs into (TASK-405's listener): the run is judged on these
/// exactly as on MIDI keys.
pub(super) fn heard_keys(
    run: &Run,
    kind: ListenKind,
    against: Against<'_>,
    heard: &[Detection],
    into: &mut Vec<Caught>,
) {
    let caught = |k: &Key| Caught {
        tick: k.tick.unwrap_or(STILL),
        pitch: k.pitch,
        vel: k.vel,
        down: k.down,
    };
    let mut keys = Vec::new();
    match against {
        Against::Waiter(waiter) => {
            if heard.is_empty() {
                return;
            }
            let mut waiter = waiter.clone();
            for d in heard {
                keys.clear();
                let pending = waiter.pending();
                heard::keys(
                    std::slice::from_ref(d),
                    kind,
                    Expect::Group(&pending),
                    &mut keys,
                );
                let from = into.len();
                into.extend(keys.iter().map(caught));
                wait_on(&mut waiter, &into[from..]);
            }
        }
        Against::Take | Against::Answer(_) => {
            let clock = run.clock();
            let (expected, stage) = match against {
                Against::Answer(q) => (
                    run.answer_score(q)
                        .map(|a| expected_of(&a, &clock))
                        .unwrap_or_default(),
                    Vec::new(),
                ),
                _ => (run.expected(), run.stage_expected()),
            };
            heard::keys(
                heard,
                kind,
                Expect::Take {
                    expected: &expected,
                    stage: &stage,
                    ms_per_tick: clock.ms_per_tick(),
                    window: run.window,
                },
                &mut keys,
            );
            into.extend(keys.iter().map(caught));
        }
    }
}

/// A Wait run's next keys after the keys caught, and whether it has ended.
pub(super) fn wait_on(waiter: &mut Waiter, keys: &[Caught]) -> (Option<u8>, bool) {
    let mut wrong = None;
    let mut done = waiter.finished();
    for k in keys {
        if k.pitch == PEDAL {
            continue;
        }
        if k.down {
            match waiter.press(k.pitch) {
                Waited::Wrong => wrong = Some(k.pitch),
                Waited::Done => done = true,
                Waited::Part | Waited::Advance => {}
            }
        } else {
            waiter.release(k.pitch);
        }
    }
    (wrong, done)
}

#[cfg(test)]
mod tests {
    //! Handscore's own tests of its run, ported (`plugin/src/lessons.rs`).

    use super::*;

    fn fresh() -> Progress {
        Progress {
            version: wavelyne_score::lessons::progress::VERSION,
            ..Progress::default()
        }
    }

    fn both() -> Practice {
        Practice {
            hands: Hands::Both,
            bars: None,
            bpm: None,
        }
    }

    /// Every expected note of `run`, on its beat, held most of its length.
    fn played_as_written(run: &Run) -> Vec<Caught> {
        let ms = run.clock().ms_per_tick();
        let mut keys: Vec<Caught> = run
            .expected()
            .iter()
            .flat_map(|e| {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let (on, off) = ((e.on / ms) as u32, ((e.on + e.len * 0.9) / ms) as u32);
                [
                    Caught {
                        tick: on,
                        pitch: e.pitch,
                        vel: 80,
                        down: true,
                    },
                    Caught {
                        tick: off,
                        pitch: e.pitch,
                        vel: 0,
                        down: false,
                    },
                ]
            })
            .collect();
        keys.sort_by_key(|k| (k.tick, !k.down));
        keys
    }

    #[test]
    fn the_course_map_lists_its_days_and_day_one_plays() {
        let progress = fresh();
        let course = course_view(&progress, lessons::piano());
        assert_eq!(course.days.len(), lessons::piano().days().len());
        assert!(course.sections.len() >= 2);
        assert_eq!(course.courses.len(), lessons::COURSES.len());
        assert!(!course.read_aloud.on, "Read Aloud is off until switched on");
        let day = day_view(lessons::piano(), 1, &progress, 20_000).unwrap();
        assert!(
            day.steps.iter().any(|s| s.reps > 0),
            "Day 1 checks something"
        );
        assert!(day.exercises.iter().all(|e| e.item.starts_with("day-001/")));
    }

    #[test]
    fn a_take_played_as_written_is_correct_and_three_in_a_row_pass_the_day() {
        let day = lessons::piano().day(1).unwrap();
        let item = lessons::piano().item_of(1, &day.gate);
        let mut progress = fresh();
        let mut run = Run::new(1, &item, both(), Mode::Take, 3, false, &progress).unwrap();
        let mut last = None;
        for _ in 0..3 {
            run.keys = played_as_written(&run);
            let (summary, correct) = judge_take(&run);
            assert!(correct, "{summary:?}");
            last = Some(settle(&mut run, summary, correct, &mut progress, 20_000));
        }
        let last = last.unwrap();
        assert!(last.passed);
        assert!(last.day_passed);
        assert!(progress.courses[lessons::PIANO_ID].passed.contains_key(&1));
    }

    /// ⛔ TASK-406: a take that misses names where — the summary is the
    /// engine's, and a wrong take says what to fix.
    #[test]
    fn a_take_that_misses_is_not_correct_and_says_what_to_fix() {
        let day = lessons::piano().day(1).unwrap();
        let item = lessons::piano().item_of(1, &day.gate);
        let mut run = Run::new(1, &item, both(), Mode::Take, 3, false, &fresh()).unwrap();
        // Every note a semitone high.
        run.keys = played_as_written(&run)
            .into_iter()
            .map(|k| Caught {
                pitch: k.pitch.saturating_add(1),
                ..k
            })
            .collect();
        let (summary, correct) = judge_take(&run);
        assert!(!correct, "{summary:?}");
        assert!(summary.notes < 90, "{summary:?}");
        assert!(
            !summary.issues.is_empty() || summary.next.is_some(),
            "a missed take says what to fix: {summary:?}"
        );
    }

    #[test]
    fn a_ladder_begins_at_its_first_rung() {
        let item = lessons::piano().item_of(47, "c-scale-rh-60");
        let (_, _, e, _) = exercise_of(&item).unwrap();
        let ladder = e.ladder.expect("Day 47's scale climbs a ladder");
        let mut progress = fresh();
        let first = Run::new(47, &item, both(), Mode::Take, 3, false, &progress).unwrap();
        assert!((first.bpm - f32::from(ladder.from)).abs() < 0.01);
        progress
            .course(lessons::PIANO_ID)
            .tempo
            .insert(item.clone(), ladder.from + ladder.step);
        let reached = Run::new(47, &item, both(), Mode::Take, 3, false, &progress).unwrap();
        assert!((reached.bpm - f32::from(ladder.from + ladder.step)).abs() < 0.01);
    }

    #[test]
    fn wait_mode_moves_on_only_for_the_right_keys() {
        let day = lessons::piano().day(1).unwrap();
        let item = lessons::piano().item_of(1, &day.gate);
        let run = Run::new(1, &item, both(), Mode::Shown, 3, false, &fresh()).unwrap();
        let mut waiter = run.waiter();
        let first = waiter.next().unwrap().to_vec();
        let key = |pitch, down| Caught {
            tick: STILL,
            pitch,
            vel: 80,
            down,
        };
        let (wrong, _) = wait_on(&mut waiter, &[key(first[0].wrapping_add(1), true)]);
        assert_eq!(wrong, Some(first[0] + 1));
        assert_eq!(waiter.next().unwrap(), first.as_slice());
        let presses: Vec<Caught> = first.iter().map(|&p| key(p, true)).collect();
        let (wrong, _) = wait_on(&mut waiter, &presses);
        assert_eq!(wrong, None);
        assert_ne!(waiter.next().map(<[u8]>::to_vec), Some(first));
    }

    #[test]
    fn only_a_pass_schedules_a_review_and_once_a_day() {
        let day = lessons::piano().day(1).unwrap();
        let item = lessons::piano().item_of(1, &day.gate);
        let mut progress = fresh();
        let mut run = Run::new(1, &item, both(), Mode::Take, 1, false, &progress).unwrap();
        settle(&mut run, Summary::default(), false, &mut progress, 20_000);
        assert!(!progress.courses[lessons::PIANO_ID]
            .reviews
            .contains_key(&item));
        for _ in 0..3 {
            settle(&mut run, Summary::default(), true, &mut progress, 20_000);
        }
        let review = progress.courses[lessons::PIANO_ID].reviews[&item];
        assert_eq!((review.level, review.due), (1, 20_001));
    }

    #[test]
    fn only_the_gate_played_whole_in_tempo_passes_the_day() {
        let day = lessons::piano().day(1).unwrap();
        let item = lessons::piano().item_of(1, &day.gate);
        let whole = both();
        let slow = Practice {
            bpm: Some(40.0),
            ..whole
        };
        let some = Practice {
            bars: Some((1, 1)),
            ..whole
        };
        for (practice, mode) in [(whole, Mode::Shown), (slow, Mode::Take), (some, Mode::Take)] {
            let mut progress = fresh();
            let mut run = Run::new(1, &item, practice, mode, 1, false, &progress).unwrap();
            let out = settle(&mut run, Summary::default(), true, &mut progress, 20_000);
            assert!(out.passed && !out.day_passed, "{practice:?}");
        }
    }

    #[test]
    fn a_gate_only_tried_passes_its_day_in_wait_mode() {
        let day = lessons::piano().day(3).unwrap();
        let item = lessons::piano().item_of(3, &day.gate);
        let whole = both();
        let some = Practice {
            bars: Some((1, 1)),
            ..whole
        };
        for (practice, day_passed) in [(whole, true), (some, false)] {
            let mut progress = fresh();
            let mut run = Run::new(3, &item, practice, Mode::Shown, 1, false, &progress).unwrap();
            let out = settle(&mut run, Summary::default(), true, &mut progress, 20_000);
            assert_eq!((out.passed, out.day_passed), (true, day_passed));
        }
    }

    #[test]
    fn a_drill_is_answered_by_any_key_of_its_name() {
        let item = lessons::piano().item_of(3, "find-c");
        let progress = fresh();
        let run = Run::new(3, &item, both(), Mode::Shown, 1, false, &progress).unwrap();
        assert_eq!(run.expected().len(), 8, "a note a target");
        let mut waiter = run.waiter();
        assert_eq!(waiter.next(), Some(&[60][..]), "the C shown is middle C");
        let key = |pitch, down| Caught {
            tick: STILL,
            pitch,
            vel: 80,
            down,
        };
        let (wrong, _) = wait_on(&mut waiter, &[key(38, true), key(38, false)]);
        assert_eq!(wrong, Some(38));
        for _ in 0..8 {
            wait_on(&mut waiter, &[key(36, true), key(36, false)]);
        }
        assert!(waiter.finished());
        assert_eq!(waiter.notes(), 8);

        let mut take = Run::new(3, &item, both(), Mode::Take, 1, false, &progress).unwrap();
        assert!(!judge_take(&take).1, "a take with no keys is not correct");
        let ms = take.clock().ms_per_tick();
        take.keys = take
            .expected()
            .iter()
            .flat_map(|e| {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let on = (e.on / ms) as u32;
                [
                    Caught {
                        tick: on,
                        pitch: 84,
                        vel: 80,
                        down: true,
                    },
                    Caught {
                        tick: on + 100,
                        pitch: 84,
                        vel: 0,
                        down: false,
                    },
                ]
            })
            .collect();
        let (summary, correct) = judge_take(&take);
        assert!(correct, "{summary:?}");
    }
}
