//! ⛔⛔⛔ **THE LESSONS, THROUGH HANDSCORE'S OWN COMMANDS** — Phase M5: TASK-401
//! (the engine, the 15 courses, the day player), TASK-402 (the making steps),
//! TASK-403 (*Show me*), TASK-406 (the grade), TASK-407 (history and the
//! portfolio), TASK-408 (the classics and the passages).
//!
//! Every test drives the shipped bridge (`Bridge::with_desk`: the shipped
//! handlers over stores in a scratch folder and keys played by hand), with a
//! real `Session` — so what is proven here is what the page's `invoke` reaches.
//!
//! ⛔ **The owner's answer, held** (2026-11-04, FR-112): a lesson parks the
//! producer's project — its unsaved changes and its undo history — and puts it
//! back **byte for byte**; a lesson waits while a room is shared; the scratch is
//! never journalled; every course's Day is walked at the engine level.

use std::path::{Path, PathBuf};

use wavelyne_app::score::lessons::{Played, Struck};
use wavelyne_app::score::{Answer, Bridge, Cue, Desk};
use wavelyne_app::session::Session;
use wavelyne_audio::engine::Observed;
use wavelyne_audio::transport::SUBTICKS_PER_TICK;
use wavelyne_project::template::Template;
use wavelyne_project::{ops, AuthorId, TrackKind};
use wavelyne_score::lessons::{self, Step};
use serde_json::{json, Value};

// ⚠ Workspace dependencies this test does not use.
use engine as _;
use freally_extract as _;
use freally_library as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_studio as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;

/// A folder of the test's own, empty.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavelyne-teaches-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap_or_else(|error| panic!("a scratch folder: {error}"));
    dir
}

/// The shipped bridge over a desk in `dir`, its keys played by hand.
fn bridge(dir: &Path) -> (Bridge, Played) {
    let keys = Played::default();
    let desk = Desk::at(
        Some(dir.join("Freally Wavelyne")),
        Some(dir.join("Freally Handscore")),
        Box::new(keys.clone()),
    );
    (Bridge::with_desk(desk), keys)
}

/// One request: the answer, and the response as JSON.
fn ask(
    bridge: &Bridge,
    session: &mut Session,
    transport: &Observed,
    command: &str,
    args: Option<Value>,
) -> (Answer, Value) {
    let mut body = json!({ "id": 9, "command": command });
    if let Some(args) = args {
        body["args"] = args;
    }
    let answer = bridge.handle(body.to_string().as_bytes(), session, transport, 1_000);
    let reply = serde_json::to_value(&answer.response)
        .unwrap_or_else(|error| panic!("a response is JSON: {error}"));
    (answer, reply)
}

/// The answer's `ok`, or a failure naming the refusal.
fn ok(reply: &Value) -> &Value {
    assert!(reply.get("error").is_none(), "refused: {reply}");
    &reply["ok"]
}

/// A transport standing still at the start.
fn still() -> Observed {
    Observed::default()
}

/// A transport rolling at `tick`.
fn rolling(tick: u64) -> Observed {
    Observed {
        position: tick * SUBTICKS_PER_TICK,
        rolling: true,
        ..Observed::default()
    }
}

/// A gesture landed, or a failure naming it.
fn landed<T>(what: &str, result: Result<T, wavelyne_app::session::SessionError>) -> T {
    result.unwrap_or_else(|error| panic!("{what}: {error}"))
}

/// A producer's project with work in it: saved once, then changed again.
fn producers_project(dir: &Path) -> Session {
    let journals = dir.join("journals");
    std::fs::create_dir_all(&journals).unwrap_or_else(|error| panic!("a journal folder: {error}"));
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, Some(journals));
    landed(
        "a rename",
        session.commit(ops::rename_project("My Song"), 1),
    );
    landed("a tempo", session.commit(ops::set_tempo(97.0), 2));
    session
        .save_as(&dir.join("My Song.wavelyne"), 3)
        .unwrap_or_else(|error| panic!("saved: {error}"));
    // ⛔ Unsaved work, and an undo history to keep.
    landed(
        "a track",
        session.commit(ops::add_new_track(TrackKind::Midi, "Keys"), 4),
    );
    landed("another tempo", session.commit(ops::set_tempo(101.0), 5));
    session
}

/// Every file in `dir`.
fn files_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// ⛔⛔ TASK-401 (owner, 2026-11-04): a lesson run leaves the producer's
/// project byte-identical — its unsaved changes and its undo history — and the
/// scratch is never journalled.
#[test]
fn a_lesson_parks_the_producers_project_and_puts_it_back_byte_for_byte() {
    let dir = folder("parks");
    let (bridge, keys) = bridge(&dir);
    let mut session = producers_project(&dir);
    let snapshot = session.snapshot();
    let summary = session.summary();
    let log: Vec<_> = session
        .project()
        .log()
        .operations()
        .iter()
        .map(|op| op.id)
        .collect();
    assert!(summary.dirty && summary.can_undo, "{summary:?}");
    let journals = files_in(&dir.join("journals"));

    // Lessons opened: the lesson's own project in the window.
    let (answer, reply) = ask(&bridge, &mut session, &still(), "lessons_enter", None);
    assert!(answer.replaced, "the project in the window was swapped");
    assert_eq!(ok(&reply)["course"], "piano", "{reply}");
    let lesson = session
        .summary()
        .lesson
        .expect("the window says a lesson is open");
    assert_eq!(lesson.producer, "My Song");
    assert!(lesson.producer_dirty);
    assert_eq!(
        session.project().track_count(),
        0,
        "the lesson's own, empty"
    );
    assert!(session.path().is_none(), "⛔ never the producer's file");
    assert!(bridge.lesson_open());

    // A Day's gate on the stage, watched, then a take.
    let day = lessons::piano().day(1).expect("Day 1");
    let item = lessons::piano().item_of(1, &day.gate);
    let (answer, reply) = ask(
        &bridge,
        &mut session,
        &still(),
        "lessons_show",
        Some(json!({ "day": 1, "item": item, "mode": "watch" })),
    );
    let shown = ok(&reply);
    assert!(
        answer.committed,
        "the exercise is a track of the lesson's project"
    );
    assert!(answer.cues.contains(&Cue::Play), "the transport plays it");
    assert_eq!(session.project().track_count(), 1);
    assert!(
        shown["loaded"]["trackId"].is_string(),
        "the stage follows the lesson's track: {shown}"
    );
    let track = session.project().tracks()[0].clone();
    assert!(track.armed, "the learner's keyboard plays it");
    assert!(
        !track.chain.devices.is_empty(),
        "on the course's instrument"
    );

    let (_, reply) = ask(
        &bridge,
        &mut session,
        &still(),
        "lessons_show",
        Some(json!({ "day": 1, "item": item, "mode": "timed", "reps": 3 })),
    );
    let count_in = ok(&reply)["countIn"].as_u64().expect("a count-in");
    assert!(count_in > 0, "the scratch's bar 1 counts in");
    assert!(keys.armed(), "the lesson listens to the keys");
    keys.play(&[Struck {
        at: Some(count_in),
        pitch: 60,
        vel: 90,
        down: true,
    }]);
    let (_, reply) = ask(
        &bridge,
        &mut session,
        &still(),
        "lessons_take_stop",
        Some(json!({ "today": 20_000 })),
    );
    assert!(ok(&reply)["summary"]["notes"].is_number(), "{reply}");
    // ⚠ The scratch's work, journalled nowhere.
    session.flush(wavelyne_project::journal::FlushReason::Closing);
    assert_eq!(
        files_in(&dir.join("journals")),
        journals,
        "⛔ no journal of the lesson's"
    );

    // Leaving: the producer's project, exactly.
    let (answer, reply) = ask(&bridge, &mut session, &still(), "lessons_exit", None);
    ok(&reply);
    assert!(answer.replaced);
    assert!(!bridge.lesson_open());
    assert_eq!(session.snapshot(), snapshot, "⛔ byte for byte");
    assert_eq!(
        session.summary(),
        summary,
        "its unsaved changes and its undo"
    );
    let after: Vec<_> = session
        .project()
        .log()
        .operations()
        .iter()
        .map(|op| op.id)
        .collect();
    assert_eq!(after, log, "its history, operation by operation");
    // ⛔ And its undo still undoes its own last change.
    session.undo(6).expect("an undo").expect("a step undone");
    assert!(
        (wavelyne_project::timeline::tempo_at(0, session.project().tempo_map()) - 97.0).abs()
            < 1e-9
    );
    // ⛔ Saved after the lesson, the file is the producer's own.
    session
        .save_as(&dir.join("After.wavelyne"), 7)
        .expect("saved after");
    assert!(session.summary().lesson.is_none());
    let _ = std::fs::remove_dir_all(dir);
}

/// ⛔ TASK-401: a lesson waits while a room is shared — refused, and nothing
/// swapped.
#[test]
fn a_lesson_waits_while_a_room_is_shared() {
    let dir = folder("room");
    let (bridge, _) = bridge(&dir);
    let mut session = producers_project(&dir);
    session.set_sharing(true);
    let snapshot = session.snapshot();
    let (answer, reply) = ask(&bridge, &mut session, &still(), "lessons_enter", None);
    assert_eq!(reply["error"]["key"], "bridge.lessonInRoom", "{reply}");
    assert!(!answer.replaced);
    assert!(!bridge.lesson_open());
    assert_eq!(session.snapshot(), snapshot);
    let _ = std::fs::remove_dir_all(dir);
}

/// ⛔ TASK-401: a door that replaces the project (`src-tauri`'s
/// `leave_lesson`) puts the producer's back first.
#[test]
fn a_door_puts_the_producers_project_back_first() {
    let dir = folder("door");
    let (bridge, _) = bridge(&dir);
    let mut session = producers_project(&dir);
    let snapshot = session.snapshot();
    ok(&ask(&bridge, &mut session, &still(), "lessons_enter", None).1);
    assert!(bridge.leave_lesson(&mut session));
    assert_eq!(session.snapshot(), snapshot);
    assert!(!bridge.leave_lesson(&mut session), "nothing parked twice");
    let _ = std::fs::remove_dir_all(dir);
}

/// ⛔ 425.2 (A-R): the recent list is the machine's, not the project's — the
/// scratch carries it in (`Session::scratch`), so a change made to it while a
/// lesson is open (a row removed, the list cleared) is still made once the
/// producer's project is back, and is never written back over by the parked
/// copy.
#[test]
fn the_recent_list_changed_during_a_lesson_stays_changed() {
    let dir = folder("recent");
    let (bridge, _) = bridge(&dir);
    let mut session = producers_project(&dir);
    assert_eq!(session.recent().entries.len(), 1, "My Song was saved");
    ok(&ask(&bridge, &mut session, &still(), "lessons_enter", None).1);
    // What `recent_clear` does: the list cleared, in the session in the window.
    session.set_recent(wavelyne_project::io::RecentProjects::new());
    ok(&ask(&bridge, &mut session, &still(), "lessons_exit", None).1);
    assert!(
        session.recent().entries.is_empty(),
        "⛔ the recent list cleared during the lesson came back: {:?}",
        session.recent().entries
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// ⛔⛔ 425.2 (A-R): a lesson's project is never saved over the file of the
/// project it parked. Ctrl+S in a lesson asks where to save the LESSON's
/// project; picked there, the producer's own file would hold the lesson while
/// the parked project still believed it was saved in it — and it would be lost
/// with no unsaved-changes mark. Refused; saved anywhere else, it is saved.
#[test]
fn a_lesson_is_never_saved_over_the_producers_file() {
    let dir = folder("overwrite");
    let (bridge, _) = bridge(&dir);
    let mut session = producers_project(&dir);
    let file = dir.join("My Song.wavelyne");
    let on_disk = std::fs::read(&file).unwrap_or_else(|error| panic!("saved: {error}"));
    let snapshot = session.snapshot();
    ok(&ask(&bridge, &mut session, &still(), "lessons_enter", None).1);
    assert!(
        session.save_as(&file, 10).is_err(),
        "⛔ the lesson was saved over the producer's own file"
    );
    assert_eq!(
        std::fs::read(&file).unwrap_or_default(),
        on_disk,
        "⛔ the producer's file is as it was"
    );
    session
        .save_as(&dir.join("Lesson.wavelyne"), 11)
        .unwrap_or_else(|error| panic!("a lesson saved elsewhere: {error}"));
    ok(&ask(&bridge, &mut session, &still(), "lessons_exit", None).1);
    assert_eq!(session.snapshot(), snapshot);
    assert_eq!(session.path(), Some(file.as_path()), "still the producer's");
    let _ = std::fs::remove_dir_all(dir);
}

/// ⛔ A lesson commits nothing to the producer's project: the lesson's commands
/// are refused until Lessons is opened.
#[test]
fn nothing_reaches_the_producers_project() {
    let dir = folder("never");
    let (bridge, _) = bridge(&dir);
    let mut session = producers_project(&dir);
    let snapshot = session.snapshot();
    let day = lessons::piano().day(1).expect("Day 1");
    let item = lessons::piano().item_of(1, &day.gate);
    let (answer, reply) = ask(
        &bridge,
        &mut session,
        &still(),
        "lessons_show",
        Some(json!({ "day": 1, "item": item, "mode": "watch" })),
    );
    assert_eq!(reply["error"]["key"], "bridge.badArgs", "{reply}");
    assert!(!answer.committed);
    assert_eq!(session.snapshot(), snapshot);
    let _ = std::fs::remove_dir_all(dir);
}

/// Every note the stage's reading of the lesson's track holds: its start (the
/// project's tick), its length and its pitch.
fn stage_notes(loaded: &Value) -> Vec<(u64, u64, u8)> {
    let arrangement = &loaded["arrangement"];
    let parts = arrangement["parts"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|part| part["notes"].as_array().into_iter().flatten());
    let drums = arrangement["drums"]["notes"]
        .as_array()
        .into_iter()
        .flatten();
    parts
        .chain(drums)
        .filter_map(|note| {
            Some((
                note["startTick"].as_u64()?,
                note["lenTicks"].as_u64()?,
                u8::try_from(note["pitch"].as_u64()?).ok()?,
            ))
        })
        .collect()
}

/// The first Day of `course` whose gate is played (watch, try, timed or
/// perform), and its gate's item.
fn played_day(course: &'static lessons::Course) -> Option<(u16, String)> {
    course.days().iter().find_map(|d| {
        let played = d.steps.iter().any(|s| {
            matches!(
                s,
                Step::Try { .. } | Step::Timed { .. } | Step::Perform { .. }
            ) && s.exercise() == Some(d.gate.as_str())
        });
        let exercise = d.exercise(&d.gate)?;
        // ⚠ Not one the stage plays a hand of beside the learner's.
        (played && exercise.ear.is_none() && exercise.along.is_none())
            .then(|| (d.day, course.item_of(d.day, &d.gate)))
    })
}

/// The first Day of `course` that asks an ear drill, and its drill's item.
fn asked_day(course: &'static lessons::Course) -> Option<(u16, String)> {
    course.days().iter().find_map(|d| {
        d.steps.iter().find_map(|s| match s {
            Step::Ask { .. } => {
                let id = s.exercise()?;
                d.exercise(id)?.ear.as_ref()?;
                Some((d.day, course.item_of(d.day, id)))
            }
            _ => None,
        })
    })
}

/// ⛔⛔ TASK-401's Verify, at the engine level: **a Day walked in every
/// course** — its map, the Day, its gate watched on the stage (a track the
/// transport plays, the stage's reading of it), then a take of it played as
/// written on the keys, judged correct and graded. A course of making steps
/// has its making steps listed, and opens one.
#[test]
fn a_day_is_walked_in_every_course() {
    let dir = folder("walked");
    let (bridge, keys) = bridge(&dir);
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    ok(&ask(&bridge, &mut session, &still(), "lessons_enter", None).1);
    let mut walked = Vec::new();
    for course in &lessons::COURSES {
        let map = ask(
            &bridge,
            &mut session,
            &still(),
            "lessons_course",
            Some(json!({ "course": course.id })),
        )
        .1;
        assert_eq!(ok(&map)["course"], course.id);
        if played_day(course).is_none() {
            if let Some((day, item)) = asked_day(course) {
                // An ear course: its drill asked on the stage, question 1 first.
                let shown = ask(
                    &bridge,
                    &mut session,
                    &still(),
                    "lessons_show",
                    Some(json!({ "day": day, "item": item, "mode": "ask" })),
                )
                .1;
                assert!(ok(&shown)["questions"].as_u64() >= Some(1), "{shown}");
                assert!(ok(&shown)["loaded"]["trackId"].is_string());
                let status = ask(
                    &bridge,
                    &mut session,
                    &rolling(0),
                    "lessons_ask_status",
                    Some(json!({ "today": 20_000 })),
                )
                .1;
                assert_eq!(ok(&status)["state"], "asking", "{status}");
                walked.push(course.id);
                continue;
            }
        }
        let Some((day, item)) = played_day(course) else {
            // A course of making steps: its first Day lists one, which opens.
            let first = course.days().first().expect("a Day");
            let view = ask(
                &bridge,
                &mut session,
                &still(),
                "lessons_day",
                Some(json!({ "course": course.id, "day": first.day, "today": 20_000 })),
            )
            .1;
            let steps = ok(&view)["steps"].as_array().expect("steps").clone();
            let make = steps
                .iter()
                .find(|s| s["kind"] == "make")
                .unwrap_or_else(|| panic!("{}: a making step on Day {}", course.id, first.day));
            let step = make["item"]
                .as_str()
                .and_then(|i| i.rsplit('/').next())
                .expect("its id");
            let (_, opened) = ask(
                &bridge,
                &mut session,
                &still(),
                "lessons_make_start",
                Some(json!({ "course": course.id, "day": first.day, "step": step })),
            );
            // ⚠ A start the bake has not made is refused politely, never a panic.
            assert!(
                opened.get("ok").is_some() || opened["error"]["key"] == "bridge.startMissing",
                "{}: {opened}",
                course.id
            );
            walked.push(course.id);
            continue;
        };
        ok(&ask(
            &bridge,
            &mut session,
            &still(),
            "lessons_day",
            Some(json!({ "course": course.id, "day": day, "today": 20_000 })),
        )
        .1);
        let watched = ask(
            &bridge,
            &mut session,
            &still(),
            "lessons_show",
            Some(json!({ "day": day, "item": item, "mode": "watch" })),
        )
        .1;
        let notes = stage_notes(&ok(&watched)["loaded"]);
        assert!(
            !notes.is_empty(),
            "{}: the stage shows the exercise",
            course.id
        );
        let taken = ask(
            &bridge,
            &mut session,
            &still(),
            "lessons_show",
            Some(json!({ "day": day, "item": item, "mode": "timed", "reps": 1 })),
        )
        .1;
        ok(&taken);
        // Played as written: every note on its tick, held most of its length.
        let mut played: Vec<Struck> = notes
            .iter()
            .flat_map(|&(at, len, pitch)| {
                [
                    Struck {
                        at: Some(at),
                        pitch,
                        vel: 90,
                        down: true,
                    },
                    Struck {
                        at: Some(at + len * 9 / 10),
                        pitch,
                        vel: 0,
                        down: false,
                    },
                ]
            })
            .collect();
        played.sort_by_key(|key| (key.at, !key.down));
        keys.play(&played);
        let judged = ask(
            &bridge,
            &mut session,
            &rolling(0),
            "lessons_take_stop",
            Some(json!({ "today": 20_000 })),
        )
        .1;
        let outcome = ok(&judged);
        assert_eq!(
            outcome["correct"], true,
            "{} Day {day}: a take as written is correct: {outcome}",
            course.id
        );
        assert!(outcome["summary"]["notes"].as_u64() >= Some(90));
        walked.push(course.id);
    }
    assert_eq!(walked.len(), lessons::COURSES.len(), "every course");
    ok(&ask(&bridge, &mut session, &still(), "lessons_exit", None).1);
    let _ = std::fs::remove_dir_all(dir);
}

/// ⛔ TASK-401: Wait mode moves on only for the right keys, and its end is
/// judged.
#[test]
fn wait_mode_waits_for_the_right_keys() {
    let dir = folder("wait");
    let (bridge, keys) = bridge(&dir);
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    ok(&ask(&bridge, &mut session, &still(), "lessons_enter", None).1);
    let day = lessons::piano().day(1).expect("Day 1");
    let item = lessons::piano().item_of(1, &day.gate);
    let shown = ask(
        &bridge,
        &mut session,
        &still(),
        "lessons_show",
        Some(json!({ "day": 1, "item": item, "mode": "wait", "reps": 1 })),
    )
    .1;
    let first: Vec<u8> =
        serde_json::from_value(ok(&shown)["next"].clone()).expect("the first keys");
    let key = |pitch, down| Struck {
        at: None,
        pitch,
        vel: 80,
        down,
    };
    keys.play(&[key(first[0] + 1, true), key(first[0] + 1, false)]);
    let status = ask(
        &bridge,
        &mut session,
        &still(),
        "lessons_wait_status",
        Some(json!({ "today": 20_000 })),
    )
    .1;
    assert_eq!(ok(&status)["wrong"], first[0] + 1, "{status}");
    assert_eq!(ok(&status)["done"], false);
    // Then every key it waits for, until it ends.
    for _ in 0..512 {
        let status = ask(
            &bridge,
            &mut session,
            &still(),
            "lessons_wait_status",
            Some(json!({ "today": 20_000 })),
        )
        .1;
        if ok(&status)["done"] == true {
            assert!(ok(&status)["outcome"]["summary"].is_object(), "{status}");
            ok(&ask(&bridge, &mut session, &still(), "lessons_exit", None).1);
            let _ = std::fs::remove_dir_all(dir);
            return;
        }
        let next: Vec<u8> = serde_json::from_value(ok(&status)["next"].clone()).unwrap_or_default();
        let presses: Vec<Struck> = next
            .iter()
            .map(|&p| key(p, true))
            .chain(next.iter().map(|&p| key(p, false)))
            .collect();
        keys.play(&presses);
    }
    panic!("Wait mode never ended");
}

/// ⛔ TASK-403: *Show me* plays the step through the transport, loops what is
/// asked, grades nothing, and puts the step back still.
#[test]
fn show_me_plays_the_step_and_puts_it_back() {
    let dir = folder("showme");
    let (bridge, keys) = bridge(&dir);
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    ok(&ask(&bridge, &mut session, &still(), "lessons_enter", None).1);
    let item = lessons::piano().item_of(47, "c-scale-rh-60");
    ok(&ask(
        &bridge,
        &mut session,
        &still(),
        "lessons_show",
        Some(json!({ "day": 47, "item": item, "mode": "wait" })),
    )
    .1);
    let (answer, reply) = ask(
        &bridge,
        &mut session,
        &still(),
        "lessons_preview",
        Some(json!({ "day": 47, "item": item })),
    );
    let preview = ok(&reply);
    assert!(answer.cues.contains(&Cue::Play), "Show me plays");
    assert!(preview["loaded"]["trackId"].is_string());
    assert!(!keys.armed(), "⛔ nothing listened to");
    let bars = preview["barTicks"].as_array().map_or(0, Vec::len);
    assert!(bars >= 1);
    // The same step, looped over its first bar: only the loop changes.
    let (_, reply) = ask(
        &bridge,
        &mut session,
        &still(),
        "lessons_preview",
        Some(json!({ "day": 47, "item": item, "from": 1, "to": 1 })),
    );
    assert!(ok(&reply)["loaded"].is_null(), "{reply}");
    assert!(ok(&reply)["loop"].is_array());
    assert!(session.project().loop_span().enabled || session.project().loop_span().end > 0);
    let (answer, reply) = ask(&bridge, &mut session, &still(), "lessons_preview_end", None);
    assert!(ok(&reply)["trackId"].is_string(), "the step back: {reply}");
    assert!(!answer.cues.contains(&Cue::Play), "back, still");
    let _ = std::fs::remove_dir_all(dir);
}

/// ⛔ TASK-407: the place, the clocks and Read Aloud are kept in `lessons.json`
/// and read back by a later launch; *Continue* resumes exactly.
#[test]
fn history_survives_a_restart() {
    let dir = folder("history");
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    {
        let (bridge, _) = bridge(&dir);
        ok(&ask(&bridge, &mut session, &still(), "lessons_enter", None).1);
        ok(&ask(
            &bridge,
            &mut session,
            &still(),
            "lessons_place_set",
            Some(json!({ "course": "bass", "place": { "day": 3, "step": 2, "word": 17, "bars": null, "tempo": 70, "hand": null, "view": null } })),
        )
        .1);
        let clocks = ask(
            &bridge,
            &mut session,
            &still(),
            "lessons_clock_add",
            Some(json!({ "course": "bass", "day": 3, "seconds": 45, "today": 20_000 })),
        )
        .1;
        assert_eq!(ok(&clocks)["total"], 45, "{clocks}");
        ok(&ask(
            &bridge,
            &mut session,
            &still(),
            "lessons_read_aloud_set",
            Some(json!({ "on": true, "voice": null, "pace": 9.0 })),
        )
        .1);
        ok(&ask(&bridge, &mut session, &still(), "lessons_exit", None).1);
    }
    let (bridge, _) = bridge(&dir);
    let map = ask(&bridge, &mut session, &still(), "lessons_enter", None).1;
    let map = ok(&map);
    assert_eq!(map["course"], "bass", "the course open last: {map}");
    assert_eq!(map["place"]["day"], 3);
    assert_eq!(map["place"]["word"], 17);
    assert_eq!(map["clocks"]["total"], 45);
    assert_eq!(map["readAloud"]["on"], true);
    assert_eq!(map["readAloud"]["pace"], 2.0, "the pace held to its range");
    assert!(dir
        .join("Freally Wavelyne")
        .join("lessons")
        .join("lessons.json")
        .is_file());
    let _ = std::fs::remove_dir_all(dir);
}

/// ⛔ TASK-407: on first run Handscore's stores come over and are said once.
#[test]
fn the_first_lessons_say_what_came_from_handscore() {
    let dir = folder("brought");
    let handscore = dir.join("Freally Handscore");
    std::fs::create_dir_all(&handscore).expect("Handscore's folder");
    std::fs::write(
        handscore.join("lessons.json"),
        r#"{"version":1,"courses":{"guitar":{"passed":{"1":20000}}},"last":"guitar"}"#,
    )
    .expect("a store");
    let (bridge, _) = bridge(&dir);
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let first = ask(&bridge, &mut session, &still(), "lessons_enter", None).1;
    let first = ok(&first);
    assert_eq!(first["course"], "guitar", "{first}");
    assert_eq!(first["broughtOver"]["came"], json!(["lessons.json"]));
    let again = ask(&bridge, &mut session, &still(), "lessons_enter", None).1;
    assert!(ok(&again).get("broughtOver").is_none(), "said once");
    let _ = std::fs::remove_dir_all(dir);
}

/// ⛔ TASK-402, TASK-406, TASK-407: the notebook page is kept with the
/// portfolio, a target marked intended is kept with the course.
#[test]
fn the_portfolio_keeps_the_notebook_and_intended_targets() {
    let dir = folder("portfolio");
    let (bridge, _) = bridge(&dir);
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    ok(&ask(&bridge, &mut session, &still(), "lessons_enter", None).1);
    // The first notebook step in any course, and the first target of any step.
    let mut notebook = None;
    let mut target = None;
    for course in &lessons::COURSES {
        for d in course.days() {
            for s in &d.steps {
                if let Step::Make {
                    id, tool, targets, ..
                } = s
                {
                    if notebook.is_none() && *tool == wavelyne_score::lessons::day::Tool::Notebook
                    {
                        notebook = Some((course.id, d.day, id.clone()));
                    }
                    if target.is_none() {
                        if let Some(first) = targets.first() {
                            target = Some((course.id, d.day, id.clone(), first.clone()));
                        }
                    }
                }
            }
        }
    }
    let (course, day, step) = notebook.expect("a notebook step");
    ok(&ask(
        &bridge,
        &mut session,
        &still(),
        "lessons_notebook",
        Some(json!({ "course": course, "day": day, "step": step, "text": "Golden Hour" })),
    )
    .1);
    let page = ask(
        &bridge,
        &mut session,
        &still(),
        "lessons_notebook",
        Some(json!({ "course": course, "day": day, "step": step })),
    )
    .1;
    assert_eq!(ok(&page)["text"], "Golden Hour");
    let (course, day, step, first) = target.expect("a target");
    let marked = ask(
        &bridge,
        &mut session,
        &still(),
        "lessons_intended",
        Some(json!({ "course": course, "day": day, "step": step, "target": first, "on": true })),
    )
    .1;
    assert_eq!(ok(&marked), &json!([first]));
    let view = ask(
        &bridge,
        &mut session,
        &still(),
        "lessons_day",
        Some(json!({ "course": course, "day": day, "today": 20_000 })),
    )
    .1;
    let shown = ok(&view)["steps"].as_array().and_then(|steps| {
        steps
            .iter()
            .find(|s| s["intended"] == json!([first]))
            .cloned()
    });
    assert!(shown.is_some(), "the Day shows it marked: {view}");
    assert!(dir
        .join("Freally Wavelyne")
        .join("lessons")
        .join("portfolio.json")
        .is_file());
    let _ = std::fs::remove_dir_all(dir);
}

/// ⛔ TASK-408: every classic is listed; one opened outside a lesson lands as
/// tracks in the producer's own project — one undo step — and only its chords
/// may leave; inside a lesson, into the lesson's project.
#[test]
fn a_classic_opens_as_a_project_or_as_lesson_material() {
    let dir = folder("classics");
    let (bridge, _) = bridge(&dir);
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let tracks = session.project().track_count();
    let list = ask(&bridge, &mut session, &still(), "classics_list", None).1;
    assert_eq!(ok(&list).as_array().map(Vec::len), Some(62));
    let (answer, opened) = ask(
        &bridge,
        &mut session,
        &still(),
        "classic_load",
        Some(json!({ "id": "ode-to-joy" })),
    );
    let opened = ok(&opened).clone();
    assert!(answer.committed);
    assert!(
        session.project().track_count() > tracks,
        "its parts as tracks"
    );
    let locked = opened["match"]["locked"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(
        !locked.contains(&json!("chords")),
        "its chords may leave: {opened}"
    );
    assert!(locked.contains(&json!("melody")), "its melody may not");
    assert_eq!(opened["asLesson"], false);
    // ⛔ 425.5b: the answer is `open_song`'s, which the page reads as
    // `SongOpened` (`src/score/lib/bridge-types.ts`) and its stand-in answers
    // (`src/score/test/ipc-mock-lessons.ts`) — never Handscore's bare `Told`,
    // which the page once took it for and threw on, the song on stage its
    // `loaded`.
    let mut keys: Vec<&str> = opened
        .as_object()
        .map(|answer| answer.keys().map(String::as_str).collect())
        .unwrap_or_default();
    keys.sort_unstable();
    assert_eq!(keys, ["asLesson", "loaded", "match", "tracks"], "{opened}");
    assert!(
        opened["loaded"]["arrangement"].is_object() && opened["loaded"]["trackId"].is_string(),
        "the song on stage is the answer's `loaded`: {opened}"
    );
    session.undo(2).expect("an undo").expect("one step");
    assert_eq!(session.project().track_count(), tracks, "one undo step");
    let (_, unknown) = ask(
        &bridge,
        &mut session,
        &still(),
        "classic_load",
        Some(json!({ "id": "nope" })),
    );
    assert_eq!(unknown["error"]["key"], "bridge.unknownClassic");

    ok(&ask(&bridge, &mut session, &still(), "lessons_enter", None).1);
    let opened = ask(
        &bridge,
        &mut session,
        &still(),
        "fixture_load",
        Some(json!({ "id": wavelyne_score::fixtures::ALL[0].id })),
    )
    .1;
    assert_eq!(ok(&opened)["asLesson"], true, "{opened}");
    assert!(ok(&opened)["loaded"]["trackId"].is_string());
    let passages = ask(&bridge, &mut session, &still(), "fixtures_list", None).1;
    assert_eq!(
        ok(&passages).as_array().map(Vec::len),
        Some(wavelyne_score::fixtures::ALL.len())
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// ⛔ TASK-401's `@perf.lesson-latency`, at the bridge: polling a take and a
/// Wait run is cheap enough to do every frame — a hundred polls, each well
/// under a frame.
#[test]
fn polling_a_lesson_is_cheap() {
    let dir = folder("latency");
    let (bridge, _) = bridge(&dir);
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    ok(&ask(&bridge, &mut session, &still(), "lessons_enter", None).1);
    let day = lessons::piano().day(1).expect("Day 1");
    let item = lessons::piano().item_of(1, &day.gate);
    ok(&ask(
        &bridge,
        &mut session,
        &still(),
        "lessons_show",
        Some(json!({ "day": 1, "item": item, "mode": "timed" })),
    )
    .1);
    let mut took = Vec::new();
    for at in 0..100_u64 {
        let started = std::time::Instant::now();
        let status = ask(
            &bridge,
            &mut session,
            &rolling(at * 100),
            "lessons_take_status",
            None,
        )
        .1;
        took.push(started.elapsed());
        assert!(ok(&status)["state"].is_string());
    }
    took.sort();
    let median = took[took.len() / 2];
    assert!(
        median < std::time::Duration::from_millis(16),
        "a poll's median is {median:?}, past a frame"
    );
    let _ = std::fs::remove_dir_all(dir);
}

// ---------------------------------------------------------------------------
// The lessons-integration gaps (2026-11-04): the print measured, the flow take,
// a version brought back as one step, every notebook page, judged by ear.

/// Ears of the test's own: Listen on for every course, the input always
/// opening, and what it hears queued by the test — onsets on the project's
/// ticks.
#[derive(Clone, Default)]
struct FakeEars {
    queued: std::sync::Arc<std::sync::Mutex<Vec<u32>>>,
}

impl FakeEars {
    fn hear(&self, ticks: impl IntoIterator<Item = u32>) {
        self.queued
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .extend(ticks);
    }
}

impl wavelyne_app::score::Ears for FakeEars {
    fn listens(&self, _course: &str) -> bool {
        true
    }

    fn monitors(&self, _course: &str) -> bool {
        false
    }

    fn stage(
        &mut self,
        _course: &str,
        _track: &wavelyne_project::Track,
    ) -> Option<wavelyne_project::Track> {
        None
    }

    fn unstage(&mut self) {}

    fn open(
        &mut self,
        _kind: wavelyne_score::listen::ListenKind,
    ) -> Result<(), wavelyne_app::score::BridgeError> {
        Ok(())
    }

    fn close(&mut self) {}

    fn drain(&mut self, start: u64, into: &mut Vec<wavelyne_score::follow::heard::Detection>) {
        let mut queued = self
            .queued
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        into.extend(queued.drain(..).map(|tick| {
            wavelyne_score::follow::heard::Detection {
                detected: wavelyne_score::listen::Detected::Onset {
                    at: 0,
                    level_db: -20,
                },
                tick: u64::from(tick)
                    .checked_sub(start)
                    .and_then(|t| u32::try_from(t).ok()),
            }
        }));
    }

    fn latency_ms(&self) -> f64 {
        0.0
    }
}

/// The shipped bridge over a desk in `dir` hearing through `ears`.
fn bridge_hearing(dir: &Path, ears: &FakeEars) -> Bridge {
    let desk = Desk::at(
        Some(dir.join("Freally Wavelyne")),
        Some(dir.join("Freally Handscore")),
        Box::new(Played::default()),
    )
    .with_ears(Box::new(ears.clone()));
    Bridge::with_desk(desk)
}

/// The first making step of any course `pick` takes (its tool, its targets,
/// whether it has a start): its course, Day and id.
fn making_step(
    pick: impl Fn(wavelyne_score::lessons::day::Tool, &[String], bool) -> bool,
) -> Option<(&'static str, u16, String)> {
    lessons::COURSES.iter().find_map(|course| {
        course.days().iter().find_map(|d| {
            d.steps.iter().find_map(|s| match s {
                Step::Make {
                    id,
                    tool,
                    targets,
                    start,
                    ..
                } if pick(*tool, targets, start.is_some()) => Some((course.id, d.day, id.clone())),
                _ => None,
            })
        })
    })
}

/// A line of `words` in each of the first `bars` bars, on the scratch's melody.
fn words_on_the_melody(session: &mut Session, bars: u64, words: &str, at: i64) {
    let project = session.project();
    let melody = project
        .tracks()
        .into_iter()
        .find(|t| t.name.to_lowercase().contains("melody"))
        .unwrap_or_else(|| panic!("a melody track"));
    let bar = u64::from(project.ppq()) * 4;
    let lines = (0..bars)
        .map(|b| wavelyne_project::lyrics::LyricLine {
            start_tick: b * bar,
            end_tick: (b + 1) * bar,
            text: words.to_owned(),
            syllables: Vec::new(),
        })
        .collect();
    let sheet = wavelyne_project::lyrics::LyricTrack {
        id: project
            .lyrics_for(melody.id)
            .map_or_else(wavelyne_project::LyricTrackId::new, |s| s.id),
        linked_track_id: melody.id,
        name: melody.name.clone(),
        lines,
    };
    landed("words", session.commit(ops::set_lyrics(sheet), at));
}

/// ⛔ TASK-407 (the lessons-integration gaps, item 4): a named version brought
/// back — its song, its words and its name — is ONE undo step.
#[test]
fn a_version_brought_back_is_one_undo_step() {
    use wavelyne_score::lessons::day::Tool;
    let dir = folder("restore");
    let (bridge, _) = bridge(&dir);
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    ok(&ask(&bridge, &mut session, &still(), "lessons_enter", None).1);
    let (course, day, step) =
        making_step(|tool, _, start| tool == Tool::Song && start).expect("a song step");
    ok(&ask(
        &bridge,
        &mut session,
        &still(),
        "lessons_make_start",
        Some(json!({ "course": course, "day": day, "step": step })),
    )
    .1);
    words_on_the_melody(&mut session, 4, "golden hour falls", 2);
    landed(
        "a name",
        session.commit(ops::rename_project("Golden Hour"), 3),
    );
    ok(&ask(
        &bridge,
        &mut session,
        &still(),
        "song_version_keep",
        Some(json!({ "name": "First" })),
    )
    .1);
    words_on_the_melody(&mut session, 4, "midnight rain", 4);
    landed(
        "another name",
        session.commit(ops::rename_project("Midnight Rain"), 5),
    );
    let before = session.project().clone();
    let (answer, restored) = ask(
        &bridge,
        &mut session,
        &still(),
        "song_version_restore",
        Some(json!({ "index": 0 })),
    );
    ok(&restored);
    assert!(answer.committed);
    assert_eq!(
        session.project().name(),
        "Golden Hour",
        "its name came back"
    );
    session.undo(6).expect("an undo").expect("one step");
    // ⚠ Everything but what an undo itself writes: its time, and its place in
    // the operation log.
    let unstamped = |project: &wavelyne_project::Project| {
        let mut value = serde_json::to_value(project).expect("a project is JSON");
        value["modifiedAt"] = Value::Null;
        value["log"] = Value::Null;
        value
    };
    let words = |project: &wavelyne_project::Project| -> Vec<String> {
        project
            .tracks()
            .into_iter()
            .filter_map(|t| project.lyrics_for(t.id))
            .flat_map(|sheet| sheet.lines.iter().map(|line| line.text.clone()))
            .collect()
    };
    assert_eq!(
        words(session.project()),
        words(&before),
        "⛔ one undo did not put back the words the version replaced"
    );
    let (now, was) = (unstamped(session.project()), unstamped(&before));
    let differ: Vec<String> = now
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(key, value)| was.get(key.as_str()) != Some(value))
        .map(|(key, value)| format!("{key}: {value} / was {}", was[key.as_str()]))
        .collect();
    assert!(
        differ.is_empty(),
        "⛔ one undo did not put back the song, its words and its name: {differ:#?}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// ⛔ TASK-406 (item 2): a mixing step's targets on the print — its peak, its
/// loudness, its true peak and a lead's loudness — are measured on the
/// scratch's mix rendered offline, never "not printed".
#[test]
fn a_mixing_check_measures_the_print() {
    use wavelyne_score::lessons::day::Tool;
    let dir = folder("print");
    let (bridge, _) = bridge(&dir);
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    ok(&ask(&bridge, &mut session, &still(), "lessons_enter", None).1);
    let printed = |t: &str| {
        ["peak-db:", "lufs:", "true-peak:", "lead:"]
            .iter()
            .any(|p| t.starts_with(p))
    };
    let (course, day, step) = making_step(|tool, targets, start| {
        tool == Tool::Mixer
            && start
            && targets.iter().any(|t| t.starts_with("lead:"))
            && targets.iter().any(|t| t.starts_with("lufs:"))
    })
    .or_else(|| {
        making_step(|tool, targets, start| {
            tool == Tool::Mixer && start && targets.iter().any(|t| printed(t))
        })
    })
    .expect("a mixing step on the print");
    ok(&ask(
        &bridge,
        &mut session,
        &still(),
        "lessons_make_start",
        Some(json!({ "course": course, "day": day, "step": step })),
    )
    .1);
    let started = std::time::Instant::now();
    let checked = ask(
        &bridge,
        &mut session,
        &still(),
        "lessons_make_check",
        Some(json!({ "course": course, "day": day, "step": step, "seconds": 60, "today": 20_000 })),
    )
    .1;
    let took = started.elapsed();
    let found = ok(&checked)["found"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let on_print: Vec<&Value> = found
        .iter()
        .filter(|f| f["target"].as_str().is_some_and(printed))
        .collect();
    assert!(!on_print.is_empty(), "a target on the print: {checked}");
    for f in on_print {
        assert_ne!(
            f["key"], "noPrint",
            "⛔ {} was not measured on the print: {f}",
            f["target"]
        );
        if f["key"] != "silent" {
            let value: f64 = f["args"]["found"]
                .as_str()
                .and_then(|v| v.parse().ok())
                .unwrap_or_else(|| panic!("a number found: {f}"));
            assert!(
                (-70.0..=24.0).contains(&value),
                "{}: {value} is not a print's reading",
                f["target"]
            );
        }
    }
    eprintln!("the print measured in {took:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// The pocket target's finding of a making step's Check.
fn pocket_found(
    bridge: &Bridge,
    session: &mut Session,
    (course, day, step): (&str, u16, &str),
) -> (Value, f64) {
    let checked = ask(
        bridge,
        session,
        &still(),
        "lessons_make_check",
        Some(json!({ "course": course, "day": day, "step": step, "seconds": 60, "today": 20_000 })),
    )
    .1;
    let pocket = ok(&checked)["found"]
        .as_array()
        .and_then(|found| {
            found
                .iter()
                .find(|f| {
                    f["target"]
                        .as_str()
                        .is_some_and(|t| t.starts_with("pocket:"))
                })
                .cloned()
        })
        .unwrap_or_else(|| panic!("a pocket found: {checked}"));
    let lean = pocket["args"]["lean"]
        .as_str()
        .and_then(|l| l.parse().ok())
        .unwrap_or(f64::NAN);
    (pocket, lean)
}

/// ⛔ TASK-405 + TASK-402 (item 3): Rap & Flow's flow take — the working song
/// rolled, its syllables heard by the lesson's ears (nothing recorded), timed
/// against the placed syllables — and the pocket target judging THAT take at
/// the step's Check, and only until then.
#[test]
fn a_flow_take_is_heard_and_its_pocket_is_checked() {
    use wavelyne_score::lessons::day::Tool;
    let dir = folder("flow");
    let ears = FakeEars::default();
    let bridge = bridge_hearing(&dir, &ears);
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    ok(&ask(&bridge, &mut session, &still(), "lessons_enter", None).1);
    let (course, day, step) = making_step(|tool, targets, start| {
        tool == Tool::Flow && start && targets.iter().any(|t| t.starts_with("pocket:"))
    })
    .expect("a flow step with a pocket target");
    ok(&ask(
        &bridge,
        &mut session,
        &still(),
        "lessons_make_start",
        Some(json!({ "course": course, "day": day, "step": step })),
    )
    .1);
    words_on_the_melody(&mut session, 64, "we go we go", 2);
    // The song as the lesson reads it — kept to the portfolio by asking for
    // its versions — and its syllables where the lesson places them.
    ok(&ask(&bridge, &mut session, &still(), "song_versions", None).1);
    let portfolio: Value = std::fs::read(
        dir.join("Freally Wavelyne")
            .join("lessons")
            .join("portfolio.json"),
    )
    .ok()
    .and_then(|bytes| serde_json::from_slice(&bytes).ok())
    .expect("the portfolio on disk");
    let doc: wavelyne_score::song::SongDoc =
        serde_json::from_value(portfolio["working"].clone()).expect("the working song");
    let read = wavelyne_score::song::craft::Read::of(&doc).expect("a song to read");
    let placed: Vec<u32> = read.placed.iter().map(|p| p.tick).collect();
    assert!(placed.len() > 8, "syllables placed: {}", placed.len());
    let (own_lean, _) = wavelyne_score::lyrics::craft::pocket(&placed, read.stage.bpm);
    let (answer, started) = ask(
        &bridge,
        &mut session,
        &still(),
        "lessons_flow_take_start",
        None,
    );
    ok(&started);
    assert!(
        answer.cues.contains(&Cue::Play),
        "the song rolls: {:?}",
        answer.cues
    );
    // ⛔ Every syllable heard 20 ms behind where it is placed.
    assert_eq!(
        session.project().ppq(),
        960,
        "the song's ticks are the project's"
    );
    let late = (0.020 * f64::from(read.stage.bpm) / 60.0 * 960.0).round();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let late = late as u32;
    ears.hear(placed.iter().map(|tick| tick + late));
    let status = ask(
        &bridge,
        &mut session,
        &rolling(0),
        "lessons_flow_take_status",
        None,
    )
    .1;
    assert_eq!(ok(&status)["state"], "rapping", "{status}");
    assert!(ok(&status)["heard"].as_u64() > Some(0), "{status}");
    let (answer, stopped) = ask(
        &bridge,
        &mut session,
        &rolling(0),
        "lessons_flow_take_stop",
        None,
    );
    assert!(answer.cues.contains(&Cue::Stop));
    let mut stopped = ok(&stopped).clone();
    if stopped.get("settling").is_some() {
        std::thread::sleep(std::time::Duration::from_millis(650));
        stopped = ok(&ask(
            &bridge,
            &mut session,
            &still(),
            "lessons_flow_take_stop",
            None,
        )
        .1)
        .clone();
    }
    let rapped = &stopped["rapped"];
    assert!(rapped["matched"].as_u64() > Some(0), "{stopped}");
    let lean = rapped["lean"].as_f64().unwrap_or(f64::NAN);
    assert!((15.0..=25.0).contains(&lean), "20 ms behind: {rapped}");

    let (pocket, lean) = pocket_found(&bridge, &mut session, (course, day, &step));
    assert!(
        (15.0..=25.0).contains(&lean),
        "⛔ the pocket target did not judge the take heard: {pocket}"
    );
    // ⛔ Only until it is checked: the next Check reads the placed syllables.
    let (again, _) = pocket_found(&bridge, &mut session, (course, day, &step));
    assert_eq!(
        again["args"]["lean"],
        format!("{own_lean:+.0}"),
        "the take was kept past its Check: {again}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// ⛔ TASK-407 (item 6): History lists every notebook page the portfolio
/// keeps — not only the open Day's.
#[test]
fn every_notebook_page_is_listed() {
    use wavelyne_score::lessons::day::Tool;
    let dir = folder("pages");
    let (bridge, _) = bridge(&dir);
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    ok(&ask(&bridge, &mut session, &still(), "lessons_enter", None).1);
    let mut pages: Vec<(&str, u16, String)> = Vec::new();
    for course in &lessons::COURSES {
        if pages.iter().any(|(c, _, _)| *c == course.id) {
            continue;
        }
        let first = course.days().iter().find_map(|d| {
            d.steps.iter().find_map(|s| match s {
                Step::Make { id, tool, .. } if *tool == Tool::Notebook => {
                    Some((course.id, d.day, id.clone()))
                }
                _ => None,
            })
        });
        pages.extend(first);
        if pages.len() == 2 {
            break;
        }
    }
    assert_eq!(pages.len(), 2, "notebook steps in two courses");
    for (n, (course, day, step)) in pages.iter().enumerate() {
        ok(&ask(
            &bridge,
            &mut session,
            &still(),
            "lessons_notebook",
            Some(json!({ "course": course, "day": day, "step": step, "text": format!("Page {n}\nmore words") })),
        )
        .1);
    }
    let listed = ask(
        &bridge,
        &mut session,
        &still(),
        "lessons_notebook_pages",
        None,
    )
    .1;
    let listed = ok(&listed).as_array().cloned().unwrap_or_default();
    assert_eq!(listed.len(), 2, "{listed:?}");
    for (n, (course, day, step)) in pages.iter().enumerate() {
        assert!(
            listed.contains(&json!({
                "course": course,
                "day": day,
                "step": step,
                "preview": format!("Page {n}"),
            })),
            "{course} Day {day}: {listed:?}"
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// ⛔ TASK-405 (item 7): a take heard is judged by ear, and its summary says
/// so — what the page's feedback shows (`summary.heard`).
#[test]
fn a_take_heard_is_judged_by_ear() {
    let dir = folder("by-ear");
    let ears = FakeEars::default();
    let bridge = bridge_hearing(&dir, &ears);
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    ok(&ask(&bridge, &mut session, &still(), "lessons_enter", None).1);
    let (day, item) = played_day(lessons::piano()).expect("a played Day");
    let shown = ask(
        &bridge,
        &mut session,
        &still(),
        "lessons_show",
        Some(json!({ "day": day, "item": item, "mode": "timed", "reps": 1 })),
    )
    .1;
    assert!(!ok(&shown)["listen"].is_null(), "heard: {shown}");
    let mut judged = ok(&ask(
        &bridge,
        &mut session,
        &rolling(0),
        "lessons_take_stop",
        Some(json!({ "today": 20_000 })),
    )
    .1)
    .clone();
    if judged.get("settling").is_some() {
        std::thread::sleep(std::time::Duration::from_millis(650));
        judged = ok(&ask(
            &bridge,
            &mut session,
            &still(),
            "lessons_take_stop",
            Some(json!({ "today": 20_000 })),
        )
        .1)
        .clone();
    }
    assert_eq!(
        judged["summary"]["heard"], true,
        "⛔ a take heard was not judged by ear: {judged}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// The first ear drill tapped back in time (a rhythm's): its course, its Day
/// and its item.
fn rhythm_drill() -> Option<(&'static lessons::Course, u16, String)> {
    lessons::COURSES.iter().find_map(|course| {
        course.days().iter().find_map(|d| {
            d.steps.iter().find_map(|s| match s {
                Step::Ask { .. } => {
                    let id = s.exercise()?;
                    let ear = d.exercise(id)?.ear.as_ref()?;
                    (ear.kind == lessons::ear::EarKind::Rhythm)
                        .then(|| (course, d.day, course.item_of(d.day, id)))
                }
                _ => None,
            })
        })
    })
}

/// ⛔⛔ 425.2 (AR16): **an ear drill outlives a refusal on its way**. ▶ Its
/// run is taken out of the desk while its status is worked out, and a stage
/// that could not be set — the answer's, or the next question's — returned the
/// refusal before the run was put back: the drill vanished, every status after
/// it `idle`, the learner's answers so far gone. ⚠ The refusal is made here by
/// handing the request a project that is not the lesson's.
#[test]
fn a_refused_stage_keeps_the_ear_drill() {
    let dir = folder("drill-kept");
    let (bridge, _keys) = bridge(&dir);
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let mut elsewhere = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    ok(&ask(&bridge, &mut session, &still(), "lessons_enter", None).1);
    let (course, day, item) = rhythm_drill().expect("a course asks a rhythm drill");
    ok(&ask(
        &bridge,
        &mut session,
        &still(),
        "lessons_course",
        Some(json!({ "course": course.id })),
    )
    .1);
    let shown = ask(
        &bridge,
        &mut session,
        &still(),
        "lessons_show",
        Some(json!({ "day": day, "item": item, "mode": "ask" })),
    )
    .1;
    assert!(
        ok(&shown)["questions"].as_u64() >= Some(2),
        "a drill of two questions or more: {shown}"
    );
    let status = |bridge: &Bridge, session: &mut Session, transport: &Observed| {
        ask(
            bridge,
            session,
            transport,
            "lessons_ask_status",
            Some(json!({ "today": 20_000 })),
        )
        .1
    };
    // The first question plays, and ends: the answer's stage, refused.
    let asking = status(&bridge, &mut session, &rolling(0));
    assert_eq!(ok(&asking)["state"], "asking", "{asking}");
    let refused = status(&bridge, &mut elsewhere, &still());
    assert!(refused.get("error").is_some(), "refused: {refused}");
    // ⛔ The drill is still there, and the answer is staged now.
    let answering = status(&bridge, &mut session, &still());
    assert_eq!(
        ok(&answering)["state"],
        "answering",
        "⛔ a refused answer's stage dropped the ear drill: {answering}"
    );
    // The answer is tapped, and ends: the next question's stage, refused.
    let tapping = status(&bridge, &mut session, &rolling(0));
    assert_eq!(ok(&tapping)["state"], "answering", "{tapping}");
    let refused = status(&bridge, &mut elsewhere, &still());
    assert!(refused.get("error").is_some(), "refused: {refused}");
    // ⛔⛔ Still there: the next question waits to be asked — and is ASKED, on
    // the next status (425.2's last batch, AR16''). ▶ The run went back
    // unstaged with the stage's wait started, nothing staged the question
    // again, and once the wait for it to start playing ran out (`START_WAIT`,
    // 2 s) the drill took the answer to a question the learner never heard.
    // ⚠ So the next status comes after that wait.
    std::thread::sleep(std::time::Duration::from_millis(2_200));
    let next = status(&bridge, &mut session, &still());
    assert_eq!(
        ok(&next)["state"],
        "asking",
        "⛔ a refused question's stage dropped the ear drill, or answered a question never \
         heard: {next}"
    );
    assert_eq!(ok(&next)["q"], 1, "{next}");
    assert!(
        !ok(&next)["loaded"].is_null(),
        "⛔ the next question was never staged again: {next}"
    );
    // It plays: still asking.
    let playing = status(&bridge, &mut session, &rolling(0));
    assert_eq!(ok(&playing)["state"], "asking", "{playing}");
    let _ = std::fs::remove_dir_all(dir);
}

/// ⛔ 425.2 (AR9): **the bridge says which request enters a lesson** — what
/// `src-tauri`'s `score` asks first, to capture every hosted plugin's state
/// into the producer's project before the lesson parks it and its plugins are
/// let go.
#[test]
fn the_bridge_says_which_request_enters_a_lesson() {
    let dir = folder("enters");
    let (bridge, _keys) = bridge(&dir);
    let enter = json!({ "id": 1, "command": "lessons_enter" }).to_string();
    assert!(bridge.enters_a_lesson(enter.as_bytes()));
    assert!(!bridge.enters_a_lesson(br#"{"id":1,"command":"lessons_exit"}"#));
    assert!(!bridge.enters_a_lesson(b"not an envelope"));
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    ok(&ask(&bridge, &mut session, &still(), "lessons_enter", None).1);
    assert!(
        !bridge.enters_a_lesson(enter.as_bytes()),
        "a lesson already open parks nothing more"
    );
    let _ = std::fs::remove_dir_all(dir);
}
